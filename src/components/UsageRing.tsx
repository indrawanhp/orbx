import type { AlertLevel } from "../lib/usage";

const COLORS: Record<AlertLevel, string> = { ok: "#22C55E", warn: "#F59E0B", critical: "#EF4444" };
const R = 14;
const C = 2 * Math.PI * R;

export default function UsageRing({ percent, level, dim }: { percent: number; level: AlertLevel; dim: boolean }) {
  const pct = Math.max(0, Math.min(100, percent));
  return (
    <span data-level={level} data-dim={dim ? "true" : "false"} style={{ position: "relative", width: 32, height: 32, opacity: dim ? 0.5 : 1, display: "inline-block" }}>
      <svg width="32" height="32" viewBox="0 0 32 32" style={{ transform: "rotate(-90deg)" }}>
        <circle cx="16" cy="16" r={R} fill="none" stroke="rgba(255,255,255,0.18)" strokeWidth="3" />
        <circle cx="16" cy="16" r={R} fill="none" stroke={COLORS[level]} strokeWidth="3" strokeLinecap="round" strokeDasharray={C} strokeDashoffset={C * (1 - pct / 100)} />
      </svg>
      <span style={{ position: "absolute", inset: 0, display: "grid", placeItems: "center", fontSize: 9, fontWeight: 600 }}>{Math.round(pct)}%</span>
    </span>
  );
}
