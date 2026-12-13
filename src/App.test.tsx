import { render, screen } from "@testing-library/react";
import App from "./App";

function setSearch(search: string) {
  window.history.replaceState({}, "", "/" + search);
}

test("renders widget view for ?window=widget", () => {
  setSearch("?window=widget");
  render(<App />);
  expect(screen.getByText("ORBX")).toBeInTheDocument();
});

test("renders flyout view for ?window=flyout", () => {
  setSearch("?window=flyout");
  render(<App />);
  expect(screen.getByText("Loading usage…")).toBeInTheDocument();
});
