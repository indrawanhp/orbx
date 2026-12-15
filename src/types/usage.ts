export type ProviderId = "claude" | "kiro" | "codex";
export type ProviderStatus = "ok" | "stale" | "error" | "signed_out";

export interface UsageTier {
  id: string;
  label: string;
  percent: number;
  resetsAt: string | null;
  windowSeconds: number | null;
  detail?: string | null;
}

export interface ProviderUsage {
  provider: ProviderId;
  status: ProviderStatus;
  tiers: UsageTier[];
  plan: string | null;
  fetchedAt: string | null;
  message: string | null;
}
