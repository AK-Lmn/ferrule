import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";

// Reads both palettes straight from index.css and checks every text and fill pairing the
// components use, so a token change that breaks contrast in either theme fails here.

function block(start) {
  const at = css.indexOf(start);
  if (at < 0) return {};
  const body = css.slice(at, css.indexOf("}", at));
  const out = {};
  for (const m of body.matchAll(/--color-([a-z-]+):\s*(#[0-9a-f]{6})\s*;/gi)) out[m[1]] = m[2].toLowerCase();
  return out;
}

const css = readFileSync(new URL("../index.css", import.meta.url), "utf8");

const light = block("@theme {");
const dark = { ...light, ...block('[data-theme="dark"] {') };

function luminance(hex) {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(a, b) {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

const FAMILY = ["cc", "cx", "oc", "ag", "sh", "other"];

/** @type {Array<[string, string, number]>} [foreground, background, minimum] */
const TEXT = [
  ["ink", "ground", 7],
  ["ink", "raised", 7],
  ["dim", "ground", 4.5],
  ["dim", "raised", 4.5],
  ["problem", "ground", 4.5],
  ["problem", "raised", 4.5],
  ["problem", "problem-soft", 4.5],
  ["ink", "problem-soft", 7],
  ["raised", "ink", 7], // primary button
  ["raised", "ink-hover", 4.5],
  ["raised", "problem", 4.5], // danger button
  ["el-oc", "ground", 4.5], // the "on" status word
  ["el-oc", "raised", 4.5],
  ["on-pa", "el-pa", 4.5],
  // Head symbols are 24px semibold, large text.
  ...FAMILY.map((f) => ["on-el", `el-${f}`, 3]),
];

describe.each([
  ["light", light],
  ["dark", dark],
])("the %s palette", (_name, palette) => {
  it.each(TEXT)("%s on %s reaches %s:1", (fg, bg, min) => {
    expect(palette[fg], `--color-${fg}`).toBeDefined();
    expect(palette[bg], `--color-${bg}`).toBeDefined();
    expect(contrast(palette[fg], palette[bg])).toBeGreaterThanOrEqual(min);
  });
});

describe("the dark palette", () => {
  it("defines every token the light one does except the fixed text-on-fill colours", () => {
    const own = block('[data-theme="dark"] {');
    const expected = Object.keys(light).filter((k) => !k.startsWith("on-"));
    expect(Object.keys(own).sort()).toEqual(expected.sort());
  });

  it("is dark: the ground is darker than the ink", () => {
    expect(luminance(dark.ground)).toBeLessThan(luminance(dark.ink));
    expect(luminance(dark.ground)).toBeLessThan(0.03);
  });

  // In the light palette Paseo Yellow is a fill only (the Paseo Rule). On the dark ground every
  // family fill has to stand out as a shape.
  it.each([...FAMILY, "pa"])("el-%s stands out from the ground and an open row at 3:1", (f) => {
    expect(contrast(dark[`el-${f}`], dark.ground)).toBeGreaterThanOrEqual(3);
    expect(contrast(dark[`el-${f}`], dark.raised)).toBeGreaterThanOrEqual(3);
  });

  it("raises things by lightening them, so raised is lighter than the ground", () => {
    expect(luminance(dark.raised)).toBeGreaterThan(luminance(dark.ground));
  });
});
