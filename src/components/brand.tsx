import markUrl from "../assets/orbx-mark.svg";
import claudeUrl from "../assets/provider-claude.svg";
import codexUrl from "../assets/provider-codex.svg";
import kiroUrl from "../assets/provider-kiro.svg";
import type { ProviderId } from "../types/usage";

/** Provider identity: accent color + icon (Claude #D97757, Codex #E5E7EB, Kiro #8B5CF6). */
export const ACCENT: Record<ProviderId, string> = { claude: "#D97757", codex: "#E5E7EB", kiro: "#8B5CF6" };
const ICON: Record<ProviderId, string> = { claude: claudeUrl, codex: codexUrl, kiro: kiroUrl };
const NAME: Record<ProviderId, string> = { claude: "Claude", codex: "Codex", kiro: "Kiro" };
export const providerName = (p: ProviderId) => NAME[p];

export function ProviderIcon({ provider, size = 30 }: { provider: ProviderId; size?: number }) {
  return (
    <img role="img" aria-label={`${NAME[provider]} icon`} alt={`${NAME[provider]} icon`} data-accent={ACCENT[provider]} className="app-icon" src={ICON[provider]} width={size} height={size} draggable={false} style={{ flex: "none" }} />
  );
}

/** The ORBX mark (orbit frame around a four-point star), cut from the brand sheet. */
export function Logo({ size = 28 }: { size?: number }) {
  return <img role="img" alt="ORBX" aria-label="ORBX" src={markUrl} height={size} style={{ height: size, width: "auto", flex: "none" }} draggable={false} />;
}
