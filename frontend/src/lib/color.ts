/** Colour maths for the theme generator: OKLCH both ways and WCAG contrast. */

export type Oklch = { l: number; c: number; h: number };

const channels = (hex: string): number[] =>
  [1, 3, 5].map((at) => Number.parseInt(hex.slice(at, at + 2), 16) / 255);

const toLinear = (v: number): number => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);

const toGamma = (v: number): number =>
  v <= 0.0031308 ? v * 12.92 : 1.055 * v ** (1 / 2.4) - 0.055;

export const toOklch = (hex: string): Oklch => {
  const [r, g, b] = channels(hex).map(toLinear);
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  const a = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s;
  const bb = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
  return {
    l: 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    c: Math.hypot(a, bb),
    h: ((Math.atan2(bb, a) * 180) / Math.PI + 360) % 360,
  };
};

const toLinearRgb = ({ l, c, h }: Oklch): number[] => {
  const a = c * Math.cos((h * Math.PI) / 180);
  const b = c * Math.sin((h * Math.PI) / 180);
  const L = (l + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const M = (l - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const S = (l - 0.0894841775 * a - 1.291485548 * b) ** 3;
  return [
    4.0767416621 * L - 3.3077115913 * M + 0.2309699292 * S,
    -1.2684380046 * L + 2.6097574011 * M - 0.3413193965 * S,
    -0.0041960863 * L - 0.7034186147 * M + 1.707614701 * S,
  ];
};

/** A colour sRGB can't show loses chroma, never lightness or hue. */
export const toHex = (color: Oklch): string => {
  let rgb = toLinearRgb(color);
  for (let c = color.c; c > 0 && rgb.some((v) => v < -0.0005 || v > 1.0005); c -= 0.002) {
    rgb = toLinearRgb({ ...color, c: Math.max(c, 0) });
  }
  const byte = (v: number) => Math.round(toGamma(Math.min(1, Math.max(0, v))) * 255);
  return `#${rgb.map((v) => byte(v).toString(16).padStart(2, "0")).join("")}`;
};

const luminance = (hex: string): number => {
  const [r, g, b] = channels(hex).map(toLinear);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};

/** WCAG 2 contrast ratio, 1 to 21. */
export const contrast = (one: string, other: string): number => {
  const [dark, light] = [luminance(one), luminance(other)].sort((a, b) => a - b);
  return (light + 0.05) / (dark + 0.05);
};

/** Moves only the lightness of `hex`, just far enough to reach `ratio` on every ground. */
export const fitContrast = (hex: string, grounds: string[], ratio: number): string => {
  const enough = (candidate: string) => grounds.every((g) => contrast(candidate, g) >= ratio);
  if (enough(hex)) {
    return hex;
  }
  const color = toOklch(hex);
  const step = luminance(grounds[0]) > 0.18 ? -0.005 : 0.005;
  for (let l = color.l; l > 0 && l < 1; l += step) {
    const candidate = toHex({ ...color, l });
    if (enough(candidate)) {
      return candidate;
    }
  }
  throw new Error(`${hex} cannot reach ${ratio}:1 on ${grounds.join(", ")}`);
};
