import type { SensorKind } from "./native";

const scales: Record<SensorKind, { unit: string; max: number }> = {
  temperature: { unit: "°C", max: 120 },
  clock: { unit: "MHz", max: 6000 },
  power: { unit: "W", max: 300 },
  fan: { unit: "RPM", max: 5000 },
  voltage: { unit: "V", max: 2 },
  load: { unit: "%", max: 100 },
};

export function sensorDisplay(kind: SensorKind, value: number | null, customMax?: number | null) {
  const scale = scales[kind];
  if (!scale) return null;
  const max = typeof customMax === "number" && Number.isInteger(customMax) && customMax >= 1 && customMax <= 100000
    ? customMax : scale.max;
  return {
    unit: scale.unit,
    max,
    level: typeof value === "number" && Number.isFinite(value)
      ? Math.min(100, Math.max(0, value / max * 100)) : null,
  };
}
