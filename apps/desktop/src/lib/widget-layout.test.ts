import { describe, expect, it } from "vitest";
import type { MonitorInfo } from "./native";
import { createClock, createWidget, fitWidget, nextWidgetId, overviewBounds, resolveWidgetMonitor } from "./widget-layout";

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
