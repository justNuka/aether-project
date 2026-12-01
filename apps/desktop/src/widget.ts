import { invoke } from "@tauri-apps/api/core";
import type { SensorReading, WidgetConfig } from "./lib/native";
import { sensorDisplay } from "./lib/sensor-display";
import { mediaMaxAgeMs, mediaProgressPercent, projectMediaPosition, validMediaTime } from "./lib/media-timeline";
import "./widget.css";

type RenderMember = Pick<WidgetConfig, "id" | "kind" | "locale" | "opacity" | "color" | "hour24" | "seconds" | "date" | "metricStyle" | "temperatureSource" | "storageView" | "storageDensity" | "storageVolume" | "mediaDensity" | "mediaControls" | "sensorMax" | "x" | "y" | "width" | "height">;

interface Surface {
  width: number;
  height: number;
  editing: boolean;
  members: RenderMember[];
}

interface SystemSample {
  cpu: number | null;
  memory: { total: number; available: number } | null;
  hardware: {
    gpuPercent: number | null;
    gpuDedicatedBytes: number | null;
    gpuSharedBytes: number | null;
    gpuTemperature: number | null;
    gpuMemoryMhz: number | null;
    thermalZoneTemperature: number | null;
  } | null;
}

interface NetworkSample {
  download: number | null;
  upload: number | null;
  utilization: number | null;
  connected: boolean;
  sourceRevision: number | null;
}

interface StorageSample {
  total: number | null;
  free: number | null;
  read: number | null;
  write: number | null;
  activity: number | null;
}

interface IoReading {
  network?: NetworkSample | null;
  storage?: StorageSample | null;
  sensor?: SensorReading | null;
}

interface MetricDelivery {
  ids: number[];
  sample: SystemSample;
  io?: Record<number, IoReading>;
}

interface MediaSample {
  revision: number;
  source: string;
  title: string;
  artist: string;
  album: string;
  playing: boolean;
  playbackRate: number;
  sampleAgeMs: number;
  canPlay: boolean;
  canPause: boolean;
  canPrevious: boolean;
  canNext: boolean;
  canSeek: boolean;
  positionMs: number | null;
  durationMs: number | null;
  minSeekMs: number | null;
  maxSeekMs: number | null;
  artwork?: string | null;
}

type MediaAction = "play" | "pause" | "previous" | "next" | "seek";

declare global {
  interface Window {
    __AETHER_SURFACE__?: Surface;
    __AETHER_METRICS__?: (delivery: MetricDelivery) => void;
    __AETHER_MEDIA__?: (delivery: Record<number, MediaSample | null>) => void;
  }
}

const receivers = new Map<number, (sample: SystemSample, io?: IoReading) => void>();
window.__AETHER_METRICS__ = ({ ids, sample, io }) => {
  for (const id of ids) receivers.get(id)?.(sample, io?.[id]);
};

const mediaReceivers = new Map<number, (sample: MediaSample | null) => void>();
window.__AETHER_MEDIA__ = (delivery) => {
  for (const [id, sample] of Object.entries(delivery)) mediaReceivers.get(Number(id))?.(sample);
};

// One local presentation timer per surface, only while a media timeline
// needs to advance. No extra native queries or IPC from these ticks.
const mediaTicks = new Map<number, () => void>();
let mediaTimer: number | undefined;
function setMediaTick(id: number, tick?: () => void) {
  if (tick) mediaTicks.set(id, tick);
  else mediaTicks.delete(id);
  if (mediaTicks.size && mediaTimer === undefined) {
    mediaTimer = window.setInterval(() => {
      for (const update of mediaTicks.values()) update();
    }, 250);
  } else if (!mediaTicks.size && mediaTimer !== undefined) {
    window.clearInterval(mediaTimer);
    mediaTimer = undefined;
  }
}

type ClockUpdate = (now: Date) => void;
const clocks = new Map<number, ClockUpdate[]>();
const clockTimers = new Map<number, number>();

function startClocks() {
  for (const [interval, updates] of clocks) {
    const tick = () => {
      const now = new Date();
      for (const update of updates) update(now);
      const timer = window.setTimeout(tick, interval - (Date.now() % interval) + 20);
      clockTimers.set(interval, timer);
    };
    tick();
  }
}

function setText(node: HTMLElement, text: string) {
  if (node.textContent !== text) node.textContent = text;
}

