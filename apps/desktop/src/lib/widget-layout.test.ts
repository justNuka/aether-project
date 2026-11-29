import { describe, expect, it } from "vitest";
import type { MonitorInfo } from "./native";
import { createClock, createWidget, fitWidget, nextWidgetId } from "./widget-layout";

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
