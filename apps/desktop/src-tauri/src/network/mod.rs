//! A window-scoped session, independent of the project scanner and its database.
#[cfg(target_os = "macos")]
mod macos;
#[cfg(any(test, target_os = "macos"))]
mod model;

use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::SyncSender,
    Arc, Mutex,
};
use tauri::{ipc::Channel, State, WebviewWindow};

#[derive(Default)]
pub struct Network(Mutex<Option<Job>>);

struct Job {
    id: String,
    stop: Arc<AtomicBool>,
    tx: SyncSender<Action>,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}
#[derive(serde::Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    Pause,
    Resume,
    Stop,
    Window {
        seconds: u32,
    },
    #[cfg(target_os = "macos")]
    Ack {
        sequence: u64,
    },
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Frame {
    session: String,
    sequence: u64,
    elapsed: u32,
    sampled_at: u64,
    seconds: u32,
    paused: bool,
    warming: bool,
    error: Option<&'static str>,
    #[cfg(target_os = "macos")]
    view: Option<model::View>,
}

const EXPIRED: &str = "Network session ended. Start a new session.";
fn authorize(label: &str, session: &str, approved: bool) -> Result<(), &'static str> {
    if label != "main"
        || !approved
        || session.is_empty()
        || session.len() > 64
        || !session
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        return Err("Start monitoring from the main window after reviewing session access.");
    }
    Ok(())
}

impl Network {
    pub fn clear(&self) {
        if let Ok(mut slot) = self.0.lock() {
            slot.take();
        }
    }
    fn control(&self, id: &str, action: Action) -> Result<(), &'static str> {
        let mut slot = self.0.lock().map_err(|_| EXPIRED)?;
        let job = slot.as_ref().filter(|j| j.id == id).ok_or(EXPIRED)?;
        match action {
            Action::Stop => {
                slot.take();
                Ok(())
            }
            Action::Window { seconds } if !matches!(seconds, 60 | 300 | 900) => {
                Err("Unknown monitoring window.")
            }
            command => job.tx.try_send(command).map_err(|_| EXPIRED),
        }
    }
}

#[tauri::command]
pub fn network_available() -> bool {
    #[cfg(target_os = "macos")]
    {
        macos::available()
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

#[tauri::command]
pub fn network_start(
    window: WebviewWindow,
    state: State<'_, Network>,
    session: String,
    approved: bool,
    events: Channel<Frame>,
) -> Result<(), &'static str> {
    authorize(window.label(), &session, approved)?;
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (events, state);
        Err("Network monitoring requires macOS.")
    }
    #[cfg(target_os = "macos")]
    {
        if !macos::available() || !macos::active_user() {
            return Err("Monitoring requires the active macOS user and access to nettop.");
        }
        let mut slot = state.0.lock().map_err(|_| EXPIRED)?;
        if slot
            .as_ref()
            .is_some_and(|j| !j.stop.load(Ordering::Acquire))
        {
            return Err("A network session is already active.");
        }
        let (tx, rx) = std::sync::mpsc::sync_channel(16);
        let job = Job {
            id: session.clone(),
            stop: Arc::new(AtomicBool::new(false)),
            tx,
        };
        let stop = job.stop.clone();
        std::thread::Builder::new()
            .name("network-preview".into())
            .spawn(move || {
                run(session, events, rx, &stop);
                stop.store(true, Ordering::Release);
            })
            .map_err(|_| "Unable to start the network worker.")?;
        *slot = Some(job);
        Ok(())
    }
}

#[tauri::command]
pub fn network_control(
    window: WebviewWindow,
    state: State<'_, Network>,
    session: String,
    action: Action,
) -> Result<(), &'static str> {
    if window.label() != "main" {
        return Err(EXPIRED);
    }
    state.control(&session, action)
}

