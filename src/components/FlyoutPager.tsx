import { useEffect, useRef, useState } from "react";
import type { PointerEvent, WheelEvent } from "react";
import Flyout from "./Flyout";
import { ProviderIcon, providerName } from "./brand";
import type { ProviderId, ProviderUsage } from "../types/usage";

const WHEEL_MIN = 30;
const WHEEL_COOLDOWN_MS = 250;
const SWIPE_MIN = 40;

/** One provider card at a time; slide between them by dot, wheel/scroll, arrow keys or swipe. */
export default function FlyoutPager({ usage, now, onRefresh }: { usage: ProviderUsage[]; now: number; onRefresh: (provider: ProviderId) => void | Promise<void> }) {
  const [selected, setSelected] = useState<ProviderId | null>(null);
  const [dir, setDir] = useState<1 | -1>(1);
  const lastWheel = useRef(0);
  const swipeFrom = useRef<number | null>(null);

  // The selection is kept by id so a poll update never resets the page; a vanished provider falls back to the first.
  const found = usage.findIndex((u) => u.provider === selected);
  const index = found >= 0 ? found : 0;
  const current = usage[index];

  const go = (to: number) => {
    const target = Math.max(0, Math.min(usage.length - 1, to));
    if (target === index || !usage[target]) return;
    setDir(target > index ? 1 : -1);
    setSelected(usage[target].provider);
  };

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "ArrowRight") go(index + 1);
      else if (e.key === "ArrowLeft") go(index - 1);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  if (!current) return <div className="flyout-card glass">Loading usage…</div>;

  const onWheel = (e: WheelEvent) => {
    const d = Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.deltaY;
    if (Math.abs(d) < WHEEL_MIN) return;
    const t = Date.now();
    const settled = t - lastWheel.current >= WHEEL_COOLDOWN_MS;
    lastWheel.current = t; // a trackpad flick keeps firing: every event extends the cooldown
    if (settled) go(index + (d > 0 ? 1 : -1));
  };
  const onPointerUp = (e: PointerEvent) => {
    const from = swipeFrom.current;
    swipeFrom.current = null;
    if (from !== null && Math.abs(e.clientX - from) > SWIPE_MIN) go(index + (e.clientX < from ? 1 : -1));
  };

  return (
    <div data-testid="flyout-pager" onWheel={onWheel} onPointerDown={(e) => (swipeFrom.current = e.clientX)} onPointerUp={onPointerUp}>
      <div key={current.provider} className={`pager-page ${dir > 0 ? "from-right" : "from-left"}`}>
        <Flyout usage={current} now={now} onRefresh={() => onRefresh(current.provider)} />
      </div>
      {usage.length > 1 && (
        <div className="pager-dots">
          {usage.map((u, i) => (
            <button key={u.provider} className="pager-dot" aria-label={providerName(u.provider)} aria-current={i === index} onClick={() => go(i)}>
              <ProviderIcon provider={u.provider} size={16} />
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
