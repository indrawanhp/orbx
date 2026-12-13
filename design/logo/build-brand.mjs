// Builds the ORBX pixel-art brand assets (mark, app icon, lockups, provider tiles).
// Run: node design/logo/build-brand.mjs   (provider glyph paths come from design/logo/providers/*.svg)
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const assets = join(here, "..", "..", "src", "assets");
const C = { claude: "#D97757", codex: "#10B981", kiro: "#8B5CF6", ink: "#F4F4F8", dark: "#111118" };

// ---- pixel mark: 15x15 cells (coarse on purpose: big, legible pixels) ---------------------------------------------------------
const N = 15, MID = 7; // cell grid, center cell
const NODES = [{ angle: -90, color: C.claude }, { angle: 150, color: C.codex }, { angle: 30, color: C.kiro }]; // top, bottom-left, bottom-right
const ring = [], nodes = [], star = [];
const RING = ["...#####...", "..##...##..", ".##.....##.", ".#.......#.", "#.........#", "#.........#", "#.........#", ".#.......#.", ".##.....##.", "..##...##..", "...#####..."];
RING.forEach((row, j) => [...row].forEach((c, i) => {
  if (c !== "#") return;
  const x = i + 2, y = j + 2, a = (Math.atan2(y - MID, x - MID) * 180) / Math.PI;
  if (!NODES.some((n) => Math.abs(((a - n.angle + 540) % 360) - 180) < 21)) ring.push([x, y]);
}));
for (const n of NODES) {
  const cx = MID + .5 + 6 * Math.cos((n.angle * Math.PI) / 180), cy = MID + .5 + 6 * Math.sin((n.angle * Math.PI) / 180);
  nodes.push({ x: Math.round(cx - 1.5), y: Math.round(cy - 1.5), color: n.color });
}
const STAR = ["..#..", ".###.", "#####", ".###.", "..#.."];
STAR.forEach((row, j) => [...row].forEach((c, i) => c === "#" && star.push([MID - 2 + i, MID - 2 + j])));

const rect = (x, y, w, h, fill) => `<rect x="${x}" y="${y}" width="${w}" height="${h}" fill="${fill}"/>`;
// Nodes are 3x3 cells with clipped corners, so they read as soft pixels rather than boxes.
const octagon = (x, y, w, fill) => { const c = w * 0.2; return `<path d="M${x + c} ${y}H${x + w - c}L${x + w} ${y + c}V${y + w - c}L${x + w - c} ${y + w}H${x + c}L${x} ${y + w - c}V${y + c}Z" fill="${fill}"/>`; };
const mark = (ink, ox = 0, oy = 0, s = 1) => {
  const cell = (x, y, f) => rect(ox + x * s, oy + y * s, s + 0.02, s + 0.02, f);
  return [...ring, ...star].map(([x, y]) => cell(x, y, ink)).join("") + nodes.map((n) => octagon(ox + n.x * s, oy + n.y * s, 3 * s, n.color)).join("");
};
const svg = (w, h, body, vb = `0 0 ${w} ${h}`) => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${vb}" width="${w}" height="${h}" shape-rendering="crispEdges">${body}</svg>\n`;

// ---- pixel wordmark ------------------------------------------------------------------
const LETTERS = {
  O: ["#######", "#######", "##...##", "##...##", "##...##", "##...##", "##...##", "#######", "#######"],
  R: ["######.", "#######", "##...##", "##...##", "#######", "######.", "##..##.", "##...##", "##...##"],
  B: ["######.", "#######", "##...##", "##...##", "######.", "######.", "##...##", "#######", "######."],
  X: ["##...##", "##...##", ".##.##.", "..###..", "..###..", "..###..", ".##.##.", "##...##", "##...##"],
};
const word = (text, ox, oy, u, fill) => [...text].map((ch, k) => LETTERS[ch].map((row, j) => [...row].map((c, i) => (c === "#" ? rect(ox + (k * 9 + i) * u, oy + j * u, u + 0.02, u + 0.02, fill) : "")).join("")).join("")).join("");

// ---- outputs -------------------------------------------------------------------------
const markSvg = svg(N, N, mark(C.ink));
writeFileSync(join(here, "orbx-mark.svg"), markSvg);
writeFileSync(join(assets, "orbx-mark.svg"), markSvg);

const S = 46, off = (1024 - N * S) / 2;
writeFileSync(join(here, "orbx-icon.svg"), svg(1024, 1024, `<rect x="48" y="48" width="928" height="928" rx="216" fill="#111118" stroke="#2B2B38" stroke-width="10"/>` + mark(C.ink, off, off, S)));

const lockup = (ink, bg) => {
  const u = 24, W = 1560, H = 470;
  return svg(W, H, (bg ? rect(0, 0, W, H, bg) : "") + mark(ink, 70, 70, 18.7) + rect(400, 70, 5, 281, ink === C.ink ? "#3A3A48" : "#BDBDC9") + word("ORBX", 470, 70, u, ink)
    + `<text x="474" y="420" font-family="'JetBrains Mono','Cascadia Mono',Consolas,monospace" font-size="38" letter-spacing="14" fill="${ink === C.ink ? "#8A8AA0" : "#55556A"}" shape-rendering="auto">UNIVERSAL AI USAGE MONITOR</text>`);
};
writeFileSync(join(here, "orbx-logo.svg"), lockup(C.ink));
writeFileSync(join(here, "orbx-logo-light.svg"), lockup(C.dark, C.ink));

// provider tiles: accent rounded square + original glyph in white (glyph paths from lobe-icons, MIT)
const paths = (f) => [...readFileSync(join(here, "providers", f), "utf8").matchAll(/<path[^>]*>/g)].map((m) => m[0].replace(/\/?>$/, "/>").replace(/ ?fill="[^"]*"/, "").replace(/ clip-rule="evenodd"/, ""));
const tile = (color, glyph, k) => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48" width="48" height="48"><rect width="48" height="48" rx="11" fill="${color}"/><g transform="translate(${24 - 12 * k} ${24 - 12 * k}) scale(${k})" fill="#fff">${glyph}</g></svg>\n`;
writeFileSync(join(assets, "provider-claude.svg"), tile(C.claude, paths("claude.svg")[0], 1.45));
writeFileSync(join(assets, "provider-codex.svg"), tile(C.codex, paths("codex.svg")[0], 1.45));
writeFileSync(join(assets, "provider-kiro.svg"), tile(C.kiro, paths("kiro.svg").slice(1).join(""), 1.45));
console.log("brand assets written");
