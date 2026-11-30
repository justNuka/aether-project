import { describe, expect, it } from "vitest";
import { mediaMaxAgeMs, mediaProgressPercent, projectMediaPosition } from "./media-timeline";

describe("local media timeline", () => {
  it("interpolates between native updates and honors playback speed", () => {
    expect(projectMediaPosition(450_000, 600_000, true, 1, 1000)).toBe(451_000);
    expect(projectMediaPosition(450_000, 600_000, true, 2, 1250)).toBe(452_500);
    expect(projectMediaPosition(450_000, 600_000, true, 0.5, 500)).toBe(450_250);
  });
  it("freezes paused playback and clamps the end of the track", () => {
    expect(projectMediaPosition(1000, 4000, false, 1, 2000)).toBe(1000);
    expect(projectMediaPosition(3500, 4000, true, 1, 2000)).toBe(4000);
  });
  it("does not invent a timeline or extrapolate stale snapshots", () => {
    expect(projectMediaPosition(null, 4000, true, 1, 0)).toBeNull();
    expect(projectMediaPosition(0, 0, true, 1, 0)).toBeNull();
    expect(projectMediaPosition(1000, 4000, true, 1, mediaMaxAgeMs)).toBeNull();
    expect(projectMediaPosition(1000, 4000, true, 1, -1)).toBeNull();
  });
});

describe("media progress track", () => {
  it("uses the same percentage for passive and interactive presentation", () => {
    expect(mediaProgressPercent(0, 1000)).toBe(0);
    expect(mediaProgressPercent(250, 1000)).toBe(25);
    expect(mediaProgressPercent(1500, 1000)).toBe(100);
  });
  it("keeps unavailable duration or position distinct from zero", () => {
    expect(mediaProgressPercent(null, 1000)).toBeNull();
    expect(mediaProgressPercent(0, null)).toBeNull();
    expect(mediaProgressPercent(0, 0)).toBeNull();
    expect(mediaProgressPercent(-1, 1000)).toBeNull();
  });
});
