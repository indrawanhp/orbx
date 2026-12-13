import UsageRing from "./UsageRing";
import { alertLevel, worstTier } from "../lib/usage";
import type { ProviderUsage } from "../types/usage";

function Entry({ u }: { u: ProviderUsage }) {
  const tip = [u.provider, u.message].filter(Boolean).join(": ");
  const worst = worstTier(u.tiers);
  let body;
  if (u.status === "signed_out") body = <span style={{ fontSize: 11 }}>Sign in</span>;
  else if (!worst) body = <span style={{ fontSize: 16, fontWeight: 700 }}>!</span>;
  else body = <UsageRing percent={worst.percent} level={alertLevel(worst.percent)} dim={u.status === "stale"} />;
  return (
    <span title={tip} style={{ display: "inline-flex", alignItems: "center" }}>
      {body}
    </span>
  );
}

export default function Widget({ usage, onOpen }: { usage: ProviderUsage[]; onOpen: () => void }) {
  return (
    <button
      onClick={onOpen}
      style={{ display: "flex", alignItems: "center", gap: 8, height: 40, padding: "0 10px", border: 0, borderRadius: 20, background: "rgba(20,24,40,0.82)", color: "#fff", cursor: "pointer" }}
    >
      {usage.length === 0 ? <span style={{ fontSize: 11 }}>ORBX</span> : usage.map((u) => <Entry key={u.provider} u={u} />)}
    </button>
  );
}
