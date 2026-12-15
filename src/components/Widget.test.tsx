import { fireEvent, render, screen } from "@testing-library/react";
import Widget from "./Widget";
import type { ProviderUsage } from "../types/usage";

const claude = (over: Partial<ProviderUsage> = {}, percent = 72): ProviderUsage => ({
  provider: "claude",
  status: "ok",
  plan: "max",
  fetchedAt: "2026-12-13T10:00:00Z",
  message: null,
  tiers: [{ id: "session", label: "Session", percent, resetsAt: null, windowSeconds: null }],
  ...over,
});

const chip = (text: string) => screen.getByText(text).closest("[data-level]") as HTMLElement;

test("shows the percent as '72 %' with the tier label under it", () => {
  render(<Widget usage={[claude()]} onOpen={() => {}} />);
  expect(chip("72 %").dataset.level).toBe("ok");
  expect(screen.getByText("Session")).toBeInTheDocument();
});

test("85% is warn and 96% is critical", () => {
  const { rerender } = render(<Widget usage={[claude({}, 85)]} onOpen={() => {}} />);
  expect(chip("85 %").dataset.level).toBe("warn");
  rerender(<Widget usage={[claude({}, 96)]} onOpen={() => {}} />);
  expect(chip("96 %").dataset.level).toBe("critical");
});

test("shows the worst tier and its label", () => {
  const u = claude();
  u.tiers.push({ id: "weekly", label: "Weekly", percent: 88, resetsAt: null, windowSeconds: null });
  render(<Widget usage={[u]} onOpen={() => {}} />);
  expect(chip("88 %").dataset.level).toBe("warn");
  expect(screen.getByText("Weekly")).toBeInTheDocument();
});

test("stale usage is dimmed and explains why in the tooltip", () => {
  render(<Widget usage={[claude({ status: "stale", message: "Couldn't refresh: down" })]} onOpen={() => {}} />);
  const c = chip("72 %");
  expect(c.dataset.dim).toBe("true");
  expect(c.closest("[title]")?.getAttribute("title")).toContain("Couldn't refresh: down");
});

test("signed out shows a sign-in hint instead of a percent", () => {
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

test("signed-out chip names the provider to sign in to", () => {
  const { rerender } = render(<Widget usage={[claude({ provider: "kiro", status: "signed_out", tiers: [], message: "Sign in to Kiro" })]} onOpen={() => {}} />);
  expect(screen.getByText("Sign in")).toBeInTheDocument();
  expect(screen.getByText("Kiro")).toBeInTheDocument();
  rerender(<Widget usage={[claude({ status: "signed_out", tiers: [] })]} onOpen={() => {}} />);
  expect(screen.getByText("Claude Code")).toBeInTheDocument();
});

test("tiny usage shows a decimal instead of 0 %", () => {
  render(<Widget usage={[claude({}, 0.18)]} onOpen={() => {}} />);
  expect(screen.getByText("0.2 %")).toBeInTheDocument();
});
