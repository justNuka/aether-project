//! Optional read-only client of an independently running LibreHardwareMonitor.
//! No drivers, elevation, process launch, network endpoints or WMI methods.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

use serde::Serialize;
use windows::{
    Win32::System::{
        Com::{
            CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
            CoSetProxyBlanket, CoUninitialize, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL,
            RPC_C_IMP_LEVEL_IMPERSONATE,
        },
        Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE},
        Variant::{VARIANT, VT_BSTR, VT_R4, VT_R8, VariantClear},
        Wmi::{
            IWbemClassObject, IWbemLocator, IWbemServices, WBEM_FLAG_CONNECT_USE_MAX_WAIT,
            WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY, WbemLocator,
        },
    },
    core::{BSTR, PCWSTR, w},
};

const MAX_ROWS: usize = 1024;
const BATCH: usize = 16;
const QUERY_BUDGET: Duration = Duration::from_secs(2);
const RETRY: Duration = Duration::from_secs(10);

pub fn valid_sensor_id(id: &str) -> bool {
    id.is_empty()
        || (id.starts_with('/')
            && id.encode_utf16().count() <= 256
            && id.trim() == id
            && !id.chars().any(char::is_control))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SensorKind {
    Temperature,
    Clock,
    Power,
    Fan,
    Voltage,
    Load,
}

impl SensorKind {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "Temperature" => Some(Self::Temperature),
            "Clock" => Some(Self::Clock),
            "Power" => Some(Self::Power),
            "Fan" => Some(Self::Fan),
            "Voltage" => Some(Self::Voltage),
            "Load" => Some(Self::Load),
            _ => None,
        }
    }

    fn accepts(self, value: f64) -> bool {
        value.is_finite()
            && match self {
                Self::Temperature => (-100.0..=250.0).contains(&value),
                Self::Clock => (0.0..=100_000.0).contains(&value),
                Self::Power => (0.0..=100_000.0).contains(&value),
                Self::Fan => (0.0..=100_000.0).contains(&value),
                Self::Voltage => (-1000.0..=1000.0).contains(&value),
                Self::Load => (0.0..=100.0).contains(&value),
            }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SensorReading {
    pub name: String,
    pub kind: SensorKind,
    pub value: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SensorChoice {
    pub id: String,
    #[serde(flatten)]
    pub reading: SensorReading,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SensorSources {
    pub available: bool,
    pub sensors: Vec<SensorChoice>,
}

impl SensorSources {
    pub fn reading(&self, id: &str) -> Option<&SensorReading> {
        if id.is_empty() || !self.available {
            return None;
        }
        self.sensors
            .iter()
            .find(|sensor| sensor.id == id)
            .map(|sensor| &sensor.reading)
    }
}

struct Apartment;
impl Apartment {
    fn new() -> Option<Self> {
        // SAFETY: fresh dedicated worker, balanced initialization on this thread.
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok().ok()? };
        Some(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: matching successful CoInitializeEx on the same thread.
        unsafe { CoUninitialize() };
    }
}

struct Property(VARIANT);
impl Property {
    fn read(object: &IWbemClassObject, name: PCWSTR) -> Option<Self> {
        let mut property = Self(VARIANT::default());
        // SAFETY: valid COM object, fixed property name, initialized output;
        // the guard clears any returned VARIANT on every exit path.
        unsafe { object.Get(name, 0, &mut property.0, None, None).ok()? };
        Some(property)
    }

    fn string(&self) -> Option<String> {
        // SAFETY: access only the union arm matching the provider's VARTYPE.
        // Borrow the BSTR; ownership remains with VariantClear.
        unsafe {
            let value = &self.0.Anonymous.Anonymous;
            if value.vt != VT_BSTR {
                return None;
            }
            let text = &value.Anonymous.bstrVal;
            if text.len() > 1024 {
                return None;
            }
            Some(text.to_string())
        }
    }

    fn number(&self) -> Option<f64> {
        // SAFETY: only exact, non-byref floating-point VARTYPEs accepted.
        // VT_NULL/EMPTY and unsupported types are not coerced into zero.
        unsafe {
            let value = &self.0.Anonymous.Anonymous;
            match value.vt {
                VT_R4 => Some(f64::from(value.Anonymous.fltVal)),
                VT_R8 => Some(value.Anonymous.dblVal),
                _ => None,
            }
        }
    }
}
impl Drop for Property {
    fn drop(&mut self) {
        // SAFETY: owns an initialized VARIANT; clear once.
        let _ = unsafe { VariantClear(&mut self.0) };
    }
}

fn connect() -> Option<IWbemServices> {
    // SAFETY: COM initialized on the owning worker. Fixed local namespace,
    // default credentials, no remote server or process-wide security changes.
    unsafe {
        let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER).ok()?;
        let empty = BSTR::new();
        let service = locator
            .ConnectServer(
                &BSTR::from("root\\LibreHardwareMonitor"),
                &empty,
                &empty,
                &empty,
                WBEM_FLAG_CONNECT_USE_MAX_WAIT.0,
                &empty,
                None,
            )
            .ok()?;
        CoSetProxyBlanket(
            &service,
            RPC_C_AUTHN_WINNT,
            RPC_C_AUTHZ_NONE,
            None,
            RPC_C_AUTHN_LEVEL_CALL,
            RPC_C_IMP_LEVEL_IMPERSONATE,
            None,
            EOAC_NONE,
        )
        .ok()?;
        Some(service)
    }
}

fn parse_row(object: &IWbemClassObject) -> Option<SensorChoice> {
    let id = Property::read(object, w!("Identifier"))?.string()?;
    if id.is_empty() || !valid_sensor_id(&id) {
        return None;
    }
    let kind = SensorKind::parse(&Property::read(object, w!("SensorType"))?.string()?)?;
    let raw = Property::read(object, w!("Name"))?.string()?;
    let name: String = raw.chars().filter(|ch| !ch.is_control()).take(128).collect();
    let value = Property::read(object, w!("Value"))
        .and_then(|property| property.number())
        .filter(|value| kind.accepts(*value));
    Some(SensorChoice {
        id,
        reading: SensorReading { name, kind, value },
    })
}

fn query(service: &IWbemServices, stop: &AtomicBool) -> Option<SensorSources> {
    // SAFETY: constant read-only query on the local namespace; no interpolation
    // of persisted IDs and no method execution or object mutation.
    let enumerator = unsafe {
        service.ExecQuery(
            &BSTR::from("WQL"),
            &BSTR::from("SELECT Identifier, Name, SensorType, Value FROM Sensor"),
            WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
            None,
        )
    }
    .ok()?;
    let started = Instant::now();
    let mut count = 0;
    let mut rows = BTreeMap::new();
    let mut duplicates = BTreeSet::new();
    loop {
        if stop.load(Ordering::Acquire) || started.elapsed() >= QUERY_BUDGET {
            return None;
        }
        let mut objects: [Option<IWbemClassObject>; BATCH] = std::array::from_fn(|_| None);
        let mut returned = 0;
        // SAFETY: initialized output array and count. Wait in bounded batches.
        let status = unsafe { enumerator.Next(200, &mut objects, &mut returned) };
        if status.is_err() || returned as usize > BATCH {
            return None;
        }
        count += returned as usize;
        if count > MAX_ROWS {
            return None;
        }
        for object in objects.into_iter().take(returned as usize).flatten() {
            if let Some(row) = parse_row(&object) {
                let id = row.id.clone();
                if rows.insert(id.clone(), row).is_some() {
                    duplicates.insert(id);
                }
            }
        }
        // WBEM_S_FALSE signals end-of-enumeration (possibly a final partial
        // batch); WBEM_S_TIMEDOUT is not a successful empty inventory.
        if status.0 == 1 {
            break;
        }
        if status.0 != 0 && status.0 != 0x40004 {
            return None;
        }
        if returned == 0 && status.0 == 0 {
            return None;
        }
    }
    for id in duplicates {
        rows.remove(&id);
    }
    Some(SensorSources {
        available: true,
        sensors: rows.into_values().collect(),
    })
}

static COLLECTING: AtomicBool = AtomicBool::new(false);
struct Guard;
impl Drop for Guard {
    fn drop(&mut self) {
        COLLECTING.store(false, Ordering::Release);
    }
}

type Latest = Arc<Mutex<Option<(Instant, Arc<SensorSources>)>>>;

pub struct SensorReader {
    stop: Arc<AtomicBool>,
    _wake: mpsc::Sender<()>,
    latest: Latest,
    freshness: Duration,
}

impl Drop for SensorReader {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

impl SensorReader {
    pub fn start(interval: Duration) -> Option<Self> {
        if COLLECTING.swap(true, Ordering::AcqRel) {
            return None;
        }
        let guard = Guard;
        let (wake, receiver) = mpsc::channel::<()>();
        let stop = Arc::new(AtomicBool::new(false));
        let cancelled = stop.clone();
        let latest: Latest = Arc::new(Mutex::new(None));
        let output = latest.clone();
        std::thread::Builder::new()
            .name("aether-lhm".into())
            .spawn(move || {
                let _guard = guard;
                let Some(_apartment) = Apartment::new() else {
                    return;
                };
                let mut service = None;
                while !cancelled.load(Ordering::Acquire) {
                    let started = Instant::now();
                    if service.is_none() {
                        service = connect();
                    }
                    let sample = service.as_ref().and_then(|svc| query(svc, &cancelled));
                    let wait = if sample.is_some() {
                        interval
                    } else {
                        service = None;
                        RETRY
                    };
                    if let Ok(mut output) = output.lock() {
                        *output = Some((started, Arc::new(sample.unwrap_or_default())));
                    }
                    if !matches!(
                        receiver.recv_timeout(wait),
                        Err(mpsc::RecvTimeoutError::Timeout)
                    ) {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Self {
            stop,
            _wake: wake,
            latest,
            freshness: interval * 2 + QUERY_BUDGET,
        })
    }

    pub fn latest(&self) -> Option<Arc<SensorSources>> {
        let latest = self.latest.try_lock().ok()?;
        let (at, sample) = latest.as_ref()?;
        (at.elapsed() < self.freshness).then(|| sample.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_ids_and_read_only_sensor_types() {
        assert!(valid_sensor_id(""));
        assert!(valid_sensor_id("/amdcpu/0/temperature/2"));
        assert!(!valid_sensor_id("remote"));
        assert!(!valid_sensor_id("/a\nb"));
        assert!(!valid_sensor_id(&format!("/{}", "x".repeat(256))));
        assert_eq!(
            SensorKind::parse("Temperature"),
            Some(SensorKind::Temperature)
        );
        assert_eq!(SensorKind::parse("Control"), None);
    }

    #[test]
    fn preserves_zero_and_negative_temperature_but_rejects_bad_values() {
        assert!(SensorKind::Temperature.accepts(-5.0));
        assert!(SensorKind::Fan.accepts(0.0));
        assert!(!SensorKind::Fan.accepts(-1.0));
        assert!(!SensorKind::Load.accepts(101.0));
        assert!(!SensorKind::Power.accepts(f64::NAN));
    }
}
