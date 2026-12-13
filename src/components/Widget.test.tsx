import { fireEvent, render, screen } from "@testing-library/react";
import Widget from "./Widget";
import type { ProviderUsage } from "../types/usage";

const claude = (over: Partial<ProviderUsage> = {}, percent = 42): ProviderUsage => ({
  provider: "claude",
  status: "ok",
  plan: "max",
  fetchedAt: "2026-12-13T10:00:00Z",
  message: null,
  tiers: [{ id: "session", label: "Session", percent, resetsAt: null, windowSeconds: null }],
  ...over,
});

const ring = (text: string) => screen.getByText(text).closest("[data-level]") as HTMLElement;

test("ok usage shows percent with ok level", () => {
  render(<Widget usage={[claude()]} onOpen={() => {}} />);
  expect(ring("42%").dataset.level).toBe("ok");
});

test("85% is warn and 96% is critical", () => {
  const { rerender } = render(<Widget usage={[claude({}, 85)]} onOpen={() => {}} />);
  expect(ring("85%").dataset.level).toBe("warn");
  rerender(<Widget usage={[claude({}, 96)]} onOpen={() => {}} />);
  expect(ring("96%").dataset.level).toBe("critical");
});

test("ring follows the worst tier", () => {
  const u = claude();
  u.tiers.push({ id: "weekly", label: "Weekly", percent: 88, resetsAt: null, windowSeconds: null });
  render(<Widget usage={[u]} onOpen={() => {}} />);
  expect(ring("88%").dataset.level).toBe("warn");
});

test("stale usage is dimmed and explains why in the tooltip", () => {
  render(<Widget usage={[claude({ status: "stale", message: "Couldn't refresh: down" })]} onOpen={() => {}} />);
  const r = ring("42%");
  expect(r.dataset.dim).toBe("true");
  expect(r.closest("[title]")?.getAttribute("title")).toContain("Couldn't refresh: down");
});

test("signed out shows a sign-in hint instead of a ring", () => {
  render(<Widget usage={[claude({ status: "signed_out", tiers: [], message: "Sign in to Claude Code" })]} onOpen={() => {}} />);
  expect(screen.getByText("Sign in")).toBeInTheDocument();
});

test("error with no tiers shows !", () => {
  render(<Widget usage={[claude({ status: "error", tiers: [] })]} onOpen={() => {}} />);
  expect(screen.getByText("!")).toBeInTheDocument();
});

test("clicking the widget calls onOpen", () => {
  const onOpen = vi.fn();
  render(<Widget usage={[claude()]} onOpen={onOpen} />);
  fireEvent.click(screen.getByRole("button"));
  expect(onOpen).toHaveBeenCalledTimes(1);
});