#[cfg(target_os = "macos")]
fn run(
    id: String,
    events: Channel<Frame>,
    rx: std::sync::mpsc::Receiver<Action>,
    stop: &AtomicBool,
) {
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
    let mut history = model::History::default();
    let mut seconds = 300;
    let mut paused = false;
    let mut warming = true;
    let start = Instant::now();
    let mut next = start;
    let mut wall = SystemTime::now();
    let mut sent = 0;
    let mut acknowledged = 0;
    let mut last_delivery = start;
    loop {
        if stop.load(Ordering::Acquire) {
            return;
        }
        if Instant::now() < next {
            match rx.recv_timeout(next.saturating_duration_since(Instant::now())) {
                Ok(Action::Pause) => {
                    paused = true;
                    history.gap();
                    warming = true;
                }
                Ok(Action::Resume) => paused = false,
                Ok(Action::Window { seconds: value }) => seconds = value,
                Ok(Action::Ack { sequence }) => {
                    if sequence == sent {
                        acknowledged = sequence;
                    }
                }
                Ok(Action::Stop) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => (),
            }
            continue;
        }
        next = Instant::now() + Duration::from_secs(1);
        let elapsed = start.elapsed().as_secs() as u32;
        let now = SystemTime::now();
        let interrupted = now
            .duration_since(wall)
            .map_or(true, |d| d > Duration::from_secs(4));
        wall = now;
        let mut error = None;
        let mut baseline = false;
        if !macos::active_user() || interrupted {
            error = Some(
                "The active session or clock changed. Monitoring stopped and data was cleared.",
            );
        } else if sent != acknowledged && last_delivery.elapsed() > Duration::from_secs(10) {
            error = Some(EXPIRED);
        } else if paused {
            history.expire(elapsed);
        } else {
            match macos::sample(stop) {
                Ok(sample) if macos::active_user() => {
                    history.ingest(elapsed, sample);
                    baseline = warming;
                    warming = false;
                }
                Ok(_) => error = Some(EXPIRED),
                Err(message) => error = Some(message),
            }
        }
        if stop.load(Ordering::Acquire) {
            return;
        }
        // At most one outstanding snapshot. A lost WebView cannot queue unbounded traffic data.
        if error.is_none() && sent != acknowledged {
            continue;
        }
        sent += 1;
        let mut frame = Frame {
            session: id.clone(),
            sequence: sent,
            seconds,
            paused,
            warming: baseline,
            elapsed,
            sampled_at: now.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs(),
            error,
            view: error.is_none().then(|| history.view(elapsed, seconds)),
        };
        if serde_json::to_vec(&frame).map_or(true, |v| v.len() > 1024 * 1024) {
            frame.view = None;
            frame.error = Some("Network display limit reached. Monitoring stopped.");
        }
        let finished = frame.error.is_some();
        if events.send(frame).is_err() || finished {
            return;
        }
        last_delivery = Instant::now();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_explicit_main_window_consent_can_start_a_session() {
        assert!(authorize("other", "a", true).is_err());
        assert!(authorize("main", "a", false).is_err());
        assert!(authorize("main", "", true).is_err());
        assert!(authorize("main", "preview-1", true).is_ok());
    }

    #[test]
    fn stale_commands_cannot_stop_or_modify_a_new_session() {
        let state = Network::default();
        let (tx, rx) = std::sync::mpsc::sync_channel(4);
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        *state.0.lock().unwrap() = Some(Job {
            id: "current".into(),
            stop: stop.clone(),
            tx,
        });
        assert!(state.control("old", Action::Stop).is_err());
        assert!(state
            .control("current", Action::Window { seconds: 777 })
            .is_err());
        assert!(rx.try_recv().is_err());
        state.control("current", Action::Pause).unwrap();
        assert!(matches!(rx.try_recv(), Ok(Action::Pause)));
        state.control("current", Action::Stop).unwrap();
        assert!(stop.load(std::sync::atomic::Ordering::Acquire));
        assert!(state.control("current", Action::Resume).is_err());
    }

    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "Runs the native worker against this test PID and a local-only UDP fixture."]
    fn session_channel_pauses_rebaselines_and_stops() {
        use std::net::UdpSocket;
        use std::sync::mpsc;
        use std::time::Duration;
        use tauri::ipc::InvokeResponseBody;

        let client = UdpSocket::bind("127.0.0.1:0").unwrap();
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        client.connect(server.local_addr().unwrap()).unwrap();
        let write = || {
            client.send(&[1; 1024]).unwrap();
            server.recv(&mut [0; 1024]).unwrap();
        };
        write();
        let (out, events) = mpsc::channel();
        let channel = Channel::new(move |body| {
            let InvokeResponseBody::Json(json) = body else {
                panic!("Expected a JSON frame")
            };
            out.send(serde_json::from_str::<serde_json::Value>(&json).unwrap())
                .unwrap();
            Ok(())
        });
        let (tx, rx) = mpsc::sync_channel(16);
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = stop.clone();
        let worker = std::thread::spawn(move || run("fixture".into(), channel, rx, &worker_stop));
        let state = Network(Mutex::new(Some(Job {
            id: "fixture".into(),
            tx,
            stop,
        })));
        let send = |action| state.control("fixture", action).unwrap();
        let read = |sequence| {
            let frame = events.recv_timeout(Duration::from_secs(4)).unwrap();
            assert_eq!(frame["session"], "fixture");
            assert_eq!(frame["sequence"], sequence);
            assert!(frame["error"].is_null());
            send(Action::Ack { sequence });
            frame
        };
        assert_eq!(read(1)["warming"], true);
        write();
        let second = read(2);
        assert_eq!(second["view"]["apps"][0]["sent"], 1024);
        send(Action::Pause);
        send(Action::Window { seconds: 60 });
        let third = read(3);
        assert_eq!(third["paused"], true);
        assert_eq!(third["seconds"], 60);
        write();
        send(Action::Resume);
        let fourth = read(4);
        assert_eq!(fourth["warming"], true);
        assert_eq!(fourth["view"]["apps"][0]["sent"], 1024);
        assert_eq!(fourth["view"]["gaps"].as_array().unwrap().len(), 1);
        state.clear();
        worker.join().unwrap();
        assert!(events.try_recv().is_err());
    }
}
