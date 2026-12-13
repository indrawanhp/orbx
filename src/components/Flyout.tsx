import { useState } from "react";
import BurnChart from "./BurnChart";
import { formatClock, formatResetIn, formatWeekdayShort } from "../lib/format";
import { aheadOfPace, alertLevel, projection } from "../lib/usage";
import type { ProviderUsage, UsageTier } from "../types/usage";

const COLORS = { ok: "#22C55E", warn: "#F59E0B", critical: "#EF4444" };

function resetText(t: UsageTier, now: number): string | null {
  if (!t.resetsAt) return null;
  const ms = Date.parse(t.resetsAt) - now;
  if (ms < 24 * 3_600_000) return `resets in ${formatResetIn(t.resetsAt, now)}`;
  const at = Date.parse(t.resetsAt);
  return `resets ${formatWeekdayShort(at)} ${formatClock(at)}`;
}

function Row({ t, now }: { t: UsageTier; now: number }) {
  const p = projection(t, now);
  const reset = resetText(t, now);
  return (
    <div style={{ marginBottom: 10 }}>
      <div style={{ display: "flex", justifyContent: "space-between", fontSize: 13 }}>
        <span>{t.label}</span>
        <span>{`${Math.round(t.percent)}%`}</span>
      </div>
      <div style={{ height: 6, borderRadius: 3, background: "rgba(255,255,255,0.15)" }}>
        <div style={{ width: `${Math.min(100, t.percent)}%`, height: "100%", borderRadius: 3, background: COLORS[alertLevel(t.percent)] }} />
      </div>
      <div style={{ fontSize: 11, opacity: 0.75, display: "flex", gap: 8 }}>
        {reset && <span>{reset}</span>}
        {aheadOfPace(t, now) && <span style={{ color: "#F59E0B" }}>ahead of pace</span>}
        {p?.outAt && <span style={{ color: "#EF4444" }}>{`Runs out ~${formatClock(p.outAt)} before reset`}</span>}
      </div>
    </div>
  );
}

/** The tier the burn chart follows: the longest window. */
function chartTier(tiers: UsageTier[]): UsageTier | undefined {
  return tiers.filter((t) => t.windowSeconds && t.resetsAt).sort((a, b) => (b.windowSeconds ?? 0) - (a.windowSeconds ?? 0))[0];
}

export default function Flyout({ usage, now, onRefresh }: { usage: ProviderUsage; now: number; onRefresh: () => void | Promise<void> }) {
  const [pending, setPending] = useState(false);
  const refresh = async () => {
    setPending(true);
    try {
      await onRefresh();
    } finally {
      setPending(false);
    }
  };
  const ct = chartTier(usage.tiers);
  return (
    <div style={{ padding: 14, borderRadius: 14, background: "rgba(20,24,40,0.94)", color: "#fff", width: 320 }}>
      <div style={{ display: "flex", justifyContent: "space-between", marginBottom: 10 }}>
        <strong>Claude{usage.plan ? ` · ${usage.plan}` : ""}</strong>
        <button onClick={refresh} disabled={pending}>Refresh</button>
      </div>
      {usage.message && <div style={{ fontSize: 11, color: "#F59E0B", marginBottom: 8 }}>{usage.message}</div>}
      {usage.tiers.map((t) => <Row key={t.id} t={t} now={now} />)}
      {ct && <BurnChart tier={ct} now={now} />}
    </div>
  );
}
