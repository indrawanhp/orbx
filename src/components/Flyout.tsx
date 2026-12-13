import { useState } from "react";
import BurnChart from "./BurnChart";
import { Logo, ProviderIcon, providerName } from "./brand";
import { formatClock, formatResetIn, formatWeekdayShort } from "../lib/format";
import { aheadOfPace, alertLevel, projection } from "../lib/usage";
import type { ProviderUsage, UsageTier } from "../types/usage";

const FILL = {
  ok: ["linear-gradient(90deg,#8B5CF6,#E8803F)", "rgba(166,110,200,.6)"],
  warn: ["linear-gradient(90deg,#FFD25E,#FFB020)", "rgba(255,176,32,.65)"],
  critical: ["linear-gradient(90deg,#FF8A8A,#FF4D4D)", "rgba(255,77,77,.7)"],
} as const;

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
  const [bg, glow] = FILL[alertLevel(t.percent)];
  return (
    <div className="tier">
      <div className="tier-top">
        <span>{t.label}</span>
        <b>{`${Math.round(t.percent)}%`}</b>
      </div>
      <div className="track">
        <div className="fill" style={{ width: `${Math.min(100, t.percent)}%`, background: bg, ["--glow" as string]: glow }} />
      </div>
      <div className="tier-note">
        {reset && <span>{reset}</span>}
        {aheadOfPace(t, now) && <span className="warn">ahead of pace</span>}
        {p?.outAt && <span className="crit">{`Runs out ~${formatClock(p.outAt)} before reset`}</span>}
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
    <div className="flyout-card glass">
      <div className="flyout-head">
        <span className="brand">
          <Logo size={24} />
          <b>ORBX</b>
        </span>
        <button className="pill-btn" onClick={refresh} disabled={pending}>Refresh</button>
      </div>
      <div className="prov">
        <ProviderIcon provider={usage.provider} size={22} />
        <span>{providerName(usage.provider)}</span>
        {usage.plan && <small>{` · ${usage.plan}`}</small>}
      </div>
      {usage.message && <div className="flyout-msg">{usage.message}</div>}
      {usage.tiers.map((t) => <Row key={t.id} t={t} now={now} />)}
      {ct && <div className="chart-cap">{`${ct.label} pace`}</div>}
      {ct && <BurnChart tier={ct} now={now} />}
    </div>
  );
}
