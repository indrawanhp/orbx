import { formatPercent } from "./format";

test("whole-ish percents are rounded", () => {
  expect(formatPercent(0)).toBe("0");
  expect(formatPercent(72.4)).toBe("72");
  expect(formatPercent(100)).toBe("100");
});

test("percents under 1 keep one decimal so small usage is visible", () => {
  expect(formatPercent(0.18)).toBe("0.2");
  expect(formatPercent(0.5)).toBe("0.5");
});

test("a tiny non-zero percent never shows as 0, and 0.96 does not show as 1.0", () => {
  expect(formatPercent(0.04)).toBe("<0.1");
  expect(formatPercent(0.96)).toBe("1");
});
