//! Demand-driven GSMTC worker. WinRT handles never leave this MTA thread.
//! No playback history, network access, file paths or global media key injection.

use std::{
    collections::BTreeMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering},
        mpsc,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::Serialize;
use windows::{
    Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session,
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionMediaProperties as Properties,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    },
    Storage::Streams::DataReader,
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
};

const MAX_SESSIONS: u32 = 32;
const MAX_ART: u64 = 256 * 1024;
const MAX_ART_EDGE: u32 = 2048;
const CADENCE: Duration = Duration::from_secs(2);
const COMMAND_REFRESH: Duration = Duration::from_millis(250);
const COMMAND_REFRESH_WINDOW: Duration = Duration::from_millis(1500);
const MAX_AGE: Duration = Duration::from_secs(8);
const REQUEST_AGE: Duration = Duration::from_secs(3);
static COLLECTING: AtomicBool = AtomicBool::new(false);
static NEXT_REVISION: AtomicU32 = AtomicU32::new(1);

pub fn valid_source(value: &str) -> bool {
    value.encode_utf16().count() <= 256
        && value.trim() == value
        && !value.chars().any(char::is_control)
}

fn clean(value: String) -> String {
    value
        .chars()
        .filter(|ch| !ch.is_control())
        .take(256)
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaTarget {
    pub id: u32,
    pub source: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaSample {
    pub revision: u32,
    pub source: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub playing: bool,
    pub playback_rate: f64,
    #[serde(skip)]
    pub measured_at: Instant,
    pub can_play: bool,
    pub can_pause: bool,
    pub can_previous: bool,
    pub can_next: bool,
    pub can_seek: bool,
    pub position_ms: Option<u64>,
    pub duration_ms: Option<u64>,
    pub min_seek_ms: Option<u64>,
    pub max_seek_ms: Option<u64>,
    #[serde(serialize_with = "serialize_artwork")]
    pub artwork: Option<Arc<str>>,
}

fn serialize_artwork<S: serde::Serializer>(
    value: &Option<Arc<str>>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    value.as_deref().serialize(serializer)
}

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaSources {
    pub available: bool,
    pub current: Option<String>,
    pub sources: Vec<String>,
}

#[derive(Default)]
pub struct MediaSnapshot {
    pub sources: MediaSources,
    pub samples: BTreeMap<u32, Arc<MediaSample>>,
}

#[derive(Debug, Clone, Copy)]
pub enum MediaAction {
    Play,
    Pause,
    Previous,
    Next,
    Seek(u64),
}

struct Request {
    id: u32,
    revision: u32,
    action: MediaAction,
    created: Instant,
    reply: mpsc::Sender<Result<(), &'static str>>,
}

struct Guard;
impl Drop for Guard {
    fn drop(&mut self) {
        COLLECTING.store(false, Ordering::Release);
    }
}

struct Apartment;
impl Apartment {
    fn new() -> windows::core::Result<Self> {
        // SAFETY: this fresh dedicated thread owns its balanced MTA initialization.
        unsafe { RoInitialize(RO_INIT_MULTITHREADED)? };
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: matching successful initialization on this same thread.
        unsafe { RoUninitialize() };
    }
}

fn app_id(session: &Session) -> Option<String> {
    let source = session.SourceAppUserModelId().ok()?.to_string();
    (!source.is_empty() && valid_source(&source)).then_some(source)
}

struct Sessions {
    current: Option<Session>,
    items: Vec<(String, Session)>,
    complete: bool,
}

impl Sessions {
    fn read(manager: &Manager) -> Option<Self> {
        let view = manager.GetSessions().ok()?;
        let mut items = Vec::new();
        let size = view.Size().ok()?;
        let mut complete = size <= MAX_SESSIONS;
        for index in 0..size.min(MAX_SESSIONS) {
            if let Ok(session) = view.GetAt(index)
                && let Some(source) = app_id(&session)
            {
                items.push((source, session));
            } else {
                complete = false;
            }
        }
        let current = manager
            .GetCurrentSession()
            .ok()
            .filter(|session| app_id(session).is_some());
        Some(Self {
            current,
            items,
            complete,
        })
    }

    fn select(&self, source: &str) -> Option<Session> {
        if let Some(current) = &self.current
            && (source.is_empty() || app_id(current).as_deref() == Some(source))
        {
            return Some(current.clone());
        }
        if source.is_empty() || !self.complete {
            return None;
        }
        let mut matches = self.items.iter().filter(|(id, _)| id == source);
        let first = matches.next()?;
        // Never choose an arbitrary session when an app exposes several.
        matches.next().is_none().then(|| first.1.clone())
    }

    fn choices(&self) -> MediaSources {
        let current = self.current.as_ref().and_then(app_id);
        let mut sources: Vec<_> = self.items.iter().map(|(id, _)| id.clone()).collect();
        if let Some(id) = &current {
            sources.push(id.clone());
        }
        sources.sort();
        sources.dedup();
        MediaSources {
            available: true,
            current,
            sources,
        }
    }
}

fn image_type(bytes: &[u8]) -> Option<&'static str> {
    // Limit dimensions before the WebView decoder sees the bytes. Accept
    // only PNG and ordinary JPEG with an explicit bounded frame size.
    let bounded = |width: u32, height: u32| {
        width > 0 && height > 0 && width <= MAX_ART_EDGE && height <= MAX_ART_EDGE
    };
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") && bytes.get(12..16)? == b"IHDR" {
        let w = u32::from_be_bytes(bytes.get(16..20)?.try_into().ok()?);
        let h = u32::from_be_bytes(bytes.get(20..24)?.try_into().ok()?);
        return bounded(w, h).then_some("image/png");
    }
    if !bytes.starts_with(&[0xff, 0xd8]) {
        return None;
    }
    let mut at = 2;
    while at < bytes.len() {
        if *bytes.get(at)? != 0xff {
            return None;
        }
        while bytes.get(at) == Some(&0xff) {
            at += 1;
        }
        let marker = *bytes.get(at)?;
        at += 1;
        if matches!(marker, 0xda | 0xd9 | 0x00) {
            return None;
        }
        let length = usize::from(u16::from_be_bytes(bytes.get(at..at + 2)?.try_into().ok()?));
        if length < 2 || at.checked_add(length)? > bytes.len() {
            return None;
        }
        if matches!(marker, 0xc0 | 0xc1 | 0xc2) && length >= 8 {
            let h = u32::from(u16::from_be_bytes(
                bytes.get(at + 3..at + 5)?.try_into().ok()?,
            ));
            let w = u32::from(u16::from_be_bytes(
                bytes.get(at + 5..at + 7)?.try_into().ok()?,
            ));
            return bounded(w, h).then_some("image/jpeg");
        }
        at += length;
    }
    None
}