function mountCombinedStorage(panel: HTMLElement, config: RenderMember) {
  const capacityTitle = panel.querySelector<HTMLElement>(".storage-capacity-title");
  const capacityValue = panel.querySelector<HTMLElement>(".storage-capacity-value");
  const capacityFill = panel.querySelector<HTMLElement>(".storage-capacity-fill");
  const free = panel.querySelector<HTMLElement>(".storage-free");
  const total = panel.querySelector<HTMLElement>(".storage-total");
  const activityTitle = panel.querySelector<HTMLElement>(".storage-activity-title");
  const activityValue = panel.querySelector<HTMLElement>(".storage-activity-value");
  const activityTrack = panel.querySelector<HTMLElement>(".storage-activity-track");
  const activityFill = panel.querySelector<HTMLElement>(".storage-activity-fill");
  const graph = panel.querySelector<SVGSVGElement>(".storage-activity-graph");
  const line = panel.querySelector<SVGPolylineElement>(".storage-activity-line");
  const ring = panel.querySelector<HTMLElement>(".storage-activity-ring");
  const rates = panel.querySelector<HTMLElement>(".storage-rates");
  if (!capacityTitle || !capacityValue || !capacityFill || !free || !total || !activityTitle || !activityValue || !activityTrack || !activityFill || !graph || !line || !ring || !rates) return null;
  const fr = config.locale === "fr";
  const compact = config.storageDensity === "compact";
  const style = compact ? "bar" : config.metricStyle;
  panel.dataset.density = compact ? "compact" : "expanded";
  panel.hidden = false;
  setText(capacityTitle, fr ? "Espace utilisé" : "Space used");
  setText(activityTitle, fr ? "Activité" : "Activity");
  const fmt = new Intl.NumberFormat(config.locale, { maximumFractionDigits: 1 });
  const gib = (n: number) => `${fmt.format(n / 1024 ** 3)} ${fr ? "Gio" : "GiB"}`;
  const known = (n: number | null | undefined): n is number => typeof n === "number" && Number.isFinite(n) && n >= 0;
  const rate = (n: number | null | undefined) => {
    if (!known(n)) return "—";
    if (n >= 1024 ** 3) return `${fmt.format(n / 1024 ** 3)} ${fr ? "Gio" : "GiB"}/s`;
    if (n >= 1024 ** 2) return `${fmt.format(n / 1024 ** 2)} ${fr ? "Mio" : "MiB"}/s`;
    if (n >= 1024) return `${fmt.format(n / 1024)} ${fr ? "Kio" : "KiB"}/s`;
    return `${fmt.format(n)} ${fr ? "o" : "B"}/s`;
  };
  const percent = (n: number) => `${fmt.format(n)}%`;
  const setFill = (element: HTMLElement, n: number | null) => {
    element.hidden = n === null;
    if (n !== null) {
      const width = `${n}%`;
      if (element.style.width !== width) element.style.width = width;
    }
  };
  const history: number[] = [];
  return (data: StorageSample | null | undefined) => {
    const hasCapacity = !!data && known(data.total) && data.total > 0 && known(data.free);
    if (data && hasCapacity && data.total !== null && data.free !== null) {
      const available = Math.min(data.free, data.total);
      const used = data.total - available;
      const level = used * 100 / data.total;
      setText(capacityValue, percent(level));
      setText(free, `${gib(available)} ${fr ? "libres" : "free"}`);
      setText(total, `${gib(used)} / ${gib(data.total)}`);
      setFill(capacityFill, level);
    } else {
      setText(capacityValue, "—");
      setText(free, fr ? "Indisponible" : "Unavailable");
      setText(total, "—");
      setFill(capacityFill, null);
    }
    const activity = known(data?.activity) ? Math.min(100, data.activity) : null;
    setText(activityValue, activity === null ? "—" : percent(activity));
    activityTrack.hidden = style !== "bar";
    graph.toggleAttribute("hidden", style !== "graph" || activity === null);
    ring.hidden = style !== "ring" || activity === null;
    if (style === "bar") {
      setFill(activityFill, activity);
    } else if (activity === null) {
      history.length = 0;
      line.removeAttribute("points");
    } else if (style === "graph") {
      history.push(activity);
      if (history.length > 60) history.shift();
      line.setAttribute("points", history.map((p, i) => `${100 * i / Math.max(1, history.length - 1)},${29 - p * 0.28}`).join(" "));
    } else {
      const level = `${activity}%`;
      if (ring.style.getPropertyValue("--level") !== level) ring.style.setProperty("--level", level);
    }
    setText(rates, `${fr ? "L" : "R"} ${rate(data?.read)}\n${fr ? "É" : "W"} ${rate(data?.write)}`);
  };
}

