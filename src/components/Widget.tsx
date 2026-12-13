import { alertLevel, worstTier, type AlertLevel } from "../lib/usage";
import type { ProviderUsage } from "../types/usage";

const BRAND = "#D97757";
const VALUE_COLOR: Record<AlertLevel, string> = { ok: BRAND, warn: "#FACC15", critical: "#EF4444" };

/** Claude-style sunburst on an orange rounded square. */
function ClaudeIcon() {
  return (
    <svg width="28" height="28" viewBox="0 0 28 28" aria-hidden="true" style={{ flex: "none" }}>
      <rect width="28" height="28" rx="7" fill={BRAND} />
      <g stroke="#fff" strokeWidth="2.2" strokeLinecap="round" transform="translate(14 14)">
        {[0, 45, 90, 135].map((a) => (
          <line key={a} x1="0" y1="-7" x2="0" y2="7" transform={`rotate(${a})`} />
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
        <span style={{ fontSize: 11, color: "#9CA3AF" }}>{label}</span>
      </span>
    </span>
  );
}

export default function Widget({ usage, onOpen }: { usage: ProviderUsage[]; onOpen: () => void }) {
  return (
    <button
      onClick={onOpen}
      style={{ display: "flex", alignItems: "center", justifyContent: "center", gap: 12, width: "100%", height: "100%", padding: "0 10px", border: "1px solid rgba(255,255,255,0.06)", borderRadius: 12, background: "rgba(24,24,27,0.92)", color: "#fff", cursor: "pointer", fontFamily: "inherit" }}
    >
      {usage.length === 0 ? <span style={{ fontSize: 12 }}>ORBX</span> : usage.map((u) => <Chip key={u.provider} u={u} />)}
    </button>
  );
}