fn artwork(properties: &Properties) -> Option<Arc<str>> {
    let stream = properties
        .Thumbnail()
        .ok()?
        .OpenReadAsync()
        .ok()?
        .join()
        .ok()?;
    let size = stream.Size().ok()?;
    if size == 0 || size > MAX_ART {
        return None;
    }
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0).ok()?).ok()?;
    if reader.LoadAsync(size as u32).ok()?.join().ok()? != size as u32 {
        return None;
    }
    let mut bytes = vec![0; size as usize];
    reader.ReadBytes(&mut bytes).ok()?;
    let kind = image_type(&bytes)?;
    Some(format!("data:{kind};base64,{}", STANDARD.encode(bytes)).into())
}

fn relative_ms(ticks: i64, start: i64) -> Option<u64> {
    let delta = ticks.checked_sub(start)?;
    u64::try_from(delta).ok().map(|value| value / 10_000)
}

fn timeline(
    session: &Session,
    playing: bool,
    rate: f64,
) -> (Option<u64>, Option<u64>, Option<u64>, Option<u64>) {
    let Ok(timeline) = session.GetTimelineProperties() else {
        return (None, None, None, None);
    };
    let (Ok(start), Ok(end), Ok(position)) = (
        timeline.StartTime(),
        timeline.EndTime(),
        timeline.Position(),
    ) else {
        return (None, None, None, None);
    };
    let start = start.Duration;
    let Some(duration) = relative_ms(end.Duration, start).filter(|value| *value > 0) else {
        return (None, None, None, None);
    };
    let mut position = relative_ms(position.Duration.max(start), start)
        .unwrap_or(0)
        .min(duration);
    // WinRT DateTime is 100ns since 1601. Estimate only from a sane,
    // timestamp with a bounded age and a valid playback rate.
    if playing
        && let Ok(updated) = timeline.LastUpdatedTime()
        && let Ok(now) = SystemTime::now().duration_since(UNIX_EPOCH)
    {
        let now_ticks = i64::try_from(now.as_nanos() / 100)
            .ok()
            .and_then(|ticks| ticks.checked_add(116_444_736_000_000_000));
        if let Some(elapsed) = now_ticks.and_then(|ticks| relative_ms(ticks, updated.UniversalTime))
            && elapsed <= duration.min(86_400_000)
            && rate.is_finite()
            && (0.0..=16.0).contains(&rate)
        {
            position = position
                .saturating_add((elapsed as f64 * rate) as u64)
                .min(duration);
        }
    }
    let min = timeline
        .MinSeekTime()
        .ok()
        .and_then(|value| relative_ms(value.Duration, start));
    let max = timeline
        .MaxSeekTime()
        .ok()
        .and_then(|value| relative_ms(value.Duration, start));
    (Some(position), Some(duration), min, max)
}

