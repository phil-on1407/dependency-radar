//! Numeric socket evidence only. No payloads, host paths or repository identifiers.
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::net::{IpAddr, SocketAddr};

const MAX_APPS: usize = 160;
const MAX_PEERS: usize = 1200;
const MAX_FLOWS: usize = 4096;
const KEEP: u32 = 900;
const BIN: u32 = 10;

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Owner {
    pub pid: u32,
    pub start: u64,
    pub name: String,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Socket {
    udp: bool,
    local: SocketAddr,
    pub(super) remote: SocketAddr,
}

#[derive(Clone, Copy, Default)]
struct Bytes {
    tx: u64,
    pub(super) rx: u64,
}

impl Bytes {
    fn delta(self, old: Self) -> Option<Self> {
        Some(Self {
            tx: self.tx.checked_sub(old.tx)?,
            rx: self.rx.checked_sub(old.rx)?,
        })
    }
    fn add(&mut self, other: Self) {
        self.tx = self.tx.saturating_add(other.tx);
        self.rx = self.rx.saturating_add(other.rx);
    }
}

struct Process {
    owner: Owner,
    total: Bytes,
    flows: Vec<(Socket, Bytes)>,
}

#[derive(Default)]
pub(super) struct Sample {
    rows: Vec<Process>,
    skipped: u32,
}

fn endpoint(value: &str, v6: bool) -> Option<SocketAddr> {
    let (ip, port) = value.rsplit_once(if v6 { '.' } else { ':' })?;
    // Do not merge interface-scoped IPv6 addresses by dropping their zone.
    let ip: IpAddr = ip.parse().ok()?;
    if ip.is_ipv6() != v6 {
        return None;
    }
    Some(SocketAddr::new(ip, port.parse().ok()?))
}

fn socket(label: &str) -> Option<Socket> {
    let (kind, endpoints) = label.split_once(' ')?;
    let (local, remote) = endpoints.split_once("<->")?;
    let v6 = kind.ends_with('6');
    if !matches!(kind, "tcp4" | "tcp6" | "udp4" | "udp6") {
        return None;
    }
    Some(Socket {
        udp: kind.starts_with("udp"),
        local: endpoint(local, v6)?,
        remote: endpoint(remote, v6)?,
    })
}

pub(super) fn parse(
    data: &[u8],
    owner: impl Fn(u32) -> Option<Owner>,
) -> Result<Sample, &'static str> {
    let mut lines = data.split(|b| *b == b'\n');
    let header = std::str::from_utf8(lines.next().unwrap_or_default()).unwrap_or_default();
    let column = |name| {
        header
            .trim()
            .split(',')
            .position(|s| s == name)
            .ok_or("Unsupported nettop format.")
    };
    let (rx, tx, state) = (column("bytes_in")?, column("bytes_out")?, column("state")?);
    if !header.starts_with(',') || [rx, tx, state].into_iter().max() != Some(3) {
        return Err("Unsupported nettop format.");
    }
    let mut sample = Sample::default();
    let mut current = None;
    let mut owners = BTreeSet::new();
    let mut flows = 0;
    for raw in lines {
        let Ok(line) = std::str::from_utf8(raw) else {
            current = None;
            sample.skipped += 1;
            continue;
        };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut fields = line.split(',');
        let label = fields.next().unwrap_or_default();
        let is_flow = matches!(label.split_once(' '), Some(("tcp4" | "tcp6" | "udp4" | "udp6", endpoints)) if endpoints.contains("<->"));
        if !is_flow {
            current = None;
        }
        let cols = [
            "",
            fields.next().unwrap_or_default(),
            fields.next().unwrap_or_default(),
            fields.next().unwrap_or_default(),
        ];
        if fields.any(|f| !f.is_empty()) {
            current = None;
            sample.skipped += 1;
            continue;
        }
        if cols[state] == "Listen" || label.ends_with("<->*:*") || label.ends_with("<->*.*") {
            continue;
        }
        let (Ok(tx), Ok(rx)) = (cols[tx].parse(), cols[rx].parse()) else {
            if !is_flow || current.is_some() {
                sample.skipped += 1;
            }
            continue;
        };
        let bytes = Bytes { tx, rx };
        if is_flow {
            let Some(i): Option<usize> = current else {
                continue;
            };
            if let Some(flow) = socket(label).filter(|_| flows < MAX_FLOWS) {
                sample.rows[i].flows.push((flow, bytes));
                flows += 1;
            } else {
                current = None;
                sample.skipped += 1;
            }
        } else {
            let Some(pid) = label.rsplit_once('.').and_then(|(_, p)| p.parse().ok()) else {
                sample.skipped += 1;
                continue;
            };
            // Only an OS-verified process can own the following rows. Never use the CSV name.
            let Some(owner) = owner(pid) else { continue };
            if !owners.insert(pid) || sample.rows.len() >= MAX_APPS {
                sample.skipped += 1;
                continue;
            }
            current = Some(sample.rows.len());
            sample.rows.push(Process {
                owner,
                total: bytes,
                flows: vec![],
            });
        }
    }
    Ok(sample)
}

