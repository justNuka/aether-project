//! Demand-driven, read-only Windows GPU and thermal telemetry.
//! Potentially slow driver/PDH calls run off the overlay lifecycle thread.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

use windows_sys::Win32::System::Performance::{
    PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PdhAddEnglishCounterW,
    PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
};

// Formatting flags from the Windows SDK pdh.h, not exported by windows-sys 0.61.
// Preserve raw units and avoid capping individual counter values at 100.
const PDH_FMT_NOSCALE: u32 = 0x0000_1000;
const PDH_FMT_NOCAP100: u32 = 0x0000_8000;

const MAX_COUNTER_BYTES: usize = 4 * 1024 * 1024;
const MORE_DATA: u32 = 0x800007d2;
const RETRY_INTERVAL: Duration = Duration::from_secs(30);

#[derive(Debug, Default, Clone, Copy, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HardwareSample {
    pub gpu_percent: Option<f64>,
    pub gpu_dedicated_bytes: Option<f64>,
    pub gpu_shared_bytes: Option<f64>,
    pub gpu_temperature: Option<f64>,
    pub gpu_memory_mhz: Option<f64>,
    pub thermal_zone_temperature: Option<f64>,
}

pub(crate) struct Query(PDH_HQUERY);

impl Query {
    pub(crate) fn open() -> Option<Self> {
        let mut handle = std::ptr::null_mut();
        // SAFETY: local live data source; initialized output handle.
        if unsafe { PdhOpenQueryW(std::ptr::null(), 0, &mut handle) } != 0 || handle.is_null() {
            return None;
        }
        Some(Self(handle))
    }

    pub(crate) fn add(&self, path: &str) -> Option<PDH_HCOUNTER> {
        let path: Vec<u16> = path.encode_utf16().chain([0]).collect();
        let mut counter = std::ptr::null_mut();
        // SAFETY: query is owned by this worker; path is NUL-terminated.
        (unsafe { PdhAddEnglishCounterW(self.0, path.as_ptr(), 0, &mut counter) } == 0
            && !counter.is_null())
        .then_some(counter)
    }

    pub(crate) fn collect(&self) -> bool {
        // SAFETY: valid owned query; called only by the owning worker.
        unsafe { PdhCollectQueryData(self.0) == 0 }
    }
}

impl Drop for Query {
    fn drop(&mut self) {
        // SAFETY: successful query registration is owned by this guard.
        unsafe { PdhCloseQuery(self.0) };
    }
}

pub(crate) type CounterRows = Vec<(String, f64)>;

pub(crate) fn rows(counter: Option<PDH_HCOUNTER>) -> Option<CounterRows> {
    let counter = counter?;
    let format = PDH_FMT_DOUBLE | PDH_FMT_NOCAP100 | PDH_FMT_NOSCALE;
    let mut bytes = 0u32;
    let mut count = 0u32;
    // SAFETY: size probe uses null data buffer, writable size/count.
    let status = unsafe {
        PdhGetFormattedCounterArrayW(
            counter,
            format,
            &mut bytes,
            &mut count,
            std::ptr::null_mut(),
        )
    };
    if status != MORE_DATA || bytes == 0 || bytes as usize > MAX_COUNTER_BYTES {
        return None;
    }
    // Zero every byte, including trailing string storage and padding, and
    // ensure alignment for the provider's array of C structs.
    let size = std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
    let mut buffer = vec![0u64; (bytes as usize).div_ceil(8)];
    let capacity = buffer.len() * 8;
    bytes = capacity as u32;
    let items = buffer.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
    // SAFETY: this Windows ABI needs at most eight-byte alignment; the
    // buffer is initialized and writable for the advertised byte capacity.
    if unsafe { PdhGetFormattedCounterArrayW(counter, format, &mut bytes, &mut count, items) } != 0
        || bytes as usize > capacity
        || count as usize > bytes as usize / size
    {
        return None;
    }
    let start = buffer.as_ptr() as usize;
    let end = start + bytes as usize;
    let names_start = start + count as usize * size;
    // SAFETY: the successful call returned count initialized C items within
    // the aligned allocation, as checked above. The buffer remains alive.
    let items = unsafe { std::slice::from_raw_parts(items, count as usize) };
    let mut result = Vec::new();
    for item in items {
        if !matches!(item.FmtValue.CStatus, 0 | 1) {
            continue;
        }
        let address = item.szName as usize;
        if address < names_start || address >= end || !address.is_multiple_of(2) {
            continue;
        }
        // SAFETY: the provider returned this string within the owned buffer.
        // Limit reads to the returned byte range and a bounded name length.
        let name =
            unsafe { std::slice::from_raw_parts(item.szName, ((end - address) / 2).min(1024)) };
        let Some(length) = name.iter().position(|unit| *unit == 0) else {
            continue;
        };
        // SAFETY: PDH_FMT_DOUBLE selects the doubleValue union field.
        let value = unsafe { item.FmtValue.Anonymous.doubleValue };
        if value.is_finite() && value >= 0.0 {
            result.push((String::from_utf16_lossy(&name[..length]), value));
        }
    }
    (!result.is_empty()).then_some(result)
}