struct Entry {
    session: Session,
    sample: Arc<MediaSample>,
    art_at: Instant,
}

fn sample(session: Session, old: Option<&Entry>, stop: &AtomicBool) -> Option<Entry> {
    let source = app_id(&session)?;
    let playback = session.GetPlaybackInfo().ok()?;
    let controls = playback.Controls().ok()?;
    let playing = playback.PlaybackStatus().ok()? == Status::Playing;
    let properties = session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
    if stop.load(Ordering::Acquire) {
        return None;
    }
    let title = clean(properties.Title().ok()?.to_string());
    let artist = clean(properties.Artist().unwrap_or_default().to_string());
    let album = clean(properties.AlbumTitle().unwrap_or_default().to_string());
    let same_track = old.filter(|old| {
        old.session == session
            && old.sample.title == title
            && old.sample.artist == artist
            && old.sample.album == album
    });
    let (artwork, art_at) = if let Some(old) =
        same_track.filter(|old| old.art_at.elapsed() < Duration::from_secs(30))
    {
        (old.sample.artwork.clone(), old.art_at)
    } else {
        (artwork(&properties), Instant::now())
    };
    let revision = same_track.map_or_else(
        || NEXT_REVISION.fetch_add(1, Ordering::Relaxed),
        |old| old.sample.revision,
    );
    let rate = playback
        .PlaybackRate()
        .and_then(|value| value.Value())
        .ok()
        .filter(|rate| rate.is_finite() && (0.0..=16.0).contains(rate))
        .unwrap_or(1.0);
    let measured_at = Instant::now();
    let (position_ms, duration_ms, min_seek_ms, max_seek_ms) = timeline(&session, playing, rate);
    let can_seek = controls.IsPlaybackPositionEnabled().unwrap_or(false)
        && min_seek_ms
            .zip(max_seek_ms)
            .zip(duration_ms)
            .is_some_and(|((min, max), duration)| min < max && max <= duration);
    Some(Entry {
        session,
        art_at,
        sample: Arc::new(MediaSample {
            revision,
            source,
            title,
            artist,
            album,
            playing,
            playback_rate: rate,
            measured_at,
            can_play: controls.IsPlayEnabled().unwrap_or(false),
            can_pause: controls.IsPauseEnabled().unwrap_or(false),
            can_previous: controls.IsPreviousEnabled().unwrap_or(false),
            can_next: controls.IsNextEnabled().unwrap_or(false),
            can_seek,
            position_ms,
            duration_ms,
            min_seek_ms,
            max_seek_ms,
            artwork,
        }),
    })
}

