import { useEffect, useState } from "react";
import { getUsage, onUsageUpdate } from "./ipc";
import type { ProviderUsage } from "../types/usage";

export function useUsage(): ProviderUsage[] {
  const [map, setMap] = useState<Record<string, ProviderUsage>>({});
  useEffect(() => {
    let off: (() => void) | undefined;
    let dead = false;
    getUsage().then((list) => !dead && setMap((m) => ({ ...Object.fromEntries(list.map((u) => [u.provider, u])), ...m }))).catch(() => {});
    onUsageUpdate((u) => setMap((m) => ({ ...m, [u.provider]: u }))).then((f) => (dead ? f() : (off = f))).catch(() => {});
    return () => {
      dead = true;
      off?.();
    };
  }, []);
  return Object.values(map);
}
