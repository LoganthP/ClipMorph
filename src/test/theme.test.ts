import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { contrast } from "../lib/color";

const css = readFileSync("src/index.css", "utf8");
const vars = (selector: string) => {
  const at = css.indexOf(`${selector} {`);
  const body = css.slice(at, css.indexOf("}", at));
  return Object.fromEntries([...body.matchAll(/--([\w-]+):\s*(#[0-9a-f]{6})/gi)].map((m) => [m[1]!, m[2]!]));
};
const light = vars(":root");
const themes: Record<string, Record<string, string>> = { light, dark: { ...light, ...vars(':root[data-theme="dark"]') } };
for (const accent of ["coral", "sage", "forest"]) {
  themes[`light ${accent}`] = { ...themes.light!, ...vars(`:root[data-accent="${accent}"]`) };
  themes[`dark ${accent}`] = { ...themes.dark!, ...vars(`:root[data-accent="${accent}"]`), ...vars(`:root[data-accent="${accent}"][data-theme="dark"]`) };
}

describe("theme contrast (WCAG 2.2 AA)", () => {
  for (const [name, t] of Object.entries(themes))
    it(name, () => {
      const pairs: [string, string][] = [];
      for (const bg of ["sheet", "card", "well", "accent-soft"]) for (const fg of ["ink", "ink-2"]) pairs.push([fg, bg]);
      for (const bg of ["sheet", "card"]) for (const fg of ["ink-3", "accent", "coral"]) pairs.push([fg, bg]);
      for (const fg of ["code-key", "code-str", "code-num", "code-fn", "ink-3"]) pairs.push([fg, "well"]);
      pairs.push(["bar-ink", "bar"], ["bar-ink-2", "bar"], ["bar-ink-2", "bar-2"], ["on-fill", "accent-fill"], ["on-fill", "coral-fill"], ["ink", "coral-soft"], ["coral-fill", "bar"]);
      const bad = pairs.map(([fg, bg]) => [fg, bg, contrast(t[fg]!, t[bg]!)] as const).filter((p) => p[2] < 4.5);
      expect(bad).toEqual([]);
      expect(contrast(t["accent-fill"]!, t.sheet!)).toBeGreaterThan(name.startsWith("dark") ? 3 : 1.3);
    });
});
