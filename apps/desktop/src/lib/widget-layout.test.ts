import { describe, expect, it } from "vitest";
import type { MonitorInfo, WidgetConfig } from "./native";
import { createClock, createWidget, fitWidget, nextWidgetId, overviewBounds, resolveWidgetMonitor, maxWidgets, placeNewWidget, applyLayoutPreset, layoutPresets, widgetLabel, normalizeWidgetName, storageSizePreset, mediaSizePreset } from "./widget-layout";

const monitor: MonitorInfo = {
  device: "display", primary: true,
  bounds: { x: -1920, y: 0, width: 1920, height: 1080 },
  workArea: { x: -1920, y: 0, width: 1000, height: 600 },
  dpiX: 96, dpiY: 96,
};

describe("widget layout", () => {
  it("uses coordinates relative to a monitor", () => {
    const clock = createClock(1, monitor, "fr");
    expect(clock.x).toBe(676);
    expect(clock.y).toBe(24);
    expect(clock.locale).toBe("fr");
  });
  it("clamps a move and resize inside the work area", () => {
    const widget = createClock(1, monitor, "en");
    const fitted = fitWidget({ ...widget, x: 9999, y: -10, width: 2000 }, monitor);
    expect(fitted.width).toBe(1000);
    expect(fitted.x).toBe(0);
    expect(fitted.y).toBe(0);
  });
  it("creates distinct metric defaults", () => {
    expect(createWidget(1, monitor, "fr", "cpu").metricStyle).toBe("graph");
    expect(createWidget(2, monitor, "fr", "ram").metricStyle).toBe("ring");
    expect(createWidget(3, monitor, "fr", "gpu").color).toBe("green");
    expect(createWidget(4, monitor, "fr", "temperature").kind).toBe("temperature");
    expect(createWidget(5, monitor, "fr", "network").kind).toBe("network");
    expect(createWidget(6, monitor, "fr", "storage").kind).toBe("storage");
  });
  it("finds an unused bounded identifier", () => {
    expect(nextWidgetId([createClock(1, monitor, "fr"), createClock(3, monitor, "fr")])).toBe(2);
  });
});

describe("multi-screen overview", () => {
  it("preserves relative physical coordinates for a screen left of the primary", () => {
    const primary = { ...monitor, device: "primary", primary: true, bounds: { x: 0, y: 0, width: 2560, height: 1440 } };
    const secondary = { ...monitor, primary: false, bounds: { x: -1920, y: 200, width: 1920, height: 1080 } };
    expect(overviewBounds([secondary, primary])).toEqual({ x: -1920, y: 0, width: 4480, height: 1440 });
    expect(resolveWidgetMonitor(createClock(1, secondary, "en"), [secondary, primary])?.device).toBe(secondary.device);
    expect(resolveWidgetMonitor({ ...createClock(1, secondary, "en"), monitor: "missing" }, [secondary, primary])?.device).toBe("primary");
    expect(overviewBounds([])).toBeNull();
  });
});

describe("widget capacity", () => {
  it("finds twenty non-overlapping default slots on a large work area", () => {
    const large = { ...monitor, workArea: { x: -1920, y: 0, width: 1920, height: 1080 } };
    const widgets: WidgetConfig[] = [];
    for (let id = 1; id <= maxWidgets; id++) {
      const next = placeNewWidget(createClock(id, large, "fr"), large, widgets, [large]);
      expect(widgets.every((item) => next.x >= item.x + item.width || next.x + next.width <= item.x
        || next.y >= item.y + item.height || next.y + next.height <= item.y)).toBe(true);
      widgets.push(next);
    }
    expect(widgets).toHaveLength(20);
    expect(nextWidgetId(widgets)).toBe(21);
  });
  it("keeps valid geometry when no free slot exists", () => {
    const small = { ...monitor, workArea: { x: 0, y: 0, width: 300, height: 150 } };
    const first = createClock(1, small, "fr");
    const next = placeNewWidget(createClock(2, small, "fr"), small, [first], [small]);
    expect([next.x, next.y, next.width, next.height]).toEqual([0, 0, 300, 150]);
  });
});


describe("widget names", () => {
  it("keeps the localized kind and ID independently of the custom name", () => {
    const clock = createClock(1, monitor, "fr");
    expect(widgetLabel(clock, "Horloge")).toBe("Horloge #1");
    const named = normalizeWidgetName({ ...clock, name: "  Salon  " });
    expect(named.kind).toBe("clock");
    expect(widgetLabel(named, "Horloge")).toBe("Salon · Horloge #1");
    expect(normalizeWidgetName({ ...named, name: "   " })).toEqual(clock);
  });
});

