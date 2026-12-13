import type { UsageTier } from "../types/usage";

export type AlertLevel = "ok" | "warn" | "critical";

export interface Projection {
  start: number;
  end: number;
  /** % per ms since the window opened. */
  pace: number;
  /** When the tier hits 100% at this pace, if that is before the reset. */
  outAt: number | null;
}

export function alertLevel(percent: number): AlertLevel {
  if (percent >= 95) return "critical";
  if (percent >= 80) return "warn";
  return "ok";
}

export function worstTier(tiers: UsageTier[]): UsageTier | null {
  return tiers.reduce<UsageTier | null>((w, t) => (w === null || t.percent > w.percent ? t : w), null);
}

/** Straight-line burn since the window opened (usage is 0% at every reset). */
export function projection(tier: UsageTier, now: number): Projection | null {
  if (!tier.resetsAt || !tier.windowSeconds) return null;
  const end = Date.parse(tier.resetsAt);
  const start = end - tier.windowSeconds * 1000;
  if (!(now > start && now < end)) return null;
  const pace = tier.percent / (now - start);
  const outAt = pace > 0 ? now + (100 - tier.percent) / pace : null;
  return { start, end, pace, outAt: outAt !== null && outAt < end ? outAt : null };
}

/** True when usage runs ahead of the elapsed share of the window by >= 15 points. */
export function aheadOfPace(tier: UsageTier, now: number): boolean {
  const p = projection(tier, now);
  if (!p || tier.percent < 40) return false;
  const elapsed = (now - p.start) / (p.end - p.start);
  return tier.percent - elapsed * 100 >= 15;
}