// Windows GPU Engine rows are per process. Sum process contributions to the
// same physical engine, then take the busiest engine (not a sum of engines).
fn busiest_engine(rows: &[(String, f64)]) -> Option<f64> {
    let mut engines = BTreeMap::<(u32, u32, u32, u32), f64>::new();
    for (name, value) in rows {
        let Some((pid, _)) = name.split_once("_luid_") else {
            continue;
        };
        if !pid
            .strip_prefix("pid_")
            .is_some_and(|id| id.parse::<u32>().is_ok())
        {
            continue;
        }
        let Some((high, low, physical)) = adapter_key(name) else {
            continue;
        };
        let Some(engine) = name
            .split_once("_eng_")
            .and_then(|(_, rest)| rest.split(['_', '#']).next())
            .and_then(|number| number.parse::<u32>().ok())
        else {
            continue;
        };
        *engines.entry((high, low, physical, engine)).or_default() += value;
    }
    engines
        .into_values()
        .reduce(f64::max)
        .map(|value| value.clamp(0.0, 100.0))
}

fn total_bytes(rows: &[(String, f64)]) -> Option<f64> {
    let mut adapters = BTreeMap::<(u32, u32, u32), f64>::new();
    for (name, value) in rows {
        if let Some(key) = adapter_key(name) {
            adapters
                .entry(key)
                .and_modify(|old| *old = old.max(*value))
                .or_insert(*value);
        }
    }
    (!adapters.is_empty()).then(|| adapters.into_values().sum())
}

// PDH adapter instance names contain boot-local LUID and physical index.
// They remain native-only; no PID, identifier or provider string is exported.
fn adapter_key(name: &str) -> Option<(u32, u32, u32)> {
    let (_, rest) = name.split_once("luid_")?;
    let (high, rest) = rest.split_once('_')?;
    let (low, rest) = rest.split_once("_phys_")?;
    let physical = rest.split(['_', '#']).next()?.parse().ok()?;
    Some((
        u32::from_str_radix(high.strip_prefix("0x")?, 16).ok()?,
        u32::from_str_radix(low.strip_prefix("0x")?, 16).ok()?,
        physical,
    ))
}

fn zone_celsius(kelvin: f64) -> Option<f64> {
    let value = kelvin - 273.15;
    (-50.0..=150.0).contains(&value).then_some(value)
}

// Documented d3dkmthk.h ABI. The adapter performance structure is not
// exposed consistently by windows-sys. Explicit padding retains its 64-bit
// member alignment on all Windows architectures. No undocumented query.
#[repr(C)]
struct Luid {
    low: u32,
    high: i32,
}
#[repr(C)]
struct OpenAdapter {
    luid: Luid,
    handle: u32,
}
#[repr(C)]
struct CloseAdapter {
    handle: u32,
}
#[repr(C)]
struct QueryAdapter {
    handle: u32,
    kind: i32,
    data: *mut std::ffi::c_void,
    size: u32,
}
#[repr(C, align(8))]
#[derive(Default)]
struct AdapterPerfData {
    physical_index: u32,
    padding: u32,
    memory_frequency: u64,
    max_memory_frequency: u64,
    max_memory_frequency_oc: u64,
    memory_bandwidth: u64,
    pcie_bandwidth: u64,
    fan_rpm: u32,
    power: u32,
    temperature: u32,
    power_state_override: u8,
    tail_padding: [u8; 3],
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn D3DKMTOpenAdapterFromLuid(data: *mut OpenAdapter) -> i32;
    fn D3DKMTQueryAdapterInfo(data: *const QueryAdapter) -> i32;
    fn D3DKMTCloseAdapter(data: *const CloseAdapter) -> i32;
}