function mountMedia(config: RenderMember, tile: HTMLElement, panel: HTMLElement, editing: boolean) {
  const view = panel.querySelector<HTMLElement>(".media-view");
  const cover = panel.querySelector<HTMLImageElement>(".media-art");
  const placeholder = panel.querySelector<HTMLElement>(".media-art-placeholder");
  const source = panel.querySelector<HTMLElement>(".media-source");
  const title = panel.querySelector<HTMLElement>(".media-title");
  const artist = panel.querySelector<HTMLElement>(".media-artist");
  const status = panel.querySelector<HTMLElement>(".media-status");
  const controls = panel.querySelector<HTMLElement>(".media-controls");
  const previous = panel.querySelector<HTMLButtonElement>(".media-previous");
  const play = panel.querySelector<HTMLButtonElement>(".media-play");
  const next = panel.querySelector<HTMLButtonElement>(".media-next");
  const progress = panel.querySelector<HTMLElement>(".media-progress");
  const progressFill = panel.querySelector<HTMLElement>(".media-progress-fill");
  const seek = panel.querySelector<HTMLInputElement>(".media-seek");
  const position = panel.querySelector<HTMLElement>(".media-position");
  const duration = panel.querySelector<HTMLElement>(".media-duration");
  const error = panel.querySelector<HTMLElement>(".media-error");
  if (!view || !cover || !placeholder || !source || !title || !artist || !status || !controls || !previous || !play || !next || !progress || !progressFill || !seek || !position || !duration || !error) return;

  tile.lang = config.locale;
  panel.dataset.color = config.color;
  panel.dataset.media = "true";
  panel.style.opacity = String(config.opacity / 100);
  panel.hidden = false;
  view.hidden = false;
  view.dataset.density = config.mediaDensity === "compact" ? "compact" : "expanded";
  const fr = config.locale === "fr";
  const interactive = config.mediaControls === true && !editing;
  controls.hidden = !interactive;
  view.dataset.interactive = String(interactive);
  previous.setAttribute("aria-label", fr ? "Piste précédente" : "Previous track");
  next.setAttribute("aria-label", fr ? "Piste suivante" : "Next track");
  seek.setAttribute("aria-label", fr ? "Position de lecture" : "Playback position");
  progress.setAttribute("aria-label", fr ? "Progression" : "Progress");

  let current: MediaSample | null = null;
  let receivedAt = 0;
  let seekPreview: { revision: number; position: number; until: number } | null = null;
  let previewTimer: number | undefined;
  let pendingAction: MediaAction | null = null;
  let busy = false;
  let scrubbing = false;
  let scrubRevision: number | null = null;
  let staleTimer: number | undefined;
  let artwork: string | null = null;
  const validTime = validMediaTime;
  const formatTime = (ms: number | null | undefined) => {
    if (!validTime(ms)) return "—";
    const seconds = Math.floor(ms / 1000);
    const minutes = Math.floor(seconds / 60);
    return `${minutes}:${String(seconds % 60).padStart(2, "0")}`;
  };

  const showArtwork = (value: string | null) => {
    // The host validates image dimensions/type and encodes local bytes.
    // Never use a provider-supplied URL or HTML.
    const safe = value && value.length <= 350_000 && /^data:image\/(png|jpeg);base64,[A-Za-z0-9+/=]+$/.test(value) ? value : null;
    if (safe === artwork) return;
    artwork = safe;
    cover.hidden = !safe;
    placeholder.hidden = !!safe;
    if (safe) cover.src = safe;
    else cover.removeAttribute("src");
  };
  cover.addEventListener("error", () => {
    cover.hidden = true;
    placeholder.hidden = false;
  });

  const render = () => {
    const data = current;
    setText(source, data?.source || (fr ? "Multimédia" : "Media"));
    setText(title, data ? data.title || (fr ? "Titre inconnu" : "Unknown title") : (fr ? "Aucune lecture" : "No media playing"));
    setText(artist, data ? [data.artist, data.album].filter(Boolean).join(" · ") : (fr ? "Aucune session disponible" : "No session available"));
    setText(status, data ? data.playing ? (fr ? "En lecture" : "Playing") : (fr ? "En pause / arrêté" : "Paused / stopped") : "");
    previous.disabled = !interactive || busy || !data?.canPrevious;
    next.disabled = !interactive || busy || !data?.canNext;
    play.disabled = !interactive || busy || !data || !(data.playing ? data.canPause : data.canPlay);
    setText(play, busy && (pendingAction === "play" || pendingAction === "pause") ? "…" : data?.playing ? "❚❚" : "▶");
    play.setAttribute("aria-label", data?.playing ? "Pause" : (fr ? "Lecture" : "Play"));
    renderTimeline();
  };

  const estimatedPosition = () => current
    ? projectMediaPosition(
        current.positionMs, current.durationMs, current.playing, current.playbackRate,
        current.sampleAgeMs + Math.max(0, performance.now() - receivedAt),
      )
    : null;

  const renderTimeline = () => {
    const data = current;
    const length = data?.durationMs;
    const estimate = estimatedPosition();
    const hasTimeline = validTime(length) && length > 0 && estimate !== null;
    const min = data?.minSeekMs;
    const max = data?.maxSeekMs;
    const canSeek = interactive && !!data?.canSeek && hasTimeline && validTime(min) && validTime(max) && min < max && max <= length;
    if (seekPreview && (seekPreview.revision !== data?.revision || performance.now() >= seekPreview.until)) seekPreview = null;
    const dragging = scrubbing && scrubRevision === data?.revision;
    const preview = dragging ? Number(seek.value) : seekPreview?.position;
    const elapsed = estimate === null ? null : validTime(preview) ? preview : Math.floor(estimate);
    // Keep one visual track in the same slot in every state. The range
    // input is only an interaction layer, not the source of the visible fill.
    progress.setAttribute("aria-hidden", String(canSeek));
    seek.hidden = !canSeek;
    seek.disabled = busy || !canSeek;
    const percent = mediaProgressPercent(elapsed, length);
    const width = `${percent ?? 0}%`;
    if (progressFill.style.width !== width) progressFill.style.width = width;
    if (percent === null) {
      progress.removeAttribute("aria-valuenow");
      progress.setAttribute("aria-valuetext", fr ? "Indisponible" : "Unavailable");
    } else {
      progress.setAttribute("aria-valuenow", String(Math.round(percent)));
      progress.removeAttribute("aria-valuetext");
    }
    if (canSeek && !scrubbing && elapsed !== null) {
      seek.min = String(min);
      seek.max = String(max);
      seek.value = String(Math.max(min, Math.min(max, elapsed)));
    }
    setText(position, formatTime(elapsed));
    setText(duration, formatTime(length));
    // Stop ticking if paused, absent, stale, or at the end. New snapshots
    // restart the timer when playback actually resumes.
    setMediaTick(config.id, data?.playing && hasTimeline && estimate < length ? renderTimeline : undefined);
  };

  const update = (data: MediaSample | null) => {
    window.clearTimeout(staleTimer);
    if (!data || current?.revision !== data.revision) {
      seekPreview = null;
      window.clearTimeout(previewTimer);
      // Keep the original drag revision until release; a track change
      // must not turn an old seek gesture into a command for a new track.
      showArtwork(null);
      setText(error, "");
    }
    current = data;
    receivedAt = performance.now();
    // A close observed value confirms the pending seek; otherwise keep
    // the local preview briefly, then return to the authoritative value.
    if (seekPreview && data && data.revision === seekPreview.revision && validTime(data.positionMs)
        && Math.abs(data.positionMs - seekPreview.position) <= 1500) {
      seekPreview = null;
      window.clearTimeout(previewTimer);
    }
    if (data && data.artwork !== undefined) showArtwork(data.artwork);
    render();
    if (data) staleTimer = window.setTimeout(() => update(null), Math.max(0, mediaMaxAgeMs - data.sampleAgeMs));
  };

  const send = async (action: MediaAction, positionMs: number | null = null, revision = current?.revision) => {
    if (!interactive || busy || revision === undefined || current?.revision !== revision) return;
    busy = true;
    pendingAction = action;
    if (action === "seek" && validTime(positionMs)) {
      seekPreview = { revision, position: positionMs, until: performance.now() + 5000 };
    }
    setText(error, fr ? "Commande en cours…" : "Command pending…");
    render();
    try {
      await invoke("control_media", { action, revision, positionMs });
      setText(error, "");
      if (seekPreview?.revision === revision) {
        seekPreview.until = performance.now() + 1500;
        window.clearTimeout(previewTimer);
        previewTimer = window.setTimeout(() => { seekPreview = null; renderTimeline(); }, 1500);
      }
    } catch (reason) {
      seekPreview = null;
      window.clearTimeout(previewTimer);
      setText(error, String(reason) === "unknownResult"
        ? (fr ? "Résultat inconnu" : "Result unknown")
        : (fr ? "Commande indisponible ou refusée" : "Command unavailable or rejected"));
    } finally {
      busy = false;
      pendingAction = null;
      render();
    }
  };

  if (interactive) {
    previous.addEventListener("click", () => void send("previous"));
    next.addEventListener("click", () => void send("next"));
    play.addEventListener("click", () => void send(current?.playing ? "pause" : "play"));
    seek.addEventListener("pointerdown", () => {
      scrubbing = true;
      scrubRevision = current?.revision ?? null;
    });
    seek.addEventListener("input", () => {
      if (scrubbing && scrubRevision === current?.revision) renderTimeline();
    });
    seek.addEventListener("pointercancel", () => {
      scrubbing = false;
      scrubRevision = null;
      render();
    });
    seek.addEventListener("change", () => {
      const revision = scrubbing ? scrubRevision ?? undefined : current?.revision;
      const ms = Number(seek.value);
      scrubbing = false;
      scrubRevision = null;
      if (validTime(ms) && revision !== undefined) void send("seek", ms, revision);
      render();
    });
    seek.addEventListener("pointerup", () => {
      // Release a drag that did not change the slider; let the change
      // handler run first if WebView emits it at pointer release.
      window.setTimeout(() => {
        scrubbing = false;
        scrubRevision = null;
        render();
      }, 0);
    });
  }
  mediaReceivers.set(config.id, update);
  update(null);
  window.addEventListener("pagehide", () => {
    window.clearTimeout(staleTimer);
    window.clearTimeout(previewTimer);
    setMediaTick(config.id);
    mediaReceivers.delete(config.id);
    current = null;
    showArtwork(null);
  }, { once: true });
}

