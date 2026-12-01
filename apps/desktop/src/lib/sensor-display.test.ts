import { describe, expect, it } from "vitest";
import { sensorDisplay } from "./sensor-display";

describe("hardware sensor display", () => {
  it("uses physical units, not percentage for arbitrary sensors", () => {
    expect(sensorDisplay("temperature", 60)).toEqual({ unit: "°C", max: 120, level: 50 });
    expect(sensorDisplay("clock", 3000)).toEqual({ unit: "MHz", max: 6000, level: 50 });
    expect(sensorDisplay("power", 100, 200)).toEqual({ unit: "W", max: 200, level: 50 });
    expect(sensorDisplay("fan", 2500)).toEqual({ unit: "RPM", max: 5000, level: 50 });
  });
  it("keeps unavailable distinct from zero and clamps visualization only", () => {
    expect(sensorDisplay("fan", null)?.level).toBeNull();
    expect(sensorDisplay("fan", 0)?.level).toBe(0);
    expect(sensorDisplay("temperature", -5)?.level).toBe(0);
    expect(sensorDisplay("power", 500)?.level).toBe(100);
    expect(sensorDisplay("voltage", 1, 0)?.max).toBe(2);
  });
});
