import { useId } from "react";
import type { ProviderId } from "../types/usage";

/** Provider identity: accent color + icon (Claude #D97757, Codex #E5E7EB, Kiro #8B5CF6). */
export const ACCENT: Record<ProviderId, string> = { claude: "#D97757", codex: "#E5E7EB", kiro: "#8B5CF6" };
const NAME: Record<ProviderId, string> = { claude: "Claude", codex: "Codex", kiro: "Kiro" };
export const providerName = (p: ProviderId) => NAME[p];

function Glyph({ provider }: { provider: ProviderId }) {
  if (provider === "claude")
    return (
      <g stroke="#fff" strokeLinecap="round" transform="translate(16 16)">
        {[0, 45, 90, 135].map((a) => <line key={a} x1="0" y1="-8" x2="0" y2="8" strokeWidth="2.4" transform={`rotate(${a})`} />)}
        {[22.5, 67.5, 112.5, 157.5].map((a) => <line key={a} x1="0" y1="-7" x2="0" y2="7" strokeWidth="1.6" transform={`rotate(${a})`} />)}
      </g>
    );
  if (provider === "codex")
    return <path d="M12 11 6.5 16 12 21 M20 11 25.5 16 20 21 M17.5 9.5 14.5 22.5" fill="none" stroke="#111827" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" />;
  return (
    <g fill="none" stroke="#fff" strokeWidth="2" strokeLinejoin="round" strokeLinecap="round">
      <path d="M16 7.5 25 12 16 16.5 7 12Z" fill="rgba(255,255,255,.9)" />
      <path d="M7 16.5 16 21 25 16.5" />
      <path d="M7 21 16 25.5 25 21" />
    </g>
  );
}

export function ProviderIcon({ provider, size = 30 }: { provider: ProviderId; size?: number }) {
  return (
    <svg role="img" aria-label={`${NAME[provider]} icon`} data-accent={ACCENT[provider]} className="app-icon" width={size} height={size} viewBox="0 0 32 32" style={{ flex: "none" }}>
      <rect width="32" height="32" rx="9" fill={ACCENT[provider]} />
      <rect x=".5" y=".5" width="31" height="31" rx="8.5" fill="none" stroke="rgba(255,255,255,.4)" />
      <Glyph provider={provider} />
    </svg>
  );
}

/** The ORBX mark: an orbit frame (orange / silver / violet) around a four-point star. */
export function Logo({ size = 28 }: { size?: number }) {
  const id = useId();
  return (
    <svg role="img" aria-label="ORBX" width={size} height={size} viewBox="0 0 256 256" style={{ flex: "none" }}>
      <defs>
        <linearGradient id={`${id}o`} x1="0" y1="0" x2="1" y2="1"><stop offset="0" stopColor="#FFB27A" /><stop offset="1" stopColor="#E8803F" /></linearGradient>
        <linearGradient id={`${id}s`} x1="0" y1="0" x2="1" y2="1"><stop offset="0" stopColor="#FFFFFF" /><stop offset="1" stopColor="#9CA3BC" /></linearGradient>
        <linearGradient id={`${id}p`} x1="1" y1="0" x2="0" y2="1"><stop offset="0" stopColor="#9B7BFF" /><stop offset="1" stopColor="#7240E8" /></linearGradient>
      </defs>
      <g fill="none" strokeWidth="38" strokeLinejoin="round" strokeLinecap="round">
        <path d="M149.7 209.1 L68.6 187.4 L46.9 106.3" stroke={`url(#${id}p)`} />
        <path d="M187.4 68.6 L209.1 149.7 L149.7 209.1" stroke={`url(#${id}s)`} />
        <path d="M46.9 106.3 L106.3 46.9 L187.4 68.6" stroke={`url(#${id}o)`} />
      </g>
      <path d="M128 98 Q132.5 123.5 158 128 Q132.5 132.5 128 158 Q123.5 132.5 98 128 Q123.5 123.5 128 98 Z" fill="#fff" />
    </svg>
  );
}
