//! Optional read-only client of an independently running LibreHardwareMonitor.
//! Fixed loopback HTTP GET only; no drivers, elevation or process launch.

use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpStream},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

use serde::Serialize;
use serde_json::Value;

const MAX_NODES: usize = 4096;
const MAX_DEPTH: usize = 24;
const MAX_ROWS: usize = 1024;
const MAX_HEADER: usize = 16 * 1024;
const MAX_BODY: usize = 2 * 1024 * 1024;
const PORT: u16 = 8085;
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

    fn unit(self) -> &'static str {
        match self {
            Self::Temperature => "°C",
            Self::Clock => "MHz",
            Self::Power => "W",
            Self::Fan => "RPM",
            Self::Voltage => "V",
            Self::Load => "%",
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

// Newer providers use numbers. The 0.9.6 tag emits RawValue as a
// fixed-decimal, culture-dependent string with a native-unit suffix.
// Accept exactly that representation, not the separately formatted Value
// field (which may be Fahrenheit or otherwise converted).
fn raw_value(kind: SensorKind, value: &Value) -> Option<f64> {
    let value = if let Some(number) = value.as_f64() {
        number
    } else {
        let raw = value.as_str()?;
        if raw.len() > 64 {
            return None;
        }
        let number = raw.trim().strip_suffix(kind.unit())?.trim();
        if number.is_empty()
            || !number
                .bytes()
                .all(|byte| byte.is_ascii_digit() || matches!(byte, b'-' | b'.' | b','))
            || number.bytes().filter(|byte| matches!(byte, b'.' | b',')).count() > 1
        {
            return None;
        }
        number.replace(',', ".").parse::<f64>().ok()?
    };
    kind.accepts(value).then_some(value)
}

// The upstream endpoint returns a nested JSON tree. Ignore ImageURL,
// host name, formatted values, and all unsupported fields.
fn parse_inventory(body: &[u8]) -> Option<SensorSources> {
    if body.len() > MAX_BODY {
        return None;
    }
    let root: Value = serde_json::from_slice(body).ok()?;
    if root.get("Text")?.as_str()? != "Sensor" {
        return None;
    }
    let children = root.get("Children")?.as_array()?;
    let mut stack: Vec<_> = children.iter().map(|node| (node, 1usize)).collect();
    if stack.len() > MAX_NODES {
        return None;
    }
    let mut visited = 0;
    let mut rows = BTreeMap::new();
    let mut duplicates = BTreeSet::new();
    while let Some((node, depth)) = stack.pop() {
        visited += 1;
        if visited > MAX_NODES || depth > MAX_DEPTH {
            return None;
        }
        let node = node.as_object()?;
        if let Some(id) = node.get("SensorId").and_then(Value::as_str)
            && !id.is_empty()
            && valid_sensor_id(id)
            && let Some(kind) = node
                .get("Type")
                .and_then(Value::as_str)
                .and_then(SensorKind::parse)
        {
            let name = node
                .get("Text")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .chars()
                .filter(|ch| !ch.is_control())
                .take(128)
                .collect();
            let value = node.get("RawValue").and_then(|value| raw_value(kind, value));
            let row = SensorChoice {
                id: id.to_owned(),
                reading: SensorReading { name, kind, value },
            };
            if rows.insert(id.to_owned(), row).is_some() {
                duplicates.insert(id.to_owned());
            }
            if rows.len() > MAX_ROWS {
                return None;
            }
        }
        if let Some(children) = node.get("Children") {
            let children = children.as_array()?;
            if stack.len() + visited + children.len() > MAX_NODES {
                return None;
            }
            stack.extend(children.iter().map(|child| (child, depth + 1)));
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

fn response_length(header: &[u8]) -> Option<usize> {
    let header = std::str::from_utf8(header).ok()?;
    let mut lines = header.split("\r\n");
    let status = lines.next()?;
    let mut parts = status.split_whitespace();
    if !matches!(parts.next()?, "HTTP/1.0" | "HTTP/1.1") || parts.next()? != "200" {
        return None;
    }
    let mut length = None;
    let mut json = false;
    for line in lines.filter(|line| !line.is_empty()) {
        let (key, value) = line.split_once(':')?;
        let value = value.trim();
        if key.eq_ignore_ascii_case("Content-Length") {
            if length.is_some() {
                return None;
            }
            length = Some(value.parse::<usize>().ok()?);
        } else if key.eq_ignore_ascii_case("Content-Type") {
            json = value
                .split(';')
                .next()?
                .trim()
                .eq_ignore_ascii_case("application/json");
        } else if key.eq_ignore_ascii_case("Transfer-Encoding")
            || (key.eq_ignore_ascii_case("Content-Encoding")
                && !value.eq_ignore_ascii_case("identity"))
        {
            return None;
        }
    }
    length.filter(|length| json && *length > 0 && *length <= MAX_BODY)
}

fn read_chunk(
    stream: &mut TcpStream,
    buffer: &mut [u8],
    deadline: Instant,
    stop: &AtomicBool,
) -> Option<usize> {
    if stop.load(Ordering::Acquire) {
        return None;
    }
    let remaining = deadline.checked_duration_since(Instant::now())?;
    if remaining.is_zero() {
        return None;
    }
    stream.set_read_timeout(Some(remaining)).ok()?;
    stream.read(buffer).ok()
}

// Use a fixed IPv4 loopback address, no DNS, proxies, redirects, credentials,
// cookies, arbitrary paths or POST methods. The upstream implementation
// writes an explicit Content-Length and supports identity encoding.
fn query(stop: &AtomicBool) -> Option<SensorSources> {
    let deadline = Instant::now() + QUERY_BUDGET;
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, PORT));
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_millis(500)).ok()?;
    if stop.load(Ordering::Acquire) {
        return None;
    }
    stream.set_write_timeout(Some(Duration::from_millis(500))).ok()?;
    stream
        .write_all(b"GET /data.json HTTP/1.0\r\nHost: 127.0.0.1:8085\r\nAccept: application/json\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n")
        .ok()?;
    let mut buffer = [0u8; 8192];
    let mut data = Vec::new();
    let header_end = loop {
        let count = read_chunk(&mut stream, &mut buffer, deadline, stop)?;
        if count == 0 {
            return None;
        }
        data.extend_from_slice(&buffer[..count]);
        if let Some(index) = data.windows(4).position(|bytes| bytes == b"\r\n\r\n") {
            if index > MAX_HEADER {
                return None;
            }
            break index + 4;
        }
        if data.len() > MAX_HEADER {
            return None;
        }
    };
    let length = response_length(&data[..header_end])?;
    let mut body = data.split_off(header_end);
    if body.len() > length {
        return None;
    }
    while body.len() < length {
        let wanted = (length - body.len()).min(buffer.len());
        let count = read_chunk(&mut stream, &mut buffer[..wanted], deadline, stop)?;
        if count == 0 {
            return None;
        }
        body.extend_from_slice(&buffer[..count]);
    }
    parse_inventory(&body)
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
                while !cancelled.load(Ordering::Acquire) {
                    let started = Instant::now();
                    let sample = query(&cancelled);
                    let wait = if sample.is_some() { interval } else { RETRY };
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
    fn reads_nested_raw_values_without_interpreting_formatted_text() {
        let body = br#"{"Text":"Sensor","Children":[{"Text":"PC","Children":[
            {"SensorId":"/amdcpu/0/temperature/0","Type":"Temperature","Text":"CPU Package","RawValue":55.5,"Value":"130 F","Children":[]},
            {"SensorId":"/gpu/0/fan/0","Type":"Fan","Text":"Fan","RawValue":0,"Children":[]},
            {"SensorId":"/gpu/0/power/0","Type":"Power","Text":"Power","RawValue":"NaN","Children":[]},
            {"SensorId":"/gpu/0/control/0","Type":"Control","Text":"Control","RawValue":50,"Children":[]}
        ]}]}"#;
        let inventory = parse_inventory(body).unwrap();
        assert_eq!(inventory.sensors.len(), 3);
        assert_eq!(
            inventory.reading("/amdcpu/0/temperature/0").unwrap().value,
            Some(55.5)
        );
        assert_eq!(inventory.reading("/gpu/0/fan/0").unwrap().value, Some(0.0));
        assert_eq!(inventory.reading("/gpu/0/power/0").unwrap().value, None);
        assert!(parse_inventory(b"{}").is_none());
    }

    #[test]
    fn accepts_stable_provider_native_units_and_decimal_separators() {
        assert_eq!(
            raw_value(SensorKind::Temperature, &serde_json::json!("55,5 °C")),
            Some(55.5)
        );
        assert_eq!(
            raw_value(SensorKind::Voltage, &serde_json::json!("1.125 V")),
            Some(1.125)
        );
        assert_eq!(
            raw_value(SensorKind::Fan, &serde_json::json!("0 RPM")),
            Some(0.0)
        );
        assert_eq!(raw_value(SensorKind::Temperature, &serde_json::json!("132 °F")), None);
        assert_eq!(raw_value(SensorKind::Temperature, &serde_json::json!(" °C")), None);
        assert_eq!(raw_value(SensorKind::Power, &serde_json::json!("1,234.5 W")), None);
        assert_eq!(raw_value(SensorKind::Power, &serde_json::json!("NaN W")), None);
    }

    #[test]
    fn duplicate_ids_are_not_selectable() {
        let body = br#"{"Text":"Sensor","Children":[
            {"SensorId":"/cpu/0/temperature/0","Type":"Temperature","RawValue":50},
            {"SensorId":"/cpu/0/temperature/0","Type":"Temperature","RawValue":60}
        ]}"#;
        let inventory = parse_inventory(body).unwrap();
        assert!(inventory.sensors.is_empty());
    }

    #[test]
    fn rejects_redirects_unbounded_or_ambiguous_http_responses() {
        assert_eq!(
            response_length(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 42\r\n\r\n"),
            Some(42)
        );
        assert!(response_length(b"HTTP/1.1 302 Found\r\nLocation: http://example.com/\r\n\r\n").is_none());
        assert!(response_length(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 99999999\r\n\r\n").is_none());
        assert!(response_length(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 42\r\nContent-Length: 5\r\n\r\n").is_none());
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
