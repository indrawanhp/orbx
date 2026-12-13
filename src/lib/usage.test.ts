import { alertLevel, worstTier, projection, aheadOfPace } from "./usage";
import type { UsageTier } from "../types/usage";

const H = 3600_000;
const T0 = Date.parse("2026-12-13T00:00:00Z");
const tier = (percent: number, over: Partial<UsageTier> = {}): UsageTier => ({
  id: "session",
  label: "Session",
  percent,
  resetsAt: new Date(T0 + 5 * H).toISOString(),
  windowSeconds: 5 * 3600,
  ...over,
});
const now = T0 + 2.5 * H;

test("alertLevel thresholds are 80 and 95", () => {
  expect(alertLevel(79)).toBe("ok");
  expect(alertLevel(80)).toBe("warn");
  expect(alertLevel(94.9)).toBe("warn");
  expect(alertLevel(95)).toBe("critical");
});

test("worstTier returns null for empty and the highest percent otherwise", () => {
  expect(worstTier([])).toBeNull();
  expect(worstTier([tier(10), tier(70, { id: "w" }), tier(30)])?.percent).toBe(70);
});

test("projection is null without a window or outside it", () => {
  expect(projection(tier(50, { resetsAt: null }), now)).toBeNull();
  expect(projection(tier(50, { windowSeconds: null }), now)).toBeNull();
  expect(projection(tier(50), T0 + 6 * H)).toBeNull();
});

test("projection outAt is null when pace reaches 100% only at reset", () => {
  expect(projection(tier(50), now)?.outAt).toBeNull();
});

test("projection outAt is before reset when burning faster than the window", () => {
  const p = projection(tier(60), now)!;
  expect(p.outAt).not.toBeNull();
  expect(p.outAt!).toBeLessThan(p.end);
});

test("aheadOfPace needs percent >= 40 and >= 15 points ahead of elapsed share", () => {
  expect(aheadOfPace(tier(30), now)).toBe(false);
  expect(aheadOfPace(tier(60), now)).toBe(false); // 10 points ahead of 50%
  expect(aheadOfPace(tier(70), now)).toBe(true);
});
