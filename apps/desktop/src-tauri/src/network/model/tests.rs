use super::*;
const HEADER: &str = ",state,bytes_in,bytes_out,";
fn sample(sent: u64, received: u64, pid: u32) -> Sample {
    let csv = format!("{HEADER}\nTest.{pid},,{received},{sent},\ntcp4 127.0.0.1:50000<->192.0.2.1:443,Established,{received},{sent},\n");
    parse(csv.as_bytes(), |p| Some(owner(p))).unwrap()
}
fn owner(pid: u32) -> Owner {
    Owner {
        pid,
        start: 123,
        name: "Test".into(),
    }
}
#[test]
fn numeric_mac_rows_filter_ownership_and_keep_udp_v6_without_inventing_a_peer() {
    let csv=format!("{HEADER}\nHidden.99,,500,900,\ntcp4 10.0.0.1:20<->10.0.0.2:80,Established,500,900,\nTest.42,,180,70,\n        udp6 ::1.62308<->::1.58445,,80,70,\nudp4 127.0.0.1:49804<->*:*,,100,0,\ntcp6 ::1.49999<->*.*,Listen,,,\n");
    let frame = parse(csv.as_bytes(), |pid| (pid == 42).then(|| owner(pid))).unwrap();
    assert_eq!(frame.rows.len(), 1);
    let proc = &frame.rows[0];
    assert_eq!(proc.flows.len(), 1);
    assert_eq!(proc.flows[0].0.remote.ip().to_string(), "::1");
    assert_eq!(proc.flows[0].0.remote.port(), 58445);
    assert_eq!(proc.total.rx, 180);
    assert!(parse(b"not a header", |_| None).is_err());
}

#[test]
fn no_historical_bytes_or_double_counting_on_start_reset_pause_and_pid_reuse() {
    let mut h = History::default();
    h.ingest(0, sample(800, 300, 42));
    assert!(h.view(0, 300).apps[0].total.sent.is_none());
    h.ingest(1, sample(910, 450, 42));
    let view = h.view(1, 300);
    let app = &view.apps[0];
    assert_eq!(app.total.sent, Some(110));
    assert_eq!(app.total.received, Some(150));
    assert_eq!(app.peers[0].total.sent, Some(110));
    assert!(!app.peers[0].new);
    h.ingest(2, sample(10, 0, 42));
    h.gap();
    h.ingest(55, sample(500, 500, 42));
    assert_eq!(h.view(55, 300).apps[0].total.sent, Some(110));
    let mut reused = sample(700, 600, 42);
    reused.rows[0].owner.start += 1;
    h.ingest(56, reused);
    assert_eq!(h.view(56, 300).apps.len(), 2);
    assert!(h.view(960, 900).apps.is_empty());
}

#[test]
fn hints_need_separate_bursts_and_complete_volume_evidence() {
    let mut h = History::default();
    let mut sent = 0;
    for t in 0..=300 {
        if t % 60 == 1 {
            sent += 3 * 1024 * 1024;
        }
        h.ingest(t, sample(sent, t as u64 * 32, 1));
    }
    let app = h.view(300, 300).apps.remove(0);
    assert!(app.high_upload);
    assert_eq!(app.peers[0].interval, Some(60));
    h.gap();
    h.ingest(302, sample(sent, 12000, 1));
    let app = h.view(302, 300).apps.remove(0);
    assert!(!app.high_upload);
    assert!(app.peers[0].interval.is_none());
    for t in 303..610 {
        h.ingest(t, sample(sent + t as u64, 12000, 1));
    }
    let app = h.view(609, 300).apps.remove(0);
    assert!(!app.high_upload);
    assert!(app.peers[0].interval.is_none());
}

#[test]
fn replay_thirty_minutes_with_a_thousand_flows() {
    let realtime = std::env::var_os("RADAR_NETWORK_SOAK").is_some();
    let start = std::time::Instant::now();
    let mut h = History::default();
    let mut max_size = 0;
    for t in 0..=1800 {
        if realtime {
            std::thread::sleep(
                std::time::Duration::from_secs(t as u64).saturating_sub(start.elapsed()),
            );
        }
        let mut frame = Sample::default();
        for pid in 1..=100 {
            let mut total = Bytes::default();
            let mut flows = vec![];
            for port in 1..=10 {
                let bytes = Bytes {
                    tx: 4096 * t as u64,
                    rx: 256 * t as u64,
                };
                total.add(bytes);
                flows.push((
                    Socket {
                        udp: port % 2 == 0,
                        local: SocketAddr::from(([127, 0, 0, 1], port + 5000)),
                        remote: SocketAddr::from(([192, 0, 2, pid as u8], port)),
                    },
                    bytes,
                ));
            }
            frame.rows.push(Process {
                owner: owner(pid),
                total,
                flows,
            });
        }
        h.ingest(t, frame);
        if realtime || t % 60 == 0 {
            let view = h.view(t, 900);
            assert_eq!(view.apps.len(), 100);
            assert_eq!(view.apps[0].peers.len(), 10);
            let size = serde_json::to_vec(&view).unwrap().len();
            max_size = max_size.max(size);
            assert!(size < 768 * 1024);
        }
    }
    assert!(h
        .apps
        .values()
        .all(|a| a.series.0.len() <= 90 && a.peers.values().all(|p| p.series.0.len() <= 90)));
    println!(
        "1801 samples, 100 processes, 1000 flows, peak frame {max_size} bytes in {:?}",
        start.elapsed()
    );
}