struct Adapter(u32);

impl Adapter {
    fn open(high: u32, low: u32) -> Option<Self> {
        let mut data = OpenAdapter {
            luid: Luid {
                low,
                high: high as i32,
            },
            handle: 0,
        };
        // SAFETY: documented ABI with an initialized writable output struct.
        let status = unsafe { D3DKMTOpenAdapterFromLuid(&mut data) };
        if status < 0 || data.handle == 0 {
            return None;
        }
        Some(Self(data.handle))
    }

    fn performance(&self, physical_index: u32) -> Option<AdapterPerfData> {
        let mut data = AdapterPerfData {
            physical_index,
            ..AdapterPerfData::default()
        };
        let query = QueryAdapter {
            handle: self.0,
            kind: 62, // KMTQAITYPE_ADAPTERPERFDATA
            data: (&mut data as *mut AdapterPerfData).cast(),
            size: std::mem::size_of::<AdapterPerfData>() as u32,
        };
        // SAFETY: owned adapter, documented query, exact initialized ABI buffer.
        let status = unsafe { D3DKMTQueryAdapterInfo(&query) };
        (status >= 0).then_some(data)
    }
}

impl Drop for Adapter {
    fn drop(&mut self) {
        // SAFETY: each successful open owns one handle, closed exactly once.
        unsafe { D3DKMTCloseAdapter(&CloseAdapter { handle: self.0 }) };
    }
}

#[derive(Default)]
struct GpuQuery {
    query: Option<Query>,
    engine: Option<PDH_HCOUNTER>,
    dedicated: Option<PDH_HCOUNTER>,
    shared: Option<PDH_HCOUNTER>,
}

impl GpuQuery {
    fn open() -> Self {
        let Some(query) = Query::open() else {
            return Self::default();
        };
        Self {
            engine: query.add(r"\GPU Engine(*)\Utilization Percentage"),
            dedicated: query.add(r"\GPU Adapter Memory(*)\Dedicated Usage"),
            shared: query.add(r"\GPU Adapter Memory(*)\Shared Usage"),
            query: Some(query),
        }
    }

    fn sample(&self, result: &mut HardwareSample) {
        if !self.query.as_ref().is_some_and(Query::collect) {
            return;
        }
        let engine = rows(self.engine);
        let dedicated = rows(self.dedicated);
        let shared = rows(self.shared);
        result.gpu_percent = engine.as_deref().and_then(busiest_engine);
        result.gpu_dedicated_bytes = dedicated.as_deref().and_then(total_bytes);
        result.gpu_shared_bytes = shared.as_deref().and_then(total_bytes);
        let adapters: BTreeSet<_> = dedicated
            .iter()
            .chain(shared.iter())
            .chain(engine.iter())
            .flat_map(|items| items.iter().filter_map(|(name, _)| adapter_key(name)))
            .collect();
        // Keep the work bounded on pathological provider output. These queries
        // may wake a sleeping adapter; only run when GPU/thermal widgets exist.
        for (high, low, physical) in adapters.into_iter().take(16) {
            let Some(data) =
                Adapter::open(high, low).and_then(|adapter| adapter.performance(physical))
            else {
                continue;
            };
            let celsius = f64::from(data.temperature) / 10.0;
            // Zero is commonly the unsupported/unpopulated driver value.
            if (0.1..=150.0).contains(&celsius) {
                result.gpu_temperature = Some(
                    result
                        .gpu_temperature
                        .map_or(celsius, |old| old.max(celsius)),
                );
            }
            let mhz = data.memory_frequency as f64 / 1_000_000.0;
            if (1.0..=100_000.0).contains(&mhz) {
                result.gpu_memory_mhz = Some(result.gpu_memory_mhz.map_or(mhz, |old| old.max(mhz)));
            }
        }
    }
}

struct ThermalQuery {
    query: Query,
    counter: PDH_HCOUNTER,
}

impl ThermalQuery {
    fn open() -> Option<Self> {
        let query = Query::open()?;
        let counter = query.add(r"\Thermal Zone Information(*)\Temperature")?;
        Some(Self { query, counter })
    }

    fn sample(&self) -> Option<f64> {
        if !self.query.collect() {
            return None;
        }
        rows(Some(self.counter))?
            .into_iter()
            .filter_map(|(_, kelvin)| zone_celsius(kelvin))
            .reduce(f64::max)
    }
}

