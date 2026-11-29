import type { WidgetConfig } from "./lib/native";
import "./widget.css";

declare global {
  interface Window {
    __AETHER_WIDGET__?: Pick<WidgetConfig, "kind" | "locale" | "opacity" | "color" | "hour24" | "seconds" | "date">;
  }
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
