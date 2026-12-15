import { formatPercent } from "../lib/format";
import { alertLevel, worstTier } from "../lib/usage";
import { ProviderIcon } from "./brand";
import type { ProviderId, ProviderUsage } from "../types/usage";

const VALUE_ACCENT: Record<string, string> = { claude: "#E8896A", codex: "#34D399", kiro: "#A78BFA" };
const SIGN_IN: Record<string, string> = { claude: "Claude Code", kiro: "Kiro", codex: "Codex" };
const LEVEL_COLOR = { warn: "#FFD25E", critical: "#EF4444" } as const;

function Chip({ u }: { u: ProviderUsage }) {
  const tip = [u.provider, u.message].filter(Boolean).join(": ");
  const worst = worstTier(u.tiers);
  const level = worst ? alertLevel(worst.percent) : "ok";
  const dim = u.status === "stale";
  let value: string, color = level === "ok" ? (VALUE_ACCENT[u.provider] ?? "#fff") : LEVEL_COLOR[level], label = worst?.label ?? "";
  if (u.status === "signed_out") ({ value, color, label } = { value: "Sign in", color: "#fff", label: SIGN_IN[u.provider] ?? "" });
  else if (!worst) ({ value, color, label } = { value: "!", color: "#EF4444", label: "No data" });
  else value = `${formatPercent(worst.percent)} %`;
  return (
    <span title={tip} data-level={level} data-dim={dim ? "true" : "false"} style={{ display: "inline-flex", alignItems: "center", gap: 8, opacity: dim ? 0.5 : 1 }}>
      <ProviderIcon provider={u.provider as ProviderId} />
      <span style={{ display: "flex", flexDirection: "column", alignItems: "flex-start", lineHeight: 1.1 }}>
        <span style={{ fontSize: 17, fontWeight: 600, color }}>{value}</span>
        <span style={{ fontSize: 11, color: "#8A8AA0" }}>{label}</span>
      </span>
    </span>
  );
}

export default function Widget({ usage, onOpen }: { usage: ProviderUsage[]; onOpen: () => void }) {
  return (
    <button className="widget panel" onClick={onOpen}>
      {usage.length === 0 ? <span style={{ fontSize: 12 }}>ORBX</span> : usage.map((u) => <Chip key={u.provider} u={u} />)}
    </button>
  );
}
