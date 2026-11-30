//! Read-only local network and fixed-volume metrics. No packet capture,
//! network requests, arbitrary paths or per-process traffic inspection.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

use windows_sys::Win32::{
    NetworkManagement::IpHelper::{
        FreeMibTable, GetBestInterface, GetBestInterfaceEx, GetIfTable2, MIB_IF_ROW2, MIB_IF_TABLE2,
    },
    Networking::WinSock::{AF_INET6, IN6_ADDR, IN6_ADDR_0, SOCKADDR_IN6},
    Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives},
    System::Performance::PDH_HCOUNTER,
};

use crate::hardware::{Query, rows};

const MAX_INTERFACES: usize = 512;
const FIXED_DRIVE: u32 = 3;
const OPER_UP: i32 = 1;
const ETHERNET: u32 = 6;
const WIFI: u32 = 71;
const LOOPBACK: u32 = 24;
const RETRY: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InterfaceChoice {
    pub id: String,
    pub label: String,
    pub connected: bool,
}

#[derive(Debug, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IoSources {
    pub interfaces: Option<Vec<InterfaceChoice>>,
    pub volumes: Option<Vec<String>>,
    pub automatic_interface: Option<String>,
}

#[derive(Debug, Clone)]
struct Interface {
    choice: InterfaceChoice,
    kind: u32,
    index: u32,
    received: u64,
    sent: u64,
    receive_speed: u64,
    transmit_speed: u64,
}

struct IfTable(*mut MIB_IF_TABLE2);

impl Drop for IfTable {
    fn drop(&mut self) {
        // SAFETY: the non-null table is allocated by GetIfTable2 and owned here.
        unsafe { FreeMibTable(self.0.cast()) };
    }
}

fn interfaces() -> Option<Vec<Interface>> {
    let mut table = std::ptr::null_mut();
    // SAFETY: writable output pointer; the successful allocation is freed once.
    if unsafe { GetIfTable2(&mut table) } != 0 || table.is_null() {
        return None;
    }
    let table = IfTable(table);
    // SAFETY: Windows returns a variable-length table; use its entry count
    // and the address of the first inline row, without forming a one-row slice.
    let count = unsafe { (*table.0).NumEntries as usize }.min(MAX_INTERFACES);
    if count == 0 {
        return Some(Vec::new());
    }
    let first = unsafe { std::ptr::addr_of!((*table.0).Table).cast::<MIB_IF_ROW2>() };
    let entries = unsafe { std::slice::from_raw_parts(first, count) };
    let mut result = Vec::new();
    for row in entries {
        if row.Type == LOOPBACK {
            continue;
        }
        let guid = row.InterfaceGuid;
        let mut id = format!("{:08x}{:04x}{:04x}", guid.data1, guid.data2, guid.data3);
        use std::fmt::Write as _;
        for byte in guid.data4 {
            let _ = write!(id, "{byte:02x}");
        }
        if id.bytes().all(|byte| byte == b'0') {
            continue;
        }
        let end = row
            .Alias
            .iter()
            .position(|unit| *unit == 0)
            .unwrap_or(row.Alias.len());
        let label = String::from_utf16_lossy(&row.Alias[..end]);
        let label: String = label
            .chars()
            .filter(|ch| !ch.is_control())
            .take(128)
            .collect();
        result.push(Interface {
            choice: InterfaceChoice {
                id,
                label,
                connected: row.OperStatus == OPER_UP,
            },
            kind: row.Type,
            index: row.InterfaceIndex,
            received: row.InOctets,
            sent: row.OutOctets,
            receive_speed: row.ReceiveLinkSpeed,
            transmit_speed: row.TransmitLinkSpeed,
        });
    }
    result.sort_by(|a, b| a.choice.id.cmp(&b.choice.id));
    result.dedup_by(|a, b| a.choice.id == b.choice.id);
    Some(result)
}

