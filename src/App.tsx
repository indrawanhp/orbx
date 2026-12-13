import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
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
  if (!claude) return <div style={{ padding: 14 }}>Loading usage…</div>;
  return <Flyout usage={claude} now={now} onRefresh={async () => void (await refreshUsage("claude"))} />;
}

export default function App() {
  const view = new URLSearchParams(window.location.search).get("window");
  return view === "flyout" ? <FlyoutView /> : <WidgetView />;
}