#[derive(Default)]
struct Bin {
    at: u32,
    last: u32,
    sent_at: Option<u32>,
    received_at: Option<u32>,
    bytes: Option<Bytes>,
}
#[derive(Default)]
struct Series(VecDeque<Bin>);
impl Series {
    fn record(&mut self, now: u32, delta: Option<Bytes>) {
        if self.0.back().is_none_or(|b| b.at / BIN != now / BIN) {
            self.0.push_back(Bin {
                at: now,
                ..Bin::default()
            });
        }
        let b = self.0.back_mut().unwrap();
        b.last = now;
        if let Some(d) = delta {
            b.bytes.get_or_insert_with(Bytes::default).add(d);
            if d.tx > 0 {
                b.sent_at = Some(now);
            }
            if d.rx > 0 {
                b.received_at = Some(now);
            }
        }
    }
    fn expire(&mut self, now: u32) -> bool {
        while self
            .0
            .front()
            .is_some_and(|b| now.saturating_sub(b.at) >= KEEP)
        {
            self.0.pop_front();
        }
        !self.0.is_empty()
    }
    fn totals(&self, from: u32) -> Option<Totals> {
        let mut bins = self.0.iter().filter(|b| b.at >= from);
        let first = bins.next()?.at;
        let mut total = None::<Bytes>;
        let mut summary = Totals {
            first,
            ..Totals::default()
        };
        for b in self.0.iter().filter(|b| b.at >= from) {
            summary.last = b.last;
            summary.sent_at = b.sent_at.or(summary.sent_at);
            summary.received_at = b.received_at.or(summary.received_at);
            if let Some(n) = b.bytes {
                total.get_or_insert_with(Bytes::default).add(n);
            }
        }
        summary.sent = total.map(|n| n.tx);
        summary.received = total.map(|n| n.rx);
        Some(summary)
    }
}
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Totals {
    first: u32,
    last: u32,
    sent_at: Option<u32>,
    received_at: Option<u32>,
    sent: Option<u64>,
    received: Option<u64>,
}
#[derive(Default)]
struct Peer {
    series: Series,
    new_at: Option<u32>,
    bursts: VecDeque<u32>,
    uploading: bool,
}
impl Peer {
    fn record(&mut self, now: u32, delta: Option<Bytes>) {
        if delta.is_none() || self.series.0.back().is_none_or(|b| now - b.last > 2) {
            self.bursts.clear();
        }
        let uploading = delta.is_some_and(|d| d.tx > 0);
        if uploading && !self.uploading {
            self.bursts.push_back(now);
            if self.bursts.len() > 5 {
                self.bursts.pop_front();
            }
        }
        self.uploading = uploading;
        self.series.record(now, delta);
    }
    fn interval(&self, from: u32) -> Option<u32> {
        if self.bursts.len() != 5 || self.bursts[0] < from {
            return None;
        }
        let mut gaps: [u32; 4] = std::array::from_fn(|i| self.bursts[i + 1] - self.bursts[i]);
        gaps.sort_unstable();
        let mid = (gaps[1] + gaps[2]) / 2;
        (mid >= 10 && gaps.iter().all(|n| n.abs_diff(mid) * 100 <= 15 * mid)).then_some(mid)
    }
}