pub fn valid_interface_id(id: &str) -> bool {
    id.is_empty()
        || (id.len() == 32
            && id
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

pub fn valid_volume(volume: &str) -> bool {
    let bytes = volume.as_bytes();
    bytes.len() == 2 && bytes[0].is_ascii_uppercase() && bytes[1] == b':'
}

fn root(volume: &str) -> Option<[u16; 4]> {
    valid_volume(volume).then(|| {
        [
            u16::from(volume.as_bytes()[0]),
            u16::from(b':'),
            u16::from(b'\\'),
            0,
        ]
    })
}

fn fixed_volumes() -> Option<Vec<String>> {
    // SAFETY: no pointers; returns a bitmask of mounted drive letters.
    let mask = unsafe { GetLogicalDrives() };
    if mask == 0 {
        return None;
    }
    let mut result = Vec::new();
    for index in 0..26 {
        if mask & (1 << index) == 0 {
            continue;
        }
        let volume = format!("{}:", char::from(b'A' + index as u8));
        if is_fixed(&volume) {
            result.push(volume);
        }
    }
    Some(result)
}

fn is_fixed(volume: &str) -> bool {
    root(volume).is_some_and(|path| {
        // SAFETY: validated, NUL-terminated local drive root only.
        unsafe { GetDriveTypeW(path.as_ptr()) == FIXED_DRIVE }
    })
}

// Reference destinations for local routing-table lookups only: no packets,
// sockets, DNS queries or connectivity checks.
fn route_indices() -> [Option<u32>; 2] {
    let mut index = 0;
    // SAFETY: IPv4 in network byte order; writable output index.
    let status = unsafe { GetBestInterface(u32::from_ne_bytes([1, 1, 1, 1]), &mut index) };
    let ipv4 = (status == 0 && index != 0).then_some(index);
    let address = SOCKADDR_IN6 {
        sin6_family: AF_INET6,
        sin6_addr: IN6_ADDR {
            u: IN6_ADDR_0 {
                Byte: [0x26, 0x06, 0x47, 0, 0x47, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x11, 0x11],
            },
        },
        ..SOCKADDR_IN6::default()
    };
    index = 0;
    // SAFETY: initialized IPv6 sockaddr and writable index.
    let status =
        unsafe { GetBestInterfaceEx((&address as *const SOCKADDR_IN6).cast(), &mut index) };
    let ipv6 = (status == 0 && index != 0).then_some(index);
    [ipv4, ipv6]
}

fn select_automatic(rows: &[Interface], routes: [Option<u32>; 2]) -> Option<&Interface> {
    for index in routes.into_iter().flatten() {
        if let Some(row) = rows
            .iter()
            .find(|row| row.index == index && row.choice.connected)
        {
            return Some(row);
        }
    }
    // LAN-only fallback: never guess between several connected candidates.
    let mut candidates = rows
        .iter()
        .filter(|row| row.choice.connected && matches!(row.kind, ETHERNET | WIFI));
    let first = candidates.next()?;
    candidates.next().is_none().then_some(first)
}

pub fn sources() -> IoSources {
    let rows = interfaces();
    let automatic_interface = rows
        .as_ref()
        .and_then(|rows| select_automatic(rows, route_indices()))
        .map(|row| row.choice.id.clone());
    IoSources {
        interfaces: rows.map(|rows| rows.into_iter().map(|row| row.choice).collect()),
        volumes: fixed_volumes(),
        automatic_interface,
    }
}

#[derive(Debug, Clone, Copy, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkSample {
    pub download: Option<f64>,
    pub upload: Option<f64>,
    pub utilization: Option<f64>,
    pub connected: bool,
    pub source_revision: Option<u32>,
}

fn rate(old: u64, new: u64, elapsed: f64) -> Option<f64> {
    if !elapsed.is_finite() || !(0.1..=15.0).contains(&elapsed) {
        return None;
    }
    Some(new.checked_sub(old)? as f64 / elapsed)
}

fn network_delta(old: &Interface, new: &Interface, elapsed: f64) -> NetworkSample {
    if !new.choice.connected || !old.choice.connected || old.index != new.index {
        return NetworkSample {
            connected: new.choice.connected,
            ..NetworkSample::default()
        };
    }
    let download = rate(old.received, new.received, elapsed);
    let upload = rate(old.sent, new.sent, elapsed);
    let fraction = |bytes: Option<f64>, speed: u64| {
        if speed == 0 || speed == u64::MAX {
            return None;
        }
        bytes.map(|bytes| (bytes * 800.0 / speed as f64).clamp(0.0, 100.0))
    };
    NetworkSample {
        download,
        upload,
        utilization: fraction(download, new.receive_speed)
            .zip(fraction(upload, new.transmit_speed))
            .map(|(rx, tx)| rx.max(tx)),
        connected: true,
        source_revision: None,
    }
}

// Opaque process-local history epoch, not an interface identifier.
static NEXT_AUTO_REVISION: AtomicU32 = AtomicU32::new(1);

#[derive(Default)]
struct NetworkReader {
    previous: BTreeMap<String, Interface>,
    at: Option<Instant>,
    last_automatic: Option<String>,
    automatic_revision: u32,
}

impl NetworkReader {
    fn sample(&mut self, now: Instant) -> (BTreeMap<String, NetworkSample>, Option<NetworkSample>) {
        let Some(rows) = interfaces() else {
            self.previous.clear();
            self.at = None;
            self.last_automatic = None;
            return (BTreeMap::new(), None);
        };
        let automatic = select_automatic(&rows, route_indices()).map(|row| row.choice.id.clone());
        let elapsed = self.at.map(|old| now.duration_since(old).as_secs_f64());
        let readings: BTreeMap<_, _> = rows
            .iter()
            .map(|row| {
                let sample = self.previous.get(&row.choice.id).zip(elapsed).map_or(
                    NetworkSample {
                        connected: row.choice.connected,
                        ..NetworkSample::default()
                    },
                    |(old, elapsed)| network_delta(old, row, elapsed),
                );
                (row.choice.id.clone(), sample)
            })
            .collect();
        // Clear automatic history on a source change instead of joining
        // unrelated interface rates into a single graph.
        let changed = self.last_automatic != automatic;
        if changed {
            self.automatic_revision = NEXT_AUTO_REVISION.fetch_add(1, Ordering::Relaxed);
        }
        let auto_sample = automatic.as_ref().and_then(|id| {
            let mut sample = if changed {
                NetworkSample {
                    connected: true,
                    ..NetworkSample::default()
                }
            } else {
                readings.get(id).copied()?
            };
            sample.source_revision = Some(self.automatic_revision);
            Some(sample)
        });
        self.last_automatic = automatic;
        self.previous = rows
            .into_iter()
            .map(|row| (row.choice.id.clone(), row))
            .collect();
        self.at = Some(now);
        (readings, auto_sample)
    }
}

#[derive(Debug, Clone, Copy, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageSample {
    pub total: Option<u64>,
    pub free: Option<u64>,
    pub read: Option<f64>,
    pub write: Option<f64>,
    pub activity: Option<f64>,
}