fn execute(
    manager: &Manager,
    targets: &[MediaTarget],
    entries: &BTreeMap<u32, Entry>,
    request: &Request,
    stop: &AtomicBool,
) -> Result<(), &'static str> {
    if stop.load(Ordering::Acquire) || request.created.elapsed() > REQUEST_AGE {
        return Err("expired");
    }
    let target = targets
        .iter()
        .find(|target| target.id == request.id)
        .ok_or("unavailable")?;
    let entry = entries
        .get(&request.id)
        .filter(|entry| entry.sample.revision == request.revision)
        .ok_or("changed")?;
    let session = Sessions::read(manager)
        .and_then(|sessions| sessions.select(&target.source))
        .filter(|session| session == &entry.session)
        .ok_or("changed")?;
    let controls = session
        .GetPlaybackInfo()
        .and_then(|info| info.Controls())
        .map_err(|_| "unavailable")?;
    if stop.load(Ordering::Acquire) || request.created.elapsed() > REQUEST_AGE {
        return Err("expired");
    }
    let result = match request.action {
        MediaAction::Play if controls.IsPlayEnabled().unwrap_or(false) => session.TryPlayAsync(),
        MediaAction::Pause if controls.IsPauseEnabled().unwrap_or(false) => session.TryPauseAsync(),
        MediaAction::Previous if controls.IsPreviousEnabled().unwrap_or(false) => {
            session.TrySkipPreviousAsync()
        }
        MediaAction::Next if controls.IsNextEnabled().unwrap_or(false) => {
            session.TrySkipNextAsync()
        }
        MediaAction::Seek(ms) if controls.IsPlaybackPositionEnabled().unwrap_or(false) => {
            // A seek is track-relative, so recheck current metadata before
            // interpreting the position. Never silently seek a changed track.
            let props = session
                .TryGetMediaPropertiesAsync()
                .and_then(|operation| operation.join())
                .map_err(|_| "unavailable")?;
            if clean(props.Title().unwrap_or_default().to_string()) != entry.sample.title
                || clean(props.Artist().unwrap_or_default().to_string()) != entry.sample.artist
                || clean(props.AlbumTitle().unwrap_or_default().to_string()) != entry.sample.album
                || stop.load(Ordering::Acquire)
                || request.created.elapsed() > REQUEST_AGE
            {
                return Err("changed");
            }
            let timeline = session.GetTimelineProperties().map_err(|_| "unavailable")?;
            let start = timeline.StartTime().map_err(|_| "unavailable")?.Duration;
            let position = i64::try_from(ms)
                .ok()
                .and_then(|ms| ms.checked_mul(10_000))
                .and_then(|ticks| start.checked_add(ticks))
                .ok_or("invalidPosition")?;
            let min = timeline.MinSeekTime().map_err(|_| "unavailable")?.Duration;
            let max = timeline.MaxSeekTime().map_err(|_| "unavailable")?.Duration;
            let end = timeline.EndTime().map_err(|_| "unavailable")?.Duration;
            if position < min.max(start) || position > max.min(end) || min >= max {
                return Err("invalidPosition");
            }
            session.TryChangePlaybackPositionAsync(position)
        }
        _ => return Err("unsupported"),
    };
    if result
        .and_then(|operation| operation.join())
        .unwrap_or(false)
    {
        Ok(())
    } else {
        Err("rejected")
    }
}

fn refresh_delay(fast_until: Option<Instant>, now: Instant) -> Duration {
    if fast_until.is_some_and(|until| now < until) {
        COMMAND_REFRESH
    } else {
        CADENCE
    }
}

type Latest = Arc<Mutex<Option<(Instant, Arc<MediaSnapshot>)>>>;

pub struct MediaReader {
    requests: mpsc::SyncSender<Request>,
    stop: Arc<AtomicBool>,
    latest: Latest,
}

