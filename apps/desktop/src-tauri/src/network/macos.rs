//! The system sampler runs for one bounded snapshot at a time, never as a daemon.
use super::model::{self, Owner, Sample};
use std::io::{ErrorKind, Read};
use std::os::fd::AsRawFd;
use std::os::unix::fs::MetadataExt;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const TOOL: &str = "/usr/bin/nettop";
const UNAVAILABLE: &str = "Network counters unavailable. Check macOS permissions and try again.";
const LIMIT: usize = 4 * 1024 * 1024;

pub fn available() -> bool {
    std::path::Path::new(TOOL).is_file()
}

pub fn active_user() -> bool {
    // SAFETY: these getters have no arguments or preconditions.
    let (uid, euid) = unsafe { (libc::getuid(), libc::geteuid()) };
    uid != 0 && uid == euid && std::fs::metadata("/dev/console").is_ok_and(|m| m.uid() == uid)
}

fn current_owner(pid: u32) -> Option<Owner> {
    let mut record = std::mem::MaybeUninit::<libc::proc_bsdinfo>::uninit();
    let len = std::mem::size_of::<libc::proc_bsdinfo>() as i32;
    // SAFETY: the flavor matches the allocated record. A short write is rejected.
    let read = unsafe {
        libc::proc_pidinfo(
            i32::try_from(pid).ok()?,
            libc::PROC_PIDTBSDINFO,
            0,
            record.as_mut_ptr().cast(),
            len,
        )
    };
    if read != len {
        return None;
    }
    // SAFETY: proc_pidinfo filled the entire fixed-size BSD record.
    let (info, uid) = unsafe { (record.assume_init(), libc::getuid()) };
    if uid == 0 || info.pbi_pid != pid || info.pbi_uid != uid || info.pbi_ruid != uid {
        return None;
    }
    let raw = if info.pbi_name[0] != 0 {
        &info.pbi_name[..]
    } else {
        &info.pbi_comm[..]
    };
    let bytes: Vec<u8> = raw
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c as u8)
        .collect();
    let name: String = String::from_utf8_lossy(&bytes)
        .chars()
        .filter(|c| !c.is_control())
        .collect();
    Some(Owner {
        pid,
        start: info.pbi_start_tvsec * 1_000_000 + info.pbi_start_tvusec,
        name: if name.is_empty() {
            "Unnamed process".into()
        } else {
            name
        },
    })
}

pub fn sample(stop: &AtomicBool) -> Result<Sample, &'static str> {
    let mut command = Command::new(TOOL);
    command
        .env_clear()
        .env("LC_ALL", "C")
        .current_dir("/")
        .args(["-n", "-x", "-L", "1", "-J", "state,bytes_in,bytes_out"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped());
    // Tests are limited to their own loopback generator, including native smoke tests.
    #[cfg(test)]
    command.arg("-p").arg(std::process::id().to_string());
    let mut child = command.spawn().map_err(|_| UNAVAILABLE)?;
    let deadline = Instant::now() + Duration::from_secs(2);
    let result = (|| {
        let mut pipe = child.stdout.take().ok_or(UNAVAILABLE)?;
        // SAFETY: the pipe owns this descriptor until the closure returns.
        if unsafe { libc::fcntl(pipe.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK) } < 0 {
            return Err(UNAVAILABLE);
        }
        let mut buf = [0; 16384];
        let mut bytes = Vec::new();
        while !stop.load(Ordering::Acquire) && Instant::now() < deadline {
            match pipe.read(&mut buf) {
                Ok(0) => {
                    if let Some(status) = child.try_wait().map_err(|_| UNAVAILABLE)? {
                        if !status.success() {
                            return Err(UNAVAILABLE);
                        }
                        return model::parse(&bytes, current_owner);
                    }
                }
                Ok(n) => {
                    if bytes.len() + n > LIMIT {
                        return Err("Too many socket records. Monitoring stopped.");
                    }
                    bytes.extend_from_slice(&buf[..n]);
                    continue;
                }
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => (),
                Err(_) => return Err(UNAVAILABLE),
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        Err("Network sampling interrupted. Start a new session.")
    })();
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identity_matches_current_user_and_rejects_unknown_process() {
        let pid = std::process::id();
        let owner = current_owner(pid).unwrap();
        assert_eq!(owner.pid, pid);
        assert!(owner.start > 0);
        assert!(current_owner(u32::MAX).is_none());
    }

    #[test]
    #[ignore = "Requires macOS loopback access and the system nettop tool. Only observes this test PID."]
    fn loopback_counters() {
        use std::io::Write;
        use std::net::{TcpListener, TcpStream, UdpSocket};
        let stop = AtomicBool::new(false);
        let mut history = model::History::default();
        for host in ["127.0.0.1", "::1"] {
            let listener = TcpListener::bind((host, 0)).unwrap();
            let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
            let (mut server, _) = listener.accept().unwrap();
            let sender = UdpSocket::bind((host, 0)).unwrap();
            let receiver = UdpSocket::bind((host, 0)).unwrap();
            sender.connect(receiver.local_addr().unwrap()).unwrap();
            receiver.connect(sender.local_addr().unwrap()).unwrap();
            let mut transfer = || {
                client.write_all(&[0; 1024]).unwrap();
                server.read_exact(&mut [0; 1024]).unwrap();
                sender.send(&[0; 1024]).unwrap();
                assert_eq!(receiver.recv(&mut [0; 1024]).unwrap(), 1024);
            };
            transfer();
            let offset = if host == "::1" { 5 } else { 0 };
            history.ingest(offset, sample(&stop).unwrap());
            for _ in 0..128 {
                transfer();
            }
            history.ingest(offset + 1, sample(&stop).unwrap());
            let snapshot = serde_json::to_value(history.view(offset + 1, 300)).unwrap();
            let peers = snapshot["apps"][0]["peers"].as_array().unwrap();
            for (port, protocol) in [
                (listener.local_addr().unwrap().port(), "TCP"),
                (receiver.local_addr().unwrap().port(), "UDP"),
            ] {
                let peer = peers
                    .iter()
                    .find(|p| p["port"] == port && p["protocol"] == protocol && p["ip"] == host)
                    .unwrap();
                assert_eq!(peer["sent"], 128 * 1024);
                assert_eq!(peer["scope"], "Loopback");
            }
        }
    }
}
