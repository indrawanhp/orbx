import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import Flyout from "./Flyout";
import type { ProviderUsage, UsageTier } from "../types/usage";

const H = 3600_000;
const T0 = Date.parse("2026-12-13T00:00:00Z");
const now = T0 + 2.5 * H; // halfway through a 5h window

const tier = (over: Partial<UsageTier> = {}): UsageTier => ({
  id: "session",
  label: "Session",
  percent: 40,
  resetsAt: new Date(T0 + 5 * H).toISOString(),
  windowSeconds: 5 * 3600,
  ...over,
});
const usage = (tiers: UsageTier[], plan: string | null = "max"): ProviderUsage => ({
  provider: "claude", status: "ok", plan, tiers, fetchedAt: null, message: null,
});

test("renders a row per tier with label, percent and reset countdown", () => {
  render(<Flyout usage={usage([tier({ resetsAt: new Date(now + 2 * H + 10 * 60_000).toISOString() })])} now={now} onRefresh={() => {}} />);
  expect(screen.getByText("Session")).toBeInTheDocument();
  expect(screen.getByText("40%")).toBeInTheDocument();
  expect(screen.getByText("resets in 2h 10m")).toBeInTheDocument();
});

test("resets 24h or more away show weekday and time instead of a countdown", () => {
  const resetsAt = new Date(now + 3 * 24 * H).toISOString();
  render(<Flyout usage={usage([tier({ id: "weekly", label: "Weekly", resetsAt, windowSeconds: 7 * 86400 })])} now={now} onRefresh={() => {}} />);
  const weekday = new Date(resetsAt).toLocaleDateString("en-US", { weekday: "short" });
  expect(screen.getByText(new RegExp(`^resets ${weekday} \\d{1,2}:\\d{2}`))).toBeInTheDocument();
});

test("shows when the tier runs out if it will before reset", () => {
  render(<Flyout usage={usage([tier({ percent: 60 })])} now={now} onRefresh={() => {}} />);
  expect(screen.getByText(/Runs out ~\d{1,2}:\d{2}/)).toBeInTheDocument();
});

test("shows an ahead-of-pace badge", () => {
  render(<Flyout usage={usage([tier({ percent: 70 })])} now={now} onRefresh={() => {}} />);
  expect(screen.getByText("ahead of pace")).toBeInTheDocument();
});

test("header shows the plan", () => {
  render(<Flyout usage={usage([tier()], "max")} now={now} onRefresh={() => {}} />);
  expect(screen.getByText(/max/i)).toBeInTheDocument();
});

test("refresh calls onRefresh and is disabled while pending", async () => {
  let done!: () => void;
  const onRefresh = vi.fn(() => new Promise<void>((r) => (done = r)));
  render(<Flyout usage={usage([tier()])} now={now} onRefresh={onRefresh} />);
  const btn = screen.getByRole("button", { name: /refresh/i });
  fireEvent.click(btn);
  expect(onRefresh).toHaveBeenCalledTimes(1);
  expect(btn).toBeDisabled();
  done();
  await waitFor(() => expect(btn).not.toBeDisabled());
});

test("a tier without a reset time has no reset text and no chart", () => {
  render(<Flyout usage={usage([tier({ resetsAt: null, windowSeconds: null })])} now={now} onRefresh={() => {}} />);
  expect(screen.queryByText(/resets/)).toBeNull();
  expect(screen.queryByTestId("burn-chart")).toBeNull();
});

test("a tier with a window shows the burn chart", () => {
  render(<Flyout usage={usage([tier()])} now={now} onRefresh={() => {}} />);
  expect(screen.getByTestId("burn-chart")).toBeInTheDocument();
});

test("shows a tier's detail text and a decimal percent for tiny usage", () => {
  render(<Flyout usage={usage([tier({ id: "credits", label: "Credits", percent: 0.18, detail: "3.6 / 2000 credits" })], "KIRO PRO+")} now={now} onRefresh={() => {}} />);
  expect(screen.getByText("3.6 / 2000 credits")).toBeInTheDocument();
  expect(screen.getByText("0.2%")).toBeInTheDocument();
});