#[test]
fn activity_during_pause_and_missing_samples_cannot_trigger_hints() {
    let mut h = History::default();
    for i in 0..=285 {
        h.ingest(i, sample(100000 * i as u64, 50, 42));
    }
    h.gap();
    h.expire(300);
    assert!(!h.view(300, 300).apps[0].high_upload);
    h.ingest(301, sample(50000000, 50, 42));
    assert!(!h.view(301, 300).apps[0].high_upload);
}

#[test]
fn malformed_and_duplicate_rows_never_inflate_traffic_or_disclose_raw_metadata() {
    let mut h = History::default();
    let raw=b",bytes_out,bytes_in,state,\nCANARY.77,100,200,,\ntcp4 127.0.0.1:1000<->192.0.2.10:443,10,20,Established,\ntcp4 127.0.0.1:1000<->192.0.2.10:443,10,20,Established,\ntcp4 127.0.0.1:5<->CANARY:444,0,0,Established,\n";
    let read = || parse(raw, |p| Some(owner(p))).unwrap();
    h.ingest(0, read());
    h.ingest(1, read());
    let view = h.view(1, 60);
    assert_eq!(view.apps[0].total.sent, Some(0));
    assert!(view.apps[0].peers.is_empty());
    assert_eq!(view.skipped, 4);
    assert!(!serde_json::to_string(&view).unwrap().contains("CANARY"));
}

#[test]
fn new_peer_excludes_baseline_and_resume_but_includes_late_session_activity() {
    let mut h = History::default();
    for t in 0..=905 {
        h.ingest(t, sample(t as u64, 0, 42));
    }
    let mut add = sample(1000, 0, 42);
    let mut other = add.rows[0].flows[0];
    other.0.remote.set_port(4433);
    add.rows[0].flows.push(other);
    h.ingest(906, add);
    let app = &h.view(906, 60).apps[0];
    assert!(app.peers.iter().any(|p| p.port == 4433 && p.new));
    assert!(!app.peers.iter().any(|p| p.port == 443 && p.new));
    h.gap();
    h.ingest(920, sample(0, 0, 7));
    assert!(
        !h.view(920, 60)
            .apps
            .iter()
            .find(|a| a.pid == 7)
            .unwrap()
            .peers[0]
            .new
    );
}

#[test]
fn excess_processes_and_sockets_are_bounded_and_marked_partial() {
    use std::fmt::Write;
    let mut csv = format!("{HEADER}\n");
    for pid in 1..=MAX_APPS + 20 {
        writeln!(csv, "Test.{pid},,42,43,").unwrap();
        for port in 1..=32 {
            writeln!(csv, "udp4 127.0.0.1:5555<->127.0.0.1:{port},,14,15,").unwrap();
        }
    }
    let frame = parse(csv.as_bytes(), |p| Some(owner(p))).unwrap();
    assert_eq!(frame.rows.len(), MAX_APPS);
    assert_eq!(
        frame.rows.iter().map(|p| p.flows.len()).sum::<usize>(),
        MAX_FLOWS
    );
    let mut h = History::default();
    h.ingest(0, frame);
    let view = h.view(0, 300);
    assert!(view.skipped > 0);
    assert_eq!(
        view.apps.iter().map(|a| a.peers.len()).sum::<usize>(),
        MAX_PEERS
    );
}

#[test]
fn an_ambiguous_process_label_breaks_the_previous_owners_socket_group() {
    let csv=format!("{HEADER}\nTest.42,,1,2,\nOther<->label.77,,11,22,\ntcp4 127.0.0.1:31337<->203.0.113.123:443,Established,11,22,\n");
    let s = parse(csv.as_bytes(), |p| (p == 42).then(|| owner(p))).unwrap();
    assert!(s.rows[0].flows.is_empty());
}

#[test]
fn scoped_ipv6_peers_and_ambiguous_addresses_are_not_misrepresented() {
    assert_eq!(scope("::ffff:127.0.0.1".parse().unwrap()), "Loopback");
    assert_eq!(scope("fe80::7".parse().unwrap()), "Local network");
    assert_eq!(scope("100.64.0.12".parse().unwrap()), "Other");
    assert_eq!(scope("192.0.0.5".parse().unwrap()), "Other");
    assert_eq!(scope("2001:db8::99".parse().unwrap()), "Other");
    assert_eq!(scope("fd00::2".parse().unwrap()), "Local network");
    assert_eq!(scope("192.168.14.78".parse().unwrap()), "Local network");
    assert!(socket("tcp6 ::1.4242<->fe80::9%en0.80").is_none());
}
