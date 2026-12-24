/** Small colour maths for live UI feedback. Searching and similarity happen in the engine. */
export type RGB = [number, number, number];

export const toRgb = (hex: string): RGB => {
  const n = parseInt(hex.slice(1), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
};
export const toHex = (c: RGB) => "#" + c.map((v) => Math.round(Math.min(255, Math.max(0, v))).toString(16).padStart(2, "0")).join("").toUpperCase();

export function luminance(hex: string): number {
  const [r, g, b] = toRgb(hex).map((v) => {
    const c = v / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  }) as RGB;
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** WCAG 2.2 contrast ratio. */
export function contrast(a: string, b: string): number {
  const [x, y] = [luminance(a), luminance(b)].sort((p, q) => q - p) as [number, number];
  return (x + 0.05) / (y + 0.05);
}

export const readableOn = (hex: string) => (contrast(hex, "#14211B") >= contrast(hex, "#FFFFFF") ? "#14211B" : "#FFFFFF");

export function toHsl(hex: string): RGB {
  const [r, g, b] = toRgb(hex).map((v) => v / 255) as RGB;
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const l = (max + min) / 2;
  const d = max - min;
  if (!d) return [0, 0, l];
  const s = d / (1 - Math.abs(2 * l - 1));
  const h = max === r ? ((g - b) / d + 6) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return [h * 60, s, l];
}

export function fromHsl(h: number, s: number, l: number): string {
  const f = (n: number) => {
    const k = (n + (((h % 360) + 360) % 360) / 30) % 12;
    return 255 * (l - s * Math.min(l, 1 - l) * Math.max(-1, Math.min(k - 3, 9 - k, 1)));
  };
  return toHex([f(0), f(8), f(4)]);
}

export type Harmony = "shades" | "neighbours" | "opposite" | "triad";

export function harmony(hex: string, kind: Harmony): string[] {
  const [h, s, l] = toHsl(hex);
  switch (kind) {
    case "shades":
      return [0.92, 0.78, 0.62, 0.46, 0.3, 0.17].map((v) => fromHsl(h, s, v));
    case "neighbours":
      return [-50, -25, 0, 25, 50].map((d) => fromHsl(h + d, s, l));
    case "opposite":
      return [hex, fromHsl(h, s * 0.6, Math.min(0.92, l + 0.25)), fromHsl(h + 180, s, l), fromHsl(h + 180, s * 0.6, Math.min(0.92, l + 0.25))];
    case "triad":
      return [hex, fromHsl(h + 120, s, l), fromHsl(h + 240, s, l)];
  }
}

export const cssVariables = (colors: string[]) => `:root {\n${colors.map((c, i) => `  --palette-${i + 1}: ${c};`).join("\n")}\n}`;