type Destination = (bool, SocketAddr);
#[derive(Default)]
struct App {
    series: Series,
    previous: Option<Bytes>,
    sockets: BTreeMap<Socket, Bytes>,
    peers: BTreeMap<Destination, Peer>,
    continuous_since: u32,
    recent: VecDeque<(u32, Bytes)>,
    // Suppress first-seen claims once earlier evidence has aged out.
    incomplete_history: bool,
}
#[derive(Default)]
pub(super) struct History {
    apps: BTreeMap<Owner, App>,
    skipped: u64,
    last: Option<u32>,
    gaps: VecDeque<u32>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct View {
    pub apps: Vec<AppView>,
    skipped: u64,
    gaps: Vec<u32>,
    from: u32,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct AppView {
    id: String,
    name: String,
    pid: u32,
    #[serde(flatten)]
    total: Totals,
    chart: Vec<Option<[u64; 2]>>,
    high_upload: bool,
    peers: Vec<PeerView>,
}
#[derive(Serialize)]
struct PeerView {
    ip: IpAddr,
    port: u16,
    protocol: &'static str,
    scope: &'static str,
    #[serde(flatten)]
    total: Totals,
    new: bool,
    interval: Option<u32>,
}

fn scope(ip: IpAddr) -> &'static str {
    let ip = ip.to_canonical();
    if ip.is_loopback() {
        return "Loopback";
    }
    if ip.is_multicast() || ip.is_unspecified() {
        return "Other";
    }
    match ip {
        IpAddr::V4(v) if v.is_private() || v.is_link_local() => "Local network",
        // Unique-local fc00::/7 and link-local fe80::/10.
        IpAddr::V6(v)
            if v.segments()[0] & 0xfe00 == 0xfc00 || v.segments()[0] & 0xffc0 == 0xfe80 =>
        {
            "Local network"
        }
        IpAddr::V4(v)
            if v.is_documentation()
                || matches!(v.octets(), [192, 0, 0, _] | [192, 88, 99, _])
                || v.octets()[0] == 0
                || v.octets()[0] >= 240
                || (v.octets()[0] == 100 && (64..128).contains(&v.octets()[1]))
                || (v.octets()[0] == 198 && matches!(v.octets()[1], 18 | 19)) =>
        {
            "Other"
        }
        IpAddr::V6(v) if v.segments()[..2] == [0x2001, 0xdb8] || v.segments()[0] >> 13 != 1 => {
            "Other"
        }
        _ => "Public address",
    }
}

impl History {
    pub fn gap(&mut self) {
        self.last = None;
    }
    pub fn expire(&mut self, now: u32) {
        self.apps.retain(|_, a| {
            let previous_peers = a.peers.len();
            a.peers.retain(|_, p| p.series.expire(now));
            a.recent.retain(|(t, _)| now.saturating_sub(*t) < 300);
            a.incomplete_history |= a.peers.len() != previous_peers;
            a.series.expire(now)
        });
        self.gaps.retain(|t| now.saturating_sub(*t) < KEEP);
    }
    pub fn ingest(&mut self, now: u32, sample: Sample) {
        self.expire(now);
        let steady = self.last.is_some_and(|t| now.saturating_sub(t) <= 2);
        if !steady && !self.apps.is_empty() {
            self.gaps.push_back(now);
        }
        self.last = Some(now);
        self.skipped += sample.skipped as u64;
        let mut peers = self.apps.values().map(|a| a.peers.len()).sum::<usize>();
        let mut present = BTreeSet::new();
        for row in sample.rows {
            if row.flows.is_empty() && row.total.tx == 0 && row.total.rx == 0 {
                continue;
            }
            if self.apps.len() >= MAX_APPS && !self.apps.contains_key(&row.owner) {
                self.skipped += 1;
                continue;
            }
            present.insert(row.owner.clone());
            let a = self.apps.entry(row.owner).or_insert_with(|| App {
                incomplete_history: now >= KEEP,
                ..App::default()
            });
            let continued = steady && a.previous.is_some();
            let delta = a
                .previous
                .filter(|_| steady)
                .and_then(|old| row.total.delta(old));
            if continued && delta.is_none() {
                self.skipped += 1;
            }
            if delta.is_none() || sample.skipped > 0 {
                a.continuous_since = now;
                a.recent.clear();
            }
            if let Some(bytes) = delta {
                a.recent.push_back((now, bytes));
            }
            a.previous = Some(row.total);
            a.series.record(now, delta);
            let mut next = BTreeMap::new();
            let mut by_peer = BTreeMap::<Destination, Option<Bytes>>::new();
            let mut duplicates = BTreeSet::new();
            for (socket, value) in row.flows {
                if next.insert(socket, value).is_some() {
                    duplicates.insert(socket);
                }
            }
            for s in duplicates {
                next.remove(&s);
                self.skipped += 1;
            }
            for (flow, bytes) in &next {
                let bucket = by_peer.entry((flow.udp, flow.remote)).or_default();
                if let Some(d) = a
                    .sockets
                    .get(flow)
                    .filter(|_| continued)
                    .and_then(|old| bytes.delta(*old))
                {
                    bucket.get_or_insert_with(Bytes::default).add(d);
                }
            }
            a.sockets = next;
            for (dest, value) in by_peer {
                if !a.peers.contains_key(&dest) {
                    if peers >= MAX_PEERS {
                        self.skipped += 1;
                        a.incomplete_history = true;
                        continue;
                    }
                    peers += 1;
                    let new_at = (steady && !a.incomplete_history).then_some(now);
                    a.peers.insert(
                        dest,
                        Peer {
                            new_at,
                            ..Peer::default()
                        },
                    );
                }
                a.peers.get_mut(&dest).unwrap().record(now, value);
            }
        }
        for (owner, app) in &mut self.apps {
            if !present.contains(owner) {
                app.previous = None;
                app.sockets.clear();
            }
        }
    }
    pub fn view(&self, now: u32, seconds: u32) -> View {
        let from = (now / BIN + 1).saturating_sub(seconds / BIN) * BIN;
        let apps = self
            .apps
            .iter()
            .filter_map(|(owner, a)| {
                let total = a.series.totals(from)?;
                let mut chart = vec![None; ((now - from) / BIN + 1) as usize];
                for b in a.series.0.iter().filter(|b| b.at >= from) {
                    chart[((b.at - from) / BIN) as usize] = b.bytes.map(|n| [n.tx, n.rx]);
                }
                let peers = a
                    .peers
                    .iter()
                    .filter_map(|(&(udp, remote), p)| {
                        let total = p.series.totals(from)?;
                        Some(PeerView {
                            ip: remote.ip(),
                            port: remote.port(),
                            protocol: if udp { "UDP" } else { "TCP" },
                            scope: scope(remote.ip()),
                            total,
                            new: p.new_at.is_some_and(|t| t >= from),
                            interval: p.interval(now.saturating_sub(seconds - 1)),
                        })
                    })
                    .collect();
                let mut recent = Bytes::default();
                for (_, n) in &a.recent {
                    recent.add(*n);
                }
                let high_upload = self.last == Some(now)
                    && now >= a.continuous_since + 300
                    && a.previous.is_some()
                    && recent.tx >= 10 * 1024 * 1024
                    && recent.tx >= recent.rx.saturating_mul(10);
                Some(AppView {
                    id: format!("{}-{}", owner.pid, owner.start),
                    name: owner.name.clone(),
                    pid: owner.pid,
                    total,
                    chart,
                    high_upload,
                    peers,
                })
            })
            .collect();
        View {
            apps,
            skipped: self.skipped,
            gaps: self.gaps.iter().copied().filter(|t| *t >= from).collect(),
            from,
        }
    }
}

#[cfg(test)]
mod tests;
