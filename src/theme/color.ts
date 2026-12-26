type Rgb = [number, number, number];

export function isHex(color: string) {
  return /^#[0-9a-f]{6}$/i.test(color);
}

function parse(hex: string): Rgb {
  return [1, 3, 5].map((start) => parseInt(hex.slice(start, start + 2), 16)) as Rgb;
}

function toHex(rgb: number[]) {
  return `#${rgb.map((part) => Math.round(part).toString(16).padStart(2, "0")).join("")}`;
}

/** `amount` of `over` on top of `under`, from 0 to 1. */
export function mix(under: string, over: string, amount: number) {
  const top = parse(over);
  return toHex(parse(under).map((part, index) => part + (top[index] - part) * amount));
}

export function withAlpha(hex: string, alpha: number) {
  return `rgb(${parse(hex).join(" ")} / ${alpha})`;
}

function luminance(hex: string) {
  const [red, green, blue] = parse(hex).map((part) => {
    const value = part / 255;
    return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
}

/** From 1 to 21, as WCAG counts it. */
export function contrast(first: string, second: string) {
  const [light, dark] = [luminance(first), luminance(second)].sort((a, b) => b - a);
  return (light + 0.05) / (dark + 0.05);
}

/** What WCAG asks for in small text. */
export const READABLE = 4.5;