fn capacity(volume: &str) -> Option<(u64, u64)> {
    if !is_fixed(volume) {
        return None;
    }
    let path = root(volume)?;
    let mut total = 0;
    let mut free = 0;
    // SAFETY: local fixed volume root and writable u64 output pointers.
    // Use caller-available free bytes with caller-visible total (quota aware).
    if unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut free, &mut total, std::ptr::null_mut()) }
        == 0
        || total == 0
    {
        return None;
    }
    Some((total, free.min(total)))
}

#[derive(Default)]
struct DiskQuery {
    query: Option<Query>,
    read: Option<PDH_HCOUNTER>,
    write: Option<PDH_HCOUNTER>,
    idle: Option<PDH_HCOUNTER>,
}

impl DiskQuery {
    fn open() -> Self {
        let Some(query) = Query::open() else {
            return Self::default();
        };
        Self {
            read: query.add(r"\LogicalDisk(*)\Disk Read Bytes/sec"),
            write: query.add(r"\LogicalDisk(*)\Disk Write Bytes/sec"),
            idle: query.add(r"\LogicalDisk(*)\% Idle Time"),
            query: Some(query),
        }
    }

    fn sample(&self, volumes: &BTreeSet<String>) -> BTreeMap<String, StorageSample> {
        let collected = self.query.as_ref().is_some_and(Query::collect);
        let read = collected
            .then(|| rows(self.read))
            .flatten()
            .unwrap_or_default();
        let write = collected
            .then(|| rows(self.write))
            .flatten()
            .unwrap_or_default();
        let idle = collected
            .then(|| rows(self.idle))
            .flatten()
            .unwrap_or_default();
        volumes
            .iter()
            .filter_map(|volume| {
                let (total, free) = capacity(volume)?;
                let lookup = |items: &[(String, f64)]| {
                    items
                        .iter()
                        .find(|(name, _)| name.eq_ignore_ascii_case(volume))
                        .map(|(_, value)| *value)
                };
                Some((
                    volume.clone(),
                    StorageSample {
                        total: Some(total),
                        free: Some(free),
                        read: lookup(&read),
                        write: lookup(&write),
                        activity: lookup(&idle).map(|value| (100.0 - value).clamp(0.0, 100.0)),
                    },
                ))
            })
            .collect()
    }
}

#[derive(Debug, Default, Clone)]
pub struct IoSample {
    networks: BTreeMap<String, NetworkSample>,
    automatic: Option<NetworkSample>,
    storage: BTreeMap<String, StorageSample>,
}

impl IoSample {
    pub fn network(&self, id: &str) -> Option<NetworkSample> {
        if id.is_empty() {
            self.automatic
        } else {
            self.networks.get(id).copied()
        }
    }

    pub fn volume(&self, letter: &str) -> Option<StorageSample> {
        self.storage.get(letter).copied()
    }
}

static COLLECTING: AtomicBool = AtomicBool::new(false);

struct Guard;
impl Drop for Guard {
    fn drop(&mut self) {
        COLLECTING.store(false, Ordering::Release);
    }
}

type Latest = Arc<Mutex<Option<(Instant, Arc<IoSample>)>>>;

/// One demand-driven collector for all network and storage widgets.
/// No provider calls under the widget lock, no unbounded queues.
pub struct IoReader {
    _stop: mpsc::Sender<()>,
    latest: Latest,
    freshness: Duration,
}

