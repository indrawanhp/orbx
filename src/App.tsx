import Widget from "./components/Widget";
import { useUsage } from "./lib/useUsage";

function WidgetView() {
  const usage = useUsage();
  return <Widget usage={usage} onOpen={() => {}} />;
}

export default function App() {
  const view = new URLSearchParams(window.location.search).get("window");
  if (view === "flyout") return <div>ORBX flyout</div>;
  return <WidgetView />;
}
