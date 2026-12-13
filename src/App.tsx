export default function App() {
  const view = new URLSearchParams(window.location.search).get("window");
  if (view === "flyout") return <div>ORBX flyout</div>;
  return <div>ORBX</div>;
}
