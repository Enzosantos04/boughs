import type { LineWidth } from "../../api/settings";

/** `mini` is for several projects on the same screen. */
export type LineSize = "roomy" | "compact" | "mini";

interface Size {
  curve: number;
  /** Radius of the end. */
  dot: number;
  /** Of the line, while the agent works. */
  thickness: number;
}

export const LANE_SIZES: Record<LineSize, Size> = {
  roomy: { curve: 26, dot: 10, thickness: 9 },
  compact: { curve: 16, dot: 7, thickness: 6 },
  mini: { curve: 9, dot: 5, thickness: 5 },
};

/** For the line of a session that another one started. */
export function helperSize(size: LineSize): LineSize {
  return size === "roomy" ? "compact" : size;
}

export const LOOP_SIZES: Record<LineSize, Size> = {
  roomy: { curve: 26, dot: 10, thickness: 7 },
  compact: { curve: 14, dot: 8, thickness: 5 },
  mini: { curve: 9, dot: 6, thickness: 4 },
};

/** Of every line, from the sizes above. */
export const LINE_SCALES: Record<LineWidth, number> = { thin: 0.5, medium: 0.75, thick: 1 };

/** Between the parts where the agent works. */
export const IDLE_THICKNESS = 2;

export const START_DOTS: Record<LineSize, number> = { roomy: 7, compact: 7, mini: 4.5 };
