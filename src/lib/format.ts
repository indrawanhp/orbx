const pad = (n: number) => String(n).padStart(2, "0");

/** "2h 10m", "45m", or "now" when the moment has passed. */
export function formatResetIn(resetsAt: string, now: number): string {
  const ms = Date.parse(resetsAt) - now;
  if (!(ms > 60_000)) return ms > 0 ? "<1m" : "now";
  const h = Math.floor(ms / 3_600_000);
  const m = Math.floor((ms % 3_600_000) / 60_000);
  return h > 0 ? `${h}h ${m}m` : `${m}m`;
}

export const formatClock = (ms: number) => {
  const d = new Date(ms);
  return `${pad(d.getHours())}:${pad(d.getMinutes())}`;
};

export const formatWeekdayShort = (ms: number) => new Date(ms).toLocaleDateString("en-US", { weekday: "short" });

/** Whole percent, but usage under 1% keeps one decimal ("0.2") and never rounds a non-zero value down to 0. */
export function formatPercent(p: number): string {
  if (p > 0 && p < 1) {
    const r = Math.round(p * 10) / 10;
    if (r === 0) return "<0.1";
    return r >= 1 ? "1" : r.toFixed(1);
  }
  return String(Math.round(p));
}
