import { fireEvent, render, screen } from "@testing-library/react";
import FlyoutPager from "./FlyoutPager";
import type { ProviderId, ProviderUsage } from "../types/usage";

const u = (provider: ProviderId, percent = 10): ProviderUsage => ({
  provider,
  status: "ok",
  plan: null,
  fetchedAt: null,
  message: null,
  tiers: [{ id: "t", label: provider === "kiro" ? "Credits" : "Session", percent, resetsAt: null, windowSeconds: null }],
});
const NOW = Date.parse("2026-12-15T00:00:00Z");
const three = [u("claude"), u("kiro"), u("codex")];
const shown = () => (screen.queryByText("Session") ? "claude" : screen.queryByText("Credits") ? "kiro" : "other");

test("shows only the first provider and a button per provider", () => {
  render(<FlyoutPager usage={[u("claude"), u("kiro")]} now={NOW} onRefresh={() => {}} />);
  expect(screen.getByText("Session")).toBeInTheDocument();
  expect(screen.queryByText("Credits")).toBeNull();
  expect(screen.getByRole("button", { name: "Claude" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Kiro" })).toBeInTheDocument();
});

test("clicking a provider button switches to it", () => {
  render(<FlyoutPager usage={[u("claude"), u("kiro")]} now={NOW} onRefresh={() => {}} />);
  fireEvent.click(screen.getByRole("button", { name: "Kiro" }));
  expect(shown()).toBe("kiro");
});

test("arrow keys move forward and back and stop at the ends", () => {
  render(<FlyoutPager usage={[u("claude"), u("kiro")]} now={NOW} onRefresh={() => {}} />);
  fireEvent.keyDown(window, { key: "ArrowLeft" });
  expect(shown()).toBe("claude");
  fireEvent.keyDown(window, { key: "ArrowRight" });
  expect(shown()).toBe("kiro");
  fireEvent.keyDown(window, { key: "ArrowRight" });
  expect(shown()).toBe("kiro");
  fireEvent.keyDown(window, { key: "ArrowLeft" });
  expect(shown()).toBe("claude");
});

test("a wheel flick moves one page, not several", () => {
  render(<FlyoutPager usage={three} now={NOW} onRefresh={() => {}} />);
  const root = screen.getByTestId("flyout-pager");
  fireEvent.wheel(root, { deltaY: 100 });
  fireEvent.wheel(root, { deltaY: 100 }); // same flick, ignored
  expect(shown()).toBe("kiro");
});

test("a tiny wheel movement is ignored", () => {
  render(<FlyoutPager usage={three} now={NOW} onRefresh={() => {}} />);
  fireEvent.wheel(screen.getByTestId("flyout-pager"), { deltaY: 5 });
  expect(shown()).toBe("claude");
});

test("keeps the selected provider when new data arrives", () => {
  const { rerender } = render(<FlyoutPager usage={three} now={NOW} onRefresh={() => {}} />);
  fireEvent.click(screen.getByRole("button", { name: "Kiro" }));
  rerender(<FlyoutPager usage={[u("claude", 50), u("kiro", 20), u("codex")]} now={NOW} onRefresh={() => {}} />);
  expect(shown()).toBe("kiro");
});

test("falls back to the first provider when the selected one disappears", () => {
  const { rerender } = render(<FlyoutPager usage={three} now={NOW} onRefresh={() => {}} />);
  fireEvent.click(screen.getByRole("button", { name: "Kiro" }));
  rerender(<FlyoutPager usage={[u("claude")]} now={NOW} onRefresh={() => {}} />);
  expect(shown()).toBe("claude");
});

test("Refresh asks for the visible provider", () => {
  const onRefresh = vi.fn();
  render(<FlyoutPager usage={[u("claude"), u("kiro")]} now={NOW} onRefresh={onRefresh} />);
  fireEvent.click(screen.getByRole("button", { name: "Kiro" }));
  fireEvent.click(screen.getByRole("button", { name: "Refresh" }));
  expect(onRefresh).toHaveBeenCalledWith("kiro");
});

test("hides the switcher with one provider", () => {
  render(<FlyoutPager usage={[u("claude")]} now={NOW} onRefresh={() => {}} />);
  expect(screen.queryByRole("button", { name: "Claude" })).toBeNull();
});

test("shows the loading card when there is no data yet", () => {
  render(<FlyoutPager usage={[]} now={NOW} onRefresh={() => {}} />);
  expect(screen.getByText("Loading usage…")).toBeInTheDocument();
});

test("a horizontal swipe changes page; a tiny drag does not", () => {
  render(<FlyoutPager usage={three} now={NOW} onRefresh={() => {}} />);
  const root = screen.getByTestId("flyout-pager");
  fireEvent.pointerDown(root, { clientX: 200 });
  fireEvent.pointerUp(root, { clientX: 190 });
  expect(shown()).toBe("claude");
  fireEvent.pointerDown(root, { clientX: 200 });
  fireEvent.pointerUp(root, { clientX: 100 });
  expect(shown()).toBe("kiro");
  fireEvent.pointerDown(root, { clientX: 100 });
  fireEvent.pointerUp(root, { clientX: 200 });
  expect(shown()).toBe("claude");
});
