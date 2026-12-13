import { render, screen } from "@testing-library/react";
import { Logo, ProviderIcon } from "./brand";

test.each(["claude", "codex", "kiro"] as const)("%s icon has an accessible name and its accent color", (p) => {
  render(<ProviderIcon provider={p} />);
  const icon = screen.getByRole("img", { name: new RegExp(p, "i") });
  expect(icon).toBeInTheDocument();
  expect(icon.getAttribute("data-accent")).toBe({ claude: "#D97757", codex: "#E5E7EB", kiro: "#8B5CF6" }[p]);
});

test("logo mark is exposed as ORBX", () => {
  render(<Logo size={24} />);
  expect(screen.getByRole("img", { name: "ORBX" })).toBeInTheDocument();
});

test("two logos on one page do not share gradient ids", () => {
  const { container } = render(<><Logo /><Logo /></>);
  const ids = [...container.querySelectorAll("linearGradient")].map((g) => g.id);
  expect(new Set(ids).size).toBe(ids.length);
});
