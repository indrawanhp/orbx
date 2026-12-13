import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import Flyout from "./components/Flyout";
import Widget from "./components/Widget";
import { refreshUsage } from "./lib/ipc";
import { useUsage } from "./lib/useUsage";

function WidgetView() {
  const usage = useUsage();
  return <Widget usage={usage} onOpen={() => void invoke("toggle_flyout").catch(() => {})} />;
}

function FlyoutView() {
  const usage = useUsage();
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    const id = setInterval(() => setNow(Date.now()), 30_000);
    return () => clearInterval(id);
  }, []);
  const claude = usage.find((u) => u.provider === "claude");
  const root = useRef<HTMLDivElement>(null);
  // Tell the shell how tall the card is so the window hugs it instead of leaving a gap.
  useEffect(() => {
    const el = root.current;
    if (!el || typeof ResizeObserver === "undefined") return;
    const report = () => void invoke("fit_flyout", { height: el.offsetHeight }).catch(() => {});
    const ro = new ResizeObserver(report);
    ro.observe(el);
    report();
    return () => ro.disconnect();
  }, []);
  return (
    <div ref={root} className="flyout-root">
      {claude ? (
        <Flyout usage={claude} now={now} onRefresh={async () => void (await refreshUsage("claude"))} />
      ) : (
        <div className="flyout-card glass">Loading usage…</div>
      )}
    </div>
  );
}

export default function App() {
  const view = new URLSearchParams(window.location.search).get("window");
  return view === "flyout" ? <FlyoutView /> : <WidgetView />;
}
