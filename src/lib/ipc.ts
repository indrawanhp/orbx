import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { ProviderId, ProviderUsage } from "../types/usage";

export const getUsage = () => invoke<ProviderUsage[]>("get_usage");
export const refreshUsage = (provider: ProviderId) => invoke<ProviderUsage>("refresh_usage", { provider });

/** Subscribe to poller updates; resolves to the unsubscribe function. */
export const onUsageUpdate = (cb: (u: ProviderUsage) => void) => listen<ProviderUsage>("usage-update", (e) => cb(e.payload));
