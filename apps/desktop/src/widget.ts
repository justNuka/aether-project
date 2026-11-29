import { invoke } from "@tauri-apps/api/core";
import type { WidgetConfig } from "./lib/native";
import "./widget.css";

declare global {
  interface Window {
    __AETHER_WIDGET__?: Pick<WidgetConfig, "kind" | "locale" | "opacity" | "color" | "hour24" | "seconds" | "date" | "metricStyle"> & { editing: boolean };
    __AETHER_METRICS__?: (sample: SystemSample) => void;
  }
}

interface SystemSample {
  cpu: number | null;
  memory: { total: number; available: number } | null;
}

const config = window.__AETHER_WIDGET__;
const clock = document.getElementById("clock");
const time = document.getElementById("time");
const date = document.getElementById("date");

if (config?.kind === "clock" && clock && time && date) {
  document.documentElement.lang = config.locale;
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
  let timer: number | undefined;
  const tick = () => {
    const now = new Date();
    time.textContent = timeFormat.format(now);
    if (config.date) date.textContent = dateFormat.format(now);
    timer = window.setTimeout(tick, interval - (Date.now() % interval) + 20);
  };
  tick();
  window.addEventListener("pagehide", () => window.clearTimeout(timer), { once: true });
}

if (config && config.kind !== "clock" && clock && time && date) {
  document.documentElement.lang = config.locale;
  clock.dataset.color = config.color;
  clock.style.opacity = String(config.opacity / 100);
  time.hidden = true;
  date.hidden = true;
  clock.hidden = false;
  const metric = document.getElementById("metric");
  const label = document.getElementById("metric-label");
  const value = document.getElementById("metric-value");
  const detail = document.getElementById("metric-detail");
  const graph = document.getElementById("metric-graph");
  const line = document.getElementById("metric-line");
  const ring = document.getElementById("metric-ring");
  const bar = document.getElementById("metric-bar");
  const fill = document.getElementById("metric-fill");
  if (metric && label && value && detail && graph && line && ring && bar && fill) {
    metric.hidden = false;
    label.textContent = config.kind === "cpu" ? "CPU" : "RAM";
    graph.toggleAttribute("hidden", config.metricStyle !== "graph");
    ring.hidden = config.metricStyle !== "ring";
    bar.hidden = config.metricStyle !== "bar";
    const history: number[] = [];
    const fmt = new Intl.NumberFormat(config.locale, { maximumFractionDigits: 1 });
    const gib = (bytes: number) => fmt.format(bytes / (1024 ** 3));
    const unavailable = config.locale === "fr" ? "Indisponible" : "Unavailable";
    const initial = config.locale === "fr" ? "Mesure en cours…" : "Sampling…";
    detail.textContent = initial;
    let staleTimer: number | undefined;
    const markUnavailable = () => {
      value.textContent = "—";
      detail.textContent = unavailable;
      history.length = 0;
      line.removeAttribute("points");
      ring.style.setProperty("--level", "0%");
      fill.style.width = "0%";
    };
    window.__AETHER_METRICS__ = (sample) => {
      window.clearTimeout(staleTimer);
      staleTimer = window.setTimeout(markUnavailable, 12000);
      const memory = sample.memory;
      const percent = config.kind === "cpu" ? sample.cpu
        : memory && memory.total > 0 ? (memory.total - memory.available) * 100 / memory.total : null;
      if (percent === null || !Number.isFinite(percent)) {
        markUnavailable();
        return;
      }
      const level = Math.max(0, Math.min(100, percent));
      value.textContent = `${fmt.format(level)}%`;
      detail.textContent = config.kind === "ram" && memory
        ? `${gib(memory.total - memory.available)} / ${gib(memory.total)} GiB · ${gib(memory.available)} ${config.locale === "fr" ? "dispo." : "free"}`
        : config.locale === "fr" ? "Temps processeur" : "Processor time";
      history.push(level);
      if (history.length > 60) history.shift();
      line.setAttribute("points", history.map((p, i) => `${100 * i / Math.max(1, history.length - 1)},${29 - p * 0.28}`).join(" "));
      ring.style.setProperty("--level", `${level}%`);
      fill.style.width = `${level}%`;
    };
    window.addEventListener("pagehide", () => window.clearTimeout(staleTimer), { once: true });
  }
}

if (config?.editing) {
  const layer = document.getElementById("edit-layer");
  const move = document.getElementById("move-handle");
  const resize = document.getElementById("resize-handle");
  const error = document.getElementById("edit-error");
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