impl Drop for MediaReader {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

impl MediaReader {
    pub fn start(
        targets: Vec<MediaTarget>,
        on_publish: impl Fn(Arc<MediaSnapshot>) + Send + 'static,
    ) -> Option<Self> {
        if targets.is_empty() || COLLECTING.swap(true, Ordering::AcqRel) {
            return None;
        }
        let guard = Guard;
        let (requests, receiver) = mpsc::sync_channel::<Request>(4);
        let stop = Arc::new(AtomicBool::new(false));
        let cancelled = stop.clone();
        let latest: Latest = Arc::new(Mutex::new(None));
        let output = latest.clone();
        std::thread::Builder::new()
            .name("aether-media".into())
            .spawn(move || {
                let _guard = guard;
                let Ok(_apartment) = Apartment::new() else {
                    return;
                };
                let mut manager = None;
                let mut retry_at = Instant::now();
                let mut entries = BTreeMap::<u32, Entry>::new();
                let mut fast_until: Option<Instant> = None;
                while !cancelled.load(Ordering::Acquire) {
                    let started = Instant::now();
                    if manager.is_none() && started >= retry_at {
                        manager = Manager::RequestAsync()
                            .and_then(|operation| operation.join())
                            .ok();
                        retry_at = started + Duration::from_secs(15);
                    }
                    let mut snapshot = MediaSnapshot::default();
                    let mut next = BTreeMap::<u32, Entry>::new();
                    if let Some(active) = &manager {
                        if let Some(sessions) = Sessions::read(active) {
                            snapshot.sources = sessions.choices();
                            for target in &targets {
                                if cancelled.load(Ordering::Acquire) {
                                    break;
                                }
                                let Some(session) = sessions.select(&target.source) else {
                                    continue;
                                };
                                // Multiple widgets following the same exact session share
                                // the same metadata and bounded artwork allocation.
                                let shared = next
                                    .values()
                                    .find(|entry: &&Entry| entry.session == session);
                                let entry = if let Some(shared) = shared {
                                    Some(Entry {
                                        session,
                                        sample: shared.sample.clone(),
                                        art_at: shared.art_at,
                                    })
                                } else {
                                    let previous = entries.get(&target.id).or_else(|| {
                                        entries.values().find(|entry| entry.session == session)
                                    });
                                    sample(session, previous, &cancelled)
                                };
                                if let Some(entry) = entry {
                                    snapshot.samples.insert(target.id, entry.sample.clone());
                                    next.insert(target.id, entry);
                                }
                            }
                        } else {
                            manager = None;
                            retry_at = Instant::now() + Duration::from_secs(15);
                        }
                    }
                    entries = next;
                    let snapshot = Arc::new(snapshot);
                    if let Ok(mut output) = output.lock() {
                        *output = Some((started, snapshot.clone()));
                    }
                    // The callback only schedules local presentation; no WinRT
                    // handles or provider calls cross the platform boundary.
                    if !cancelled.load(Ordering::Acquire) && started.elapsed() < MAX_AGE {
                        on_publish(snapshot);
                    }
                    // At most one command before refreshing the snapshot, no
                    // unbounded queue or repeated key injection.
                    let wait = refresh_delay(fast_until, Instant::now());
                    match receiver.recv_timeout(wait) {
                        Ok(request) => {
                            let result =
                                manager.as_ref().ok_or("unavailable").and_then(|manager| {
                                    execute(manager, &targets, &entries, &request, &cancelled)
                                });
                            if result.is_ok() {
                                fast_until = Some(Instant::now() + COMMAND_REFRESH_WINDOW);
                            }
                            let _ = request.reply.send(result);
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                }
            })
            .ok()?;
        Some(Self {
            requests,
            stop,
            latest,
        })
    }

    pub fn latest(&self) -> Option<Arc<MediaSnapshot>> {
        let latest = self.latest.try_lock().ok()?;
        let (at, snapshot) = latest.as_ref()?;
        (at.elapsed() < MAX_AGE).then(|| snapshot.clone())
    }

    pub fn request(
        &self,
        id: u32,
        revision: u32,
        action: MediaAction,
    ) -> Result<mpsc::Receiver<Result<(), &'static str>>, &'static str> {
        let current = self.latest().ok_or("unavailable")?;
        if !current
            .samples
            .get(&id)
            .is_some_and(|sample| sample.revision == revision)
        {
            return Err("changed");
        }
        let (reply, response) = mpsc::channel();
        self.requests
            .try_send(Request {
                id,
                revision,
                action,
                created: Instant::now(),
                reply,
            })
            .map_err(|_| "busy")?;
        Ok(response)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_refresh_is_bounded_and_returns_to_idle_cadence() {
        let now = Instant::now();
        assert_eq!(refresh_delay(None, now), CADENCE);
        let until = now + COMMAND_REFRESH_WINDOW;
        assert_eq!(refresh_delay(Some(until), now), COMMAND_REFRESH);
        assert_eq!(refresh_delay(Some(until), until), CADENCE);
    }

    #[test]
    fn source_and_timeline_bounds() {
        assert!(valid_source(""));
        assert!(valid_source("Spotify.exe"));
        assert!(!valid_source("a\nb"));
        assert!(!valid_source(&"x".repeat(257)));
        assert_eq!(relative_ms(30_000, 10_000), Some(2));
        assert_eq!(relative_ms(0, 10_000), None);
    }

    #[test]
    fn artwork_rejects_unknown_and_excessive_dimensions() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend_from_slice(&256u32.to_be_bytes());
        png.extend_from_slice(&256u32.to_be_bytes());
        assert_eq!(image_type(&png), Some("image/png"));
        png[16..20].copy_from_slice(&4096u32.to_be_bytes());
        assert_eq!(image_type(&png), None);
        assert_eq!(image_type(b"<svg/>"), None);
    }
}
