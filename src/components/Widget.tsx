import { alertLevel, worstTier, type AlertLevel } from "../lib/usage";
import type { ProviderUsage } from "../types/usage";

const BRAND = "#FF9F7A";
const VALUE_COLOR: Record<AlertLevel, string> = { ok: BRAND, warn: "#FFD25E", critical: "#EF4444" };

/** Claude-style sunburst on an orange rounded square. */
function ClaudeIcon() {
  return (
    <svg className="app-icon" width="30" height="30" viewBox="0 0 30 30" aria-hidden="true">
      <defs>
        <linearGradient id="orbx-icon" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#F4916C" />
          <stop offset="1" stopColor="#C8603C" />
        </linearGradient>
      </defs>
      <rect width="30" height="30" rx="8" fill="url(#orbx-icon)" />
      <rect x="0.5" y="0.5" width="29" height="29" rx="7.5" fill="none" stroke="rgba(255,255,255,.45)" />
      <g stroke="#fff" strokeWidth="2.3" strokeLinecap="round" transform="translate(15 15)">
        {[0, 45, 90, 135].map((a) => (
          <line key={a} x1="0" y1="-7.5" x2="0" y2="7.5" transform={`rotate(${a})`} />
        ))}
      </g>
    </svg>
  );
}

function Chip({ u }: { u: ProviderUsage }) {
  const tip = [u.provider, u.message].filter(Boolean).join(": ");
  const worst = worstTier(u.tiers);
  const level = worst ? alertLevel(worst.percent) : "ok";
  const dim = u.status === "stale";
  let value: string, color = VALUE_COLOR[level], label = worst?.label ?? "";
  if (u.status === "signed_out") ({ value, color, label } = { value: "Sign in", color: "#fff", label: "Claude Code" });
  else if (!worst) ({ value, color, label } = { value: "!", color: "#EF4444", label: "No data" });
  else value = `${Math.round(worst.percent)} %`;
  return (
    <span title={tip} data-level={level} data-dim={dim ? "true" : "false"} style={{ display: "inline-flex", alignItems: "center", gap: 8, opacity: dim ? 0.5 : 1 }}>
      <ClaudeIcon />
      <span style={{ display: "flex", flexDirection: "column", alignItems: "flex-start", lineHeight: 1.1 }}>
        <span style={{ fontSize: 17, fontWeight: 600, color }}>{value}</span>
        <span style={{ fontSize: 11, color: "rgba(255,255,255,.62)" }}>{label}</span>
      </span>
    </span>
  );
}

export default function Widget({ usage, onOpen }: { usage: ProviderUsage[]; onOpen: () => void }) {
  return (
    <button className="widget glass" onClick={onOpen}>
      {usage.length === 0 ? <span style={{ fontSize: 12 }}>ORBX</span> : usage.map((u) => <Chip key={u.provider} u={u} />)}
    </button>
  );
}
