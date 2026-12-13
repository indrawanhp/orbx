// Builds orbx-icon.svg (app icon) and orbx-mark.svg (in-app mark): three liquid-glass orbs,
// one per provider (Claude, Codex, Kiro), orbiting a four-point star.
// Run: node design/logo/build-icon.mjs   (glyph paths come from design/logo/providers/*.svg)
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const paths = (file) => [...readFileSync(join(here, "providers", file), "utf8").matchAll(/<path[^>]*>/g)].map((m) => m[0].replace(/\/?>$/, "/>"));
const claude = paths("claude.svg")[0];
const codex = paths("codex.svg")[0].replace(/ clip-rule="evenodd"/, "");
const kiro = paths("kiro.svg").slice(1); // ghost + eyes, without the purple tile

const CX = 512, CY = 566, ORBIT = 215, R = 128;
const orbs = [
  { id: "cl", angle: -90, base: "#E58A62", light: "#FFC9A8", dark: "#B24E27", scale: 6.4, glyph: `<g fill="#fff">${claude.replace(/fill="[^"]*"/, "")}</g>` },
  { id: "cx", angle: 30, base: "#C9CEDF", light: "#FFFFFF", dark: "#7D84A6", scale: 5.8, glyph: `<g fill="#15152B">${codex.replace(/fill="[^"]*"/, "")}</g>` },
  { id: "ki", angle: 150, base: "#8B5CF6", light: "#C3A9FF", dark: "#4B22B8", scale: 8.2, glyph: kiro.join("") },
];

const orb = (o) => {
  const x = CX + ORBIT * Math.cos((o.angle * Math.PI) / 180), y = CY + ORBIT * Math.sin((o.angle * Math.PI) / 180);
  const s = o.scale, gx = x - 12 * s, gy = y - 12 * s;
  return `
  <g>
    <circle cx="${x}" cy="${y + 20}" r="${R - 8}" fill="${o.dark}" opacity=".55" filter="url(#blur22)"/>
    <circle cx="${x}" cy="${y}" r="${R}" fill="url(#${o.id}Body)"/>
    <g clip-path="url(#${o.id}Clip)">
      <ellipse cx="${x + 10}" cy="${y + R * 0.95}" rx="${R * 0.95}" ry="${R * 0.55}" fill="${o.light}" opacity=".55" filter="url(#blur14)"/>
      <ellipse cx="${x - 34}" cy="${y - R * 0.62}" rx="${R * 0.62}" ry="${R * 0.3}" fill="url(#hi)" transform="rotate(-24 ${x - 34} ${y - R * 0.62})"/>
      <circle cx="${x}" cy="${y}" r="${R - 9}" fill="none" stroke="#fff" stroke-opacity=".22" stroke-width="3"/>
    </g>
    <g transform="translate(${gx} ${gy}) scale(${s})" opacity=".97">${o.glyph}</g>
    <circle cx="${x}" cy="${y}" r="${R - 1.5}" fill="none" stroke="url(#rim)" stroke-width="3.5"/>
  </g>
  <clipPath id="${o.id}Clip"><circle cx="${x}" cy="${y}" r="${R}"/></clipPath>
  <radialGradient id="${o.id}Body" cx=".35" cy=".28" r=".95"><stop offset="0" stop-color="${o.light}" stop-opacity=".98"/><stop offset=".5" stop-color="${o.base}" stop-opacity=".92"/><stop offset="1" stop-color="${o.dark}"/></radialGradient>`;
};

const defs = `
  <defs>
    <linearGradient id="hi" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".85"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient>
    <linearGradient id="rim" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".95"/><stop offset=".45" stop-color="#fff" stop-opacity=".15"/><stop offset="1" stop-color="#fff" stop-opacity=".7"/></linearGradient>
    <radialGradient id="halo"><stop offset="0" stop-color="#A78BFA" stop-opacity=".55"/><stop offset="1" stop-color="#A78BFA" stop-opacity="0"/></radialGradient>
    <linearGradient id="starG" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#FFB38F"/><stop offset=".5" stop-color="#F4F2FF"/><stop offset="1" stop-color="#8B5CF6"/></linearGradient>
    <filter id="blur22" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="22"/></filter>
    <filter id="blur14" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="14"/></filter>
    <filter id="blur3" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="3"/></filter>
  </defs>`;

const star = `
  <circle cx="${CX}" cy="${CY}" r="78" fill="url(#halo)"/>
  <path d="M${CX} ${CY - 54} Q${CX + 8} ${CY - 8} ${CX + 54} ${CY} Q${CX + 8} ${CY + 8} ${CX} ${CY + 54} Q${CX - 8} ${CY + 8} ${CX - 54} ${CY} Q${CX - 8} ${CY - 8} ${CX} ${CY - 54}Z" fill="#A78BFA" filter="url(#blur3)" opacity=".9"/>
  <path d="M${CX} ${CY - 54} Q${CX + 8} ${CY - 8} ${CX + 54} ${CY} Q${CX + 8} ${CY + 8} ${CX} ${CY + 54} Q${CX - 8} ${CY + 8} ${CX - 54} ${CY} Q${CX - 8} ${CY - 8} ${CX} ${CY - 54}Z" fill="url(#starG)" stroke="#fff" stroke-opacity=".6" stroke-width="2"/>`;

const group = `
  <circle cx="${CX}" cy="${CY}" r="${ORBIT}" fill="none" stroke="#A78BFA" stroke-opacity=".75" stroke-width="4" stroke-dasharray="2 14" stroke-linecap="round"/>
  ${star}
  ${orbs.map(orb).join("")}`;

writeFileSync(join(here, "orbx-mark.svg"), `<svg xmlns="http://www.w3.org/2000/svg" viewBox="176 196 672 640" width="672" height="640">${defs}${group}\n</svg>\n`);

// Icon set source: the logo mark alone on a transparent canvas (no tile), scaled to fill the square.
writeFileSync(join(here, "orbx-icon.svg"), `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" width="1024" height="1024">
  ${defs}<g transform="translate(512 512) scale(1.5) translate(-512 -512)">${group}</g>
</svg>
`);

// Horizontal lockup: mark + wordmark + tagline.
writeFileSync(join(here, "orbx-logo.svg"), `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1500 640" width="1500" height="640">
  <defs><linearGradient id="wm" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#FFB38F"/><stop offset=".5" stop-color="#F4F2FF"/><stop offset="1" stop-color="#B79CFF"/></linearGradient></defs>
  <svg x="0" y="0" width="672" height="640" viewBox="176 196 672 640">${defs}${group}</svg>
  <text x="700" y="360" font-family="'Segoe UI Variable Display','Segoe UI',Arial,sans-serif" font-size="210" font-weight="700" letter-spacing="14" fill="url(#wm)">ORBX</text>
  <text x="708" y="440" font-family="'Segoe UI',Arial,sans-serif" font-size="36" letter-spacing="7" fill="#A9A6C8">ONE ORBIT. EVERY INTELLIGENCE.</text>
</svg>
`);
console.log("mark + icon + logo written");