function mount(config: RenderMember, tile: HTMLElement, editing: boolean) {
  const clock = tile.querySelector<HTMLElement>(".clock");
  const time = tile.querySelector<HTMLElement>(".time");
  const date = tile.querySelector<HTMLElement>(".date");

  if (config?.kind === "clock" && clock && time && date) {
    tile.lang = config.locale;
    clock.dataset.color = config.color;
    clock.dataset.wide = config.seconds && !config.hour24 ? "full" : config.seconds || !config.hour24 ? "long" : "short";
    clock.style.opacity = String(config.opacity / 100);
    date.hidden = !config.date;
    clock.hidden = false;
    const locale = config.locale === "fr" ? "fr-FR" : "en-US";
    const timeFormat = new Intl.DateTimeFormat(locale, {
      hour: "2-digit",
      minute: "2-digit",
      second: config.seconds ? "2-digit" : undefined,
      hourCycle: config.hour24 ? "h23" : "h12",
    });
    const dateFormat = new Intl.DateTimeFormat(locale, {
      weekday: "long", day: "numeric", month: "long",
    });
    const interval = config.seconds ? 1000 : 60000;
    const updates = clocks.get(interval) ?? [];
    updates.push((now) => {
      setText(time, timeFormat.format(now));
      if (config.date) setText(date, dateFormat.format(now));
    });
    clocks.set(interval, updates);
  }

  if (config.kind === "media" && clock && time && date) {
    time.hidden = true;
    date.hidden = true;
    mountMedia(config, tile, clock, editing);
  }

  if (config && config.kind !== "clock" && config.kind !== "media" && clock && time && date) {
    tile.lang = config.locale;
    clock.dataset.color = config.color;
    clock.style.opacity = String(config.opacity / 100);
    time.hidden = true;
    date.hidden = true;
    clock.hidden = false;
    const metric = tile.querySelector<HTMLElement>(".metric");
    const label = tile.querySelector<HTMLElement>(".metric-label");
    const value = tile.querySelector<HTMLElement>(".metric-value");
    const detail = tile.querySelector<HTMLElement>(".metric-detail");
    const graph = tile.querySelector<SVGSVGElement>(".metric-graph");
    const line = tile.querySelector<SVGPolylineElement>(".metric-line");
    const ring = tile.querySelector<HTMLElement>(".metric-ring");
    const bar = tile.querySelector<HTMLElement>(".metric-bar");
    const fill = tile.querySelector<HTMLElement>(".metric-fill");
    if (metric && label && value && detail && graph && line && ring && bar && fill) {
      metric.hidden = false;
      const fr = config.locale === "fr";
      const isTemperature = config.kind === "temperature";
      const isNetwork = config.kind === "network";
      const isStorage = config.kind === "storage";
      const isSensor = config.kind === "sensor";
      const storageActivity = config.storageView === "activity";
      const storageCombined = isStorage && config.storageView === "combined";
      const secondLine = tile.querySelector<SVGPolylineElement>(".metric-line-secondary");
      const thermalZone = config.temperatureSource === "thermalZone";
      label.textContent = isTemperature
        ? thermalZone ? (fr ? "Zone thermique" : "Thermal zone") : (fr ? "Température GPU" : "GPU temperature")
        : config.kind === "gpu" ? (fr ? "GPU · moteur max." : "GPU · busiest engine")
        : isNetwork ? (fr ? "Réseau" : "Network")
        : isStorage ? `${config.storageVolume ?? "C:"} · ${storageCombined ? (fr ? "Stockage" : "Storage") : storageActivity ? (fr ? "Activité" : "Activity") : (fr ? "Espace utilisé" : "Space used")}`
        : config.kind.toUpperCase();
      if (config.kind === "gpu" || isNetwork || isStorage) detail.dataset.gpu = "true";
      if (secondLine) secondLine.style.display = isNetwork && config.metricStyle === "graph" ? "" : "none";
      graph.toggleAttribute("hidden", config.metricStyle !== "graph");
      ring.hidden = config.metricStyle !== "ring";
      bar.hidden = config.metricStyle !== "bar";
      const combinedPanel = tile.querySelector<HTMLElement>(".storage-combined");
      const combinedUpdate = storageCombined && combinedPanel ? mountCombinedStorage(combinedPanel, config) : null;
      if (combinedUpdate) {
        metric.dataset.combined = "true";
        value.hidden = true;
        detail.hidden = true;
        graph.toggleAttribute("hidden", true);
        ring.hidden = true;
        bar.hidden = true;
        combinedUpdate(null);
      } else if (isStorage && config.storageDensity === "compact") {
        metric.dataset.storageCompact = "true";
      }
      const history: number[] = [];
      let sensorKind: SensorReading["kind"] | undefined;
      let networkRevision: number | null | undefined;
      const traffic: [number, number][] = [];
      const fmt = new Intl.NumberFormat(config.locale, { maximumFractionDigits: 1 });
      const gib = (bytes: number) => fmt.format(bytes / (1024 ** 3));
      const unavailable = config.locale === "fr" ? "Indisponible" : "Unavailable";
      const initial = config.locale === "fr" ? "Mesure en cours…" : "Sampling…";
      detail.textContent = initial;
      let staleTimer: number | undefined;
      const markUnavailable = () => {
        combinedUpdate?.(null);
        setText(value, "—");
        setText(detail, unavailable);
        if (isSensor) {
          setText(label, fr ? "Capteur matériel" : "Hardware sensor");
          graph.toggleAttribute("hidden", true);
          ring.hidden = true;
          bar.hidden = true;
        }
        traffic.length = 0;
        secondLine?.removeAttribute("points");
        if (config.metricStyle === "graph") {
          history.length = 0;
          line.removeAttribute("points");
        } else if (config.metricStyle === "ring") {
          ring.style.setProperty("--level", "0%");
        } else {
          fill.style.width = "0%";
        }
      };
      const gpuDetail = (hardware: SystemSample["hardware"]) => {
        const bytes = (value: number | null | undefined) => value == null ? "—" : `${gib(value)} GiB`;
        const mhz = hardware?.gpuMemoryMhz == null ? "—" : `${fmt.format(hardware.gpuMemoryMhz)} MHz`;
        return fr
          ? `Dédiée : ${bytes(hardware?.gpuDedicatedBytes)} · Partagée : ${bytes(hardware?.gpuSharedBytes)}\nMémoire max. : ${mhz}`
          : `Dedicated: ${bytes(hardware?.gpuDedicatedBytes)} · Shared: ${bytes(hardware?.gpuSharedBytes)}\nMax memory: ${mhz}`;
      };
      const known = (reading: number | null | undefined): reading is number =>
        typeof reading === "number" && Number.isFinite(reading) && reading >= 0;
      const rate = (reading: number | null | undefined) => {
        if (!known(reading)) return "—";
        if (reading >= 1024 ** 3) return `${fmt.format(reading / 1024 ** 3)} GiB/s`;
        if (reading >= 1024 ** 2) return `${fmt.format(reading / 1024 ** 2)} MiB/s`;
        if (reading >= 1024) return `${fmt.format(reading / 1024)} KiB/s`;
        return `${fmt.format(reading)} B/s`;
      };
      const renderLevel = (reading: number) => {
        const level = Math.max(0, Math.min(100, reading));
        if (config.metricStyle === "graph") {
          history.push(level);
          if (history.length > 60) history.shift();
          line.setAttribute("points", history.map((p, i) => `${100 * i / Math.max(1, history.length - 1)},${29 - p * 0.28}`).join(" "));
        } else if (config.metricStyle === "ring") {
          const next = `${level}%`;
          if (ring.style.getPropertyValue("--level") !== next) ring.style.setProperty("--level", next);
        } else {
          const next = `${level}%`;
          if (fill.style.width !== next) fill.style.width = next;
        }
      };
      receivers.set(config.id, (sample, io) => {
        window.clearTimeout(staleTimer);
        staleTimer = window.setTimeout(markUnavailable, 12000);
        if (isSensor) {
          const data = io?.sensor;
          const display = data && sensorDisplay(data.kind, data.value, config.sensorMax);
          const base = fr ? "Capteur matériel" : "Hardware sensor";
          setText(label, data?.name || base);
          if (!data || !display || display.level === null || data.value === null) {
            markUnavailable();
            graph.toggleAttribute("hidden", true);
            ring.hidden = true;
            bar.hidden = true;
            return;
          }
          if (sensorKind !== data.kind) {
            history.length = 0;
            sensorKind = data.kind;
          }
          graph.toggleAttribute("hidden", config.metricStyle !== "graph");
          ring.hidden = config.metricStyle !== "ring";
          bar.hidden = config.metricStyle !== "bar";
          const formatted = data.kind === "voltage" ? new Intl.NumberFormat(config.locale, { maximumFractionDigits: 3 }).format(data.value) : fmt.format(data.value);
          setText(value, `${formatted} ${display.unit}`);
          setText(detail, `LibreHardwareMonitor · ${fr ? "Échelle" : "Scale"} 0–${fmt.format(display.max)} ${display.unit}`);
          renderLevel(display.level);
          return;
        }
        if (isNetwork) {
          const data = io?.network;
          if (!data || !data.connected) {
            markUnavailable();
            if (data && !data.connected) setText(detail, fr ? "Interface déconnectée" : "Interface disconnected");
            return;
          }
          if (networkRevision !== data.sourceRevision) {
            traffic.length = 0;
            line.removeAttribute("points");
            secondLine?.removeAttribute("points");
            networkRevision = data.sourceRevision;
          }
          if (!known(data.download) || !known(data.upload)) {
            markUnavailable();
            return;
          }
          setText(value, `↓ ${rate(data.download)}`);
          const upload = `↑ ${rate(data.upload)}`;
          if (config.metricStyle === "graph") {
            traffic.push([data.download, data.upload]);
            if (traffic.length > 60) traffic.shift();
            const max = Math.max(1024, ...traffic.flat());
            const scale = 2 ** Math.ceil(Math.log2(max));
            const points = (direction: 0 | 1) => traffic.map((p, i) =>
              `${100 * i / Math.max(1, traffic.length - 1)},${29 - p[direction] / scale * 28}`).join(" ");
            line.setAttribute("points", points(0));
            secondLine?.setAttribute("points", points(1));
            setText(detail, `${upload} · ${fr ? "pointillés" : "dashed"}\n${fr ? "Échelle" : "Scale"} 0–${rate(scale)}`);
          } else {
            const available = known(data.utilization);
            ring.hidden = config.metricStyle !== "ring" || !available;
            bar.hidden = config.metricStyle !== "bar" || !available;
            if (available) renderLevel(data.utilization as number);
            setText(detail, `${upload}\n${fr ? "Lien" : "Link"} : ${known(data.utilization) ? `${fmt.format(data.utilization)}%` : unavailable}`);
          }
          return;
        }
        if (isStorage) {
          const data = io?.storage;
          if (combinedUpdate) {
            combinedUpdate(data);
            return;
          }
          if (!data || !known(data.total) || data.total <= 0 || !known(data.free)) {
            markUnavailable();
            return;
          }
          const used = Math.max(0, data.total - data.free);
          const capacity = used * 100 / data.total;
          const reading = storageActivity ? data.activity : capacity;
          if (known(reading)) {
            setText(value, `${fmt.format(reading)}%`);
            renderLevel(reading);
          } else {
            markUnavailable();
          }
          const activity = known(data.activity) ? `${fmt.format(data.activity)}%` : "—";
          setText(detail, `${gib(used)}/${gib(data.total)} GiB · ${gib(data.free)} GiB ${fr ? "libres" : "free"}\n${fr ? "L" : "R"} ${rate(data.read)} · ${fr ? "É" : "W"} ${rate(data.write)} · ${fr ? "Act." : "Busy"} ${activity}`);
          return;
        }
        const memory = sample.memory;
        const hardware = sample.hardware;
        const reading = config.kind === "cpu" ? sample.cpu
          : config.kind === "gpu" ? hardware?.gpuPercent ?? null
          : isTemperature ? (thermalZone ? hardware?.thermalZoneTemperature : hardware?.gpuTemperature) ?? null
          : memory && memory.total > 0 ? (memory.total - memory.available) * 100 / memory.total : null;
        if (reading === null || !Number.isFinite(reading)) {
          markUnavailable();
          if (config.kind === "gpu" && hardware) setText(detail, gpuDetail(hardware));
          return;
        }
        // Temperature visualization uses a fixed 0–120 °C scale, not
        // percentage utilization or a hardware safety threshold.
        const level = Math.max(0, Math.min(100, isTemperature ? reading / 120 * 100 : reading));
        setText(value, isTemperature ? `${fmt.format(reading)} °C` : `${fmt.format(level)}%`);
        if (config.kind === "gpu") {
          setText(detail, gpuDetail(hardware));
        } else if (isTemperature) {
          setText(detail, fr ? "Max. relevé · échelle 0–120 °C" : "Highest reported · 0–120 °C scale");
        } else {
          setText(detail, config.kind === "ram" && memory
            ? `${gib(memory.total - memory.available)} / ${gib(memory.total)} GiB · ${gib(memory.available)} ${fr ? "dispo." : "free"}`
            : fr ? "Temps processeur" : "Processor time");
        }
        renderLevel(level);
      });
      staleTimer = window.setTimeout(markUnavailable, 12000);
      window.addEventListener("pagehide", () => window.clearTimeout(staleTimer), { once: true });
    }
  }

  if (editing) {
    const layer = tile.querySelector<HTMLElement>(".edit-layer");
    const move = tile.querySelector<HTMLElement>(".move-handle");
    const resize = tile.querySelector<HTMLElement>(".resize-handle");
    const error = tile.querySelector<HTMLElement>(".edit-error");
    if (layer && move && resize && error) {
      layer.hidden = false;
      move.textContent = config.locale === "fr" ? "Déplacer" : "Move";
      resize.setAttribute("aria-label", config.locale === "fr" ? "Redimensionner" : "Resize");
      const start = (event: PointerEvent, resizing: boolean) => {
        if (event.button !== 0) return;
        event.preventDefault();
        error.textContent = "";
        void invoke("drag_widget", { resize: resizing }).catch(() => {
          error.textContent = config.locale === "fr" ? "Réessayez" : "Retry";
        });
      };
      move.addEventListener("pointerdown", (event) => start(event, false));
      resize.addEventListener("pointerdown", (event) => start(event, true));
    }
  }
}

const surface = window.__AETHER_SURFACE__;
const template = document.querySelector<HTMLTemplateElement>("#widget-template");
if (surface && template && surface.width > 0 && surface.height > 0) {
  const percent = (value: number, total: number) => `${100 * value / total}%`;
  for (const config of surface.members) {
    const fragment = template.content.cloneNode(true) as DocumentFragment;
    const tile = fragment.querySelector<HTMLElement>(".widget-tile");
    if (!tile) continue;
    // Ratios of physical pixels map to the client viewport regardless of DPI.
    // Single edit windows keep filling their client area during native resize.
    tile.style.left = percent(config.x, surface.width);
    tile.style.top = percent(config.y, surface.height);
    tile.style.width = percent(config.width, surface.width);
    tile.style.height = percent(config.height, surface.height);
    document.body.append(fragment);
    mount(config, tile, surface.editing);
  }
}

startClocks();
window.addEventListener("pagehide", () => {
  for (const timer of clockTimers.values()) window.clearTimeout(timer);
  clockTimers.clear();
  clocks.clear();
  receivers.clear();
}, { once: true });
