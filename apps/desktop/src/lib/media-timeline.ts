// Predict presentation time only. The native session remains authoritative.
export const mediaMaxAgeMs = 8000;

export function validMediaTime(ms: number | null | undefined): ms is number {
  return typeof ms === "number" && Number.isSafeInteger(ms) && ms >= 0;
}

export function projectMediaPosition(
  positionMs: number | null | undefined,
  durationMs: number | null | undefined,
  playing: boolean,
  rate: number,
  ageMs: number,
): number | null {
  if (!validMediaTime(positionMs) || !validMediaTime(durationMs) || durationMs === 0) return null;
  if (!Number.isFinite(ageMs) || ageMs < 0 || ageMs >= mediaMaxAgeMs) return null;
  const speed = Number.isFinite(rate) && rate >= 0 && rate <= 16 ? rate : 1;
  return Math.min(durationMs, positionMs + (playing ? ageMs * speed : 0));
}

// null means unknown, not zero elapsed. The renderer keeps an empty track
// visible but does not announce a fabricated percentage in this case.
export function mediaProgressPercent(positionMs: number | null | undefined, durationMs: number | null | undefined): number | null {
  if (!validMediaTime(positionMs) || !validMediaTime(durationMs) || durationMs === 0) return null;
  return Math.min(100, positionMs / durationMs * 100);
}