describe("edge layout presets", () => {
  const group = [
    { ...createClock(1, monitor, "fr"), name: "Salon" },
    { ...createWidget(2, monitor, "fr", "cpu"), width: 180, height: 200 },
    { ...createWidget(3, monitor, "fr", "ram"), enabled: false },
    createClock(4, monitor, "fr"),
  ];
  for (const preset of layoutPresets) {
    it(`packs ${preset} without overlap, resizing or changing metadata`, () => {
      const result = applyLayoutPreset(group, [monitor], monitor.device, preset);
      expect(result.ok).toBe(true);
      if (!result.ok) return;
      for (const [index, widget] of result.widgets.entries()) {
        expect({ ...widget, x: group[index].x, y: group[index].y }).toEqual(group[index]);
        expect(widget.x).toBeGreaterThanOrEqual(0);
        expect(widget.y).toBeGreaterThanOrEqual(0);
        expect(widget.x + widget.width).toBeLessThanOrEqual(monitor.workArea.width);
        expect(widget.y + widget.height).toBeLessThanOrEqual(monitor.workArea.height);
        expect(result.widgets.slice(0, index).every((other) =>
          widget.x >= other.x + other.width || widget.x + widget.width <= other.x
          || widget.y >= other.y + other.height || widget.y + widget.height <= other.y)).toBe(true);
      }
      const first = result.widgets[0];
      if (preset === "left") expect(first.x).toBe(12);
      if (preset === "right") expect(first.x + first.width).toBe(monitor.workArea.width - 12);
      if (preset === "top") expect(first.y).toBe(12);
      if (preset === "bottom") expect(first.y + first.height).toBe(monitor.workArea.height - 12);
    });
  }
  it("keeps other screens unchanged and can arrange all screens independently", () => {
    const second = { ...monitor, device: "second", primary: false };
    const other = createClock(5, second, "en");
    const widgets = [...group, other];
    const one = applyLayoutPreset(widgets, [monitor, second], monitor.device, "left");
    expect(one.ok && one.widgets[4]).toEqual(other);
    const all = applyLayoutPreset(widgets, [monitor, second], null, "left");
    expect(all.ok && all.widgets[4].x).toBe(12);
    expect(all.ok && all.widgets[4].monitor).toBe(second.device);
  });
  it("rejects a crowded screen atomically or an unavailable saved display", () => {
    const small = { ...monitor, workArea: { ...monitor.workArea, width: 300, height: 150 } };
    expect(applyLayoutPreset(group, [small], small.device, "left")).toEqual({ ok: false, reason: "space" });
    expect(applyLayoutPreset([{ ...group[0], monitor: "missing" }], [monitor], null, "left")).toEqual({ ok: false, reason: "missingMonitor" });
    expect(applyLayoutPreset([], [monitor], null, "left")).toEqual({ ok: false, reason: "noWidgets" });
  });
});


describe("storage presentation presets", () => {
  it("defaults new storage widgets to combined compact and keeps other fields when expanding", () => {
    const widget = createWidget(1, monitor, "fr", "storage");
    expect(widget.storageView).toBe("combined");
    expect(widget.storageDensity).toBe("compact");
    expect([widget.width, widget.height]).toEqual([300, 128]);
    const expanded = storageSizePreset({ ...widget, name: "SSD", storageVolume: "D:" }, monitor, "expanded");
    expect([expanded.width, expanded.height]).toEqual([400, 220]);
    expect(expanded.storageDensity).toBe("expanded");
    expect(expanded.storageVolume).toBe("D:");
    expect(expanded.storageView).toBe("combined");
    expect(expanded.name).toBe("SSD");
    expect(expanded.x + expanded.width).toBeLessThanOrEqual(monitor.workArea.width);
    expect(expanded.y + expanded.height).toBeLessThanOrEqual(monitor.workArea.height);
  });
});


describe("media presentation presets", () => {
  it("creates a passive media tile and preserves source and control opt-in on resize", () => {
    const widget = createWidget(7, monitor, "fr", "media");
    expect(widget.kind).toBe("media");
    expect(widget.mediaDensity).toBe("compact");
    expect(widget.mediaControls ?? false).toBe(false);
    const expanded = mediaSizePreset({ ...widget, mediaSource: "Spotify.exe", mediaControls: true }, monitor, "expanded");
    expect([expanded.width, expanded.height]).toEqual([440, 240]);
    expect(expanded.mediaSource).toBe("Spotify.exe");
    expect(expanded.mediaControls).toBe(true);
    expect(expanded.x + expanded.width).toBeLessThanOrEqual(monitor.workArea.width);
  });
});