impl IoReader {
    pub fn start(network: bool, volumes: BTreeSet<String>, interval: Duration) -> Option<Self> {
        if (!network && volumes.is_empty()) || COLLECTING.swap(true, Ordering::AcqRel) {
            return None;
        }
        let guard = Guard;
        let (stop, receiver) = mpsc::channel::<()>();
        let latest: Latest = Arc::new(Mutex::new(None));
        let output = latest.clone();
        std::thread::Builder::new()
            .name("aether-io-metrics".into())
            .spawn(move || {
                let _guard = guard;
                let mut network_reader = NetworkReader::default();
                let mut disk = DiskQuery::default();
                let mut retry_at = Instant::now();
                let mut disk_valid = false;
                loop {
                    let now = Instant::now();
                    if !volumes.is_empty() && now >= retry_at {
                        if !disk_valid {
                            disk = DiskQuery::open();
                        }
                        retry_at = now + RETRY;
                    }
                    let mut sample = IoSample::default();
                    if network {
                        (sample.networks, sample.automatic) = network_reader.sample(now);
                    }
                    if !volumes.is_empty() {
                        sample.storage = disk.sample(&volumes);
                        disk_valid = sample.storage.values().any(|item| {
                            item.read.is_some() || item.write.is_some() || item.activity.is_some()
                        });
                    }
                    if let Ok(mut latest) = output.lock() {
                        *latest = Some((now, Arc::new(sample)));
                    }
                    if !matches!(
                        receiver.recv_timeout(interval),
                        Err(mpsc::RecvTimeoutError::Timeout)
                    ) {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Self {
            _stop: stop,
            latest,
            freshness: interval * 2 + Duration::from_secs(2),
        })
    }

    pub fn latest(&self) -> Option<Arc<IoSample>> {
        let latest = self.latest.try_lock().ok()?;
        let (time, sample) = latest.as_ref()?;
        (time.elapsed() < self.freshness).then(|| sample.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_arbitrary_paths_and_noncanonical_ids() {
        assert!(valid_volume("C:"));
        assert!(!valid_volume("C:\\Windows"));
        assert!(!valid_volume("c:"));
        assert!(!valid_volume("\\\\server"));
        assert!(valid_interface_id(""));
        assert!(valid_interface_id("0123456789abcdef0123456789abcdef"));
        assert!(!valid_interface_id("0123456789abcdef0123456789abcdeZ"));
    }

    #[test]
    fn automatic_prefers_route_over_link_speed_and_never_guesses() {
        let adapter = |index: u32, kind, connected, speed| Interface {
            choice: InterfaceChoice {
                id: index.to_string(),
                label: String::new(),
                connected,
            },
            kind,
            index,
            received: 0,
            sent: 0,
            receive_speed: speed,
            transmit_speed: speed,
        };
        let mut rows = vec![
            adapter(1, ETHERNET, true, 10_000_000_000),
            adapter(2, WIFI, true, 100_000_000),
            adapter(3, 131, true, 1_000_000),
        ];
        assert_eq!(
            select_automatic(&rows, [Some(2), Some(1)]).unwrap().index,
            2
        );
        assert_eq!(
            select_automatic(&rows, [None, Some(3)]).unwrap().index,
            3
        );
        assert!(select_automatic(&rows, [None, None]).is_none());
        rows[1].choice.connected = false;
        assert_eq!(
            select_automatic(&rows, [Some(2), Some(3)]).unwrap().index,
            3
        );
        assert_eq!(
            select_automatic(&rows, [Some(2), None]).unwrap().index,
            1
        );
    }

    #[test]
    fn computes_link_utilization_and_rejects_disconnected_interfaces() {
        let old = Interface {
            choice: InterfaceChoice {
                id: "test".into(),
                label: "test".into(),
                connected: true,
            },
            kind: ETHERNET,
            index: 1,
            received: 100,
            sent: 100,
            receive_speed: 8_000,
            transmit_speed: 8_000,
        };
        let mut next = old.clone();
        next.received += 1_000;
        next.sent += 500;
        let reading = network_delta(&old, &next, 2.0);
        assert_eq!(reading.download, Some(500.0));
        assert_eq!(reading.upload, Some(250.0));
        assert_eq!(reading.utilization, Some(50.0));
        next.choice.connected = false;
        assert!(network_delta(&old, &next, 2.0).download.is_none());
        next.choice.connected = true;
        next.index = 2;
        assert!(network_delta(&old, &next, 2.0).download.is_none());
    }

    #[test]
    fn computes_rates_from_elapsed_time_and_rejects_reset() {
        assert_eq!(rate(100, 2100, 2.0), Some(1000.0));
        assert_eq!(rate(100, 100, 2.0), Some(0.0));
        assert_eq!(rate(100, 99, 2.0), None);
        assert_eq!(rate(100, 200, 20.0), None);
        assert_eq!(rate(100, 200, 0.0), None);
    }
}