type Latest = Arc<Mutex<Option<(Instant, HardwareSample)>>>;

/// A single sampler per active widget watcher. Dropping the sender disconnects
/// the worker, which releases queries after any in-flight OS call returns.
/// No OS query is made on a UI thread or while holding the widget-state lock.
pub struct HardwareReader {
    _stop: mpsc::Sender<()>,
    latest: Latest,
    freshness: Duration,
}

// A stopped watcher can leave an in-flight driver call. Do not start a
// second collector until the first one actually exits; retry on the caller's
// normal cadence instead. This also bounds threads during rapid save/edit.
static COLLECTING: AtomicBool = AtomicBool::new(false);

struct CollectorGuard;

impl Drop for CollectorGuard {
    fn drop(&mut self) {
        COLLECTING.store(false, Ordering::Release);
    }
}

impl HardwareReader {
    pub fn start(gpu: bool, zones: bool, interval: Duration) -> Option<Self> {
        if (!gpu && !zones) || COLLECTING.swap(true, Ordering::AcqRel) {
            return None;
        }
        let guard = CollectorGuard;
        let (stop, receiver) = mpsc::channel::<()>();
        let latest: Latest = Arc::new(Mutex::new(None));
        let output = latest.clone();
        std::thread::Builder::new()
            .name("aether-hardware".into())
            .spawn(move || {
                let _guard = guard;
                let mut gpu_query = GpuQuery::default();
                let mut thermal = None;
                let mut retry_at = Instant::now();
                let mut last = HardwareSample::default();
                loop {
                    let now = Instant::now();
                    if now >= retry_at {
                        if gpu
                            && last.gpu_percent.is_none()
                            && last.gpu_dedicated_bytes.is_none()
                            && last.gpu_shared_bytes.is_none()
                        {
                            gpu_query = GpuQuery::open();
                        }
                        if zones && last.thermal_zone_temperature.is_none() {
                            thermal = ThermalQuery::open();
                        }
                        retry_at = now + RETRY_INTERVAL;
                    }
                    let mut sample = HardwareSample::default();
                    if gpu {
                        gpu_query.sample(&mut sample);
                    }
                    if let Some(query) = &thermal {
                        sample.thermal_zone_temperature = query.sample();
                    }
                    last = sample;
                    if let Ok(mut latest) = output.lock() {
                        *latest = Some((now, sample));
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

    pub fn latest(&self) -> HardwareSample {
        self.latest
            .try_lock()
            .ok()
            .and_then(|latest| *latest)
            .filter(|(time, _)| time.elapsed() < self.freshness)
            .map_or_else(HardwareSample::default, |(_, sample)| sample)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aggregates_processes_per_engine_not_across_engines() {
        let rows = vec![
            ("pid_1_luid_0x0_0x12_phys_0_eng_0_engtype_3D".into(), 20.0),
            ("pid_2_luid_0x0_0x12_phys_0_eng_0_engtype_3D".into(), 35.0),
            ("pid_1_luid_0x0_0x12_phys_0_eng_1_engtype_Copy".into(), 40.0),
            ("pid_1_luid_0x0_0x13_phys_0_eng_0_engtype_3D".into(), 50.0),
        ];
        assert_eq!(busiest_engine(&rows), Some(55.0));
        assert_eq!(busiest_engine(&[]), None);
    }

    #[test]
    fn validates_adapter_and_temperature_units() {
        assert_eq!(adapter_key("luid_0x0_0x12_phys_1"), Some((0, 18, 1)));
        assert_eq!(adapter_key("unknown"), None);
        let bytes = vec![
            ("luid_0x0_0x12_phys_1".into(), 100.0),
            ("luid_0x0_0x12_phys_1#1".into(), 100.0),
            ("luid_0x0_0x13_phys_0".into(), 200.0),
        ];
        assert_eq!(total_bytes(&bytes), Some(300.0));
        assert_eq!(total_bytes(&[]), None);
        assert!((zone_celsius(300.0).unwrap() - 26.85).abs() < 0.001);
        assert_eq!(zone_celsius(0.0), None);
        assert_eq!(std::mem::size_of::<AdapterPerfData>(), 64);
        assert_eq!(std::mem::offset_of!(AdapterPerfData, temperature), 56);
    }
}
