import { projection } from "../lib/usage";
import type { UsageTier } from "../types/usage";

/** Straight-line burn since the window opened, dashed on to 100% / the reset. */
export default function BurnChart({ tier, now }: { tier: UsageTier; now: number }) {
  const p = projection(tier, now);
  if (!p) return null;
  const W = 300, H = 44;
  const x = (t: number) => ((t - p.start) / (p.end - p.start)) * W;
  const y = (pct: number) => H - (Math.min(pct, 100) / 100) * H;
  const endPct = p.outAt ? 100 : tier.percent + p.pace * (p.end - now);
  const endT = p.outAt ?? p.end;
  return (
    <svg data-testid="burn-chart" className="chart" preserveAspectRatio="none" viewBox={`0 0 ${W} ${H}`}>
      <line x1={0} y1={H} x2={x(now)} y2={y(tier.percent)} stroke="var(--accent, #10B981)" strokeWidth={2} />
      <line x1={x(now)} y1={y(tier.percent)} x2={x(endT)} y2={y(endPct)} stroke={p.outAt ? "#EF4444" : "#9CA3AF"} strokeWidth={1.5} strokeDasharray="4 3" />
    </svg>
  );
}
