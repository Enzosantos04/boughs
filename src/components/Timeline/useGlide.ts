import { useLayoutEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { useSettings } from "../../hooks/useSettings";
import { origins, type TimelineLayout } from "./layout";

const DURATION_MS = 450;

interface Places {
  /** By session. */
  lanes: Map<string, { startX: number; y: number }>;
  trunkY: number;
}

interface Glide {
  from: Places;
  /** From 0 to 1. */
  progress: number;
}

/**
 * When a session comes or goes, the lines move to their new places instead of
 * jumping. Returns the layout to draw now.
 */
export function useGlide(target: TimelineLayout | null) {
  const { reduceMotion } = useSettings().appearance;
  const [glide, setGlide] = useState<Glide | null>(null);
  const shown = target && glide ? between(glide, target) : target;

  const last = useRef<{ places: Places; order: string } | null>(null);
  const frame = useRef(0);
  useLayoutEffect(() => {
    if (!shown) return;
    const order = shown.lanes.map(({ session }) => session.id).join();
    const before = last.current;
    last.current = { places: placesOf(shown), order };
    const isStill =
      reduceMotion || matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (!before || before.order === order || isStill) return;

    cancelAnimationFrame(frame.current);
    let start: number | null = null;
    const step = (time: number) => {
      start ??= time;
      const progress = Math.min(1, (time - start) / DURATION_MS);
      // Before this frame is painted, or the new places would show for a moment.
      flushSync(() => setGlide(progress < 1 ? { from: before.places, progress } : null));
      if (progress < 1) frame.current = requestAnimationFrame(step);
    };
    frame.current = requestAnimationFrame(step);
  });
  useLayoutEffect(() => () => cancelAnimationFrame(frame.current), []);

  return shown;
}

function placesOf({ lanes, trunkY }: TimelineLayout): Places {
  return { lanes: new Map(lanes.map(({ session, startX, y }) => [session.id, { startX, y }])), trunkY };
}

function between({ from, progress }: Glide, target: TimelineLayout): TimelineLayout {
  const left = (1 - progress) ** 3;
  const at = (before: number, after: number) => after + (before - after) * left;
  const trunkY = at(from.trunkY, target.trunkY);
  const sessions = target.lanes.map(({ session }) => session);
  // A new one grows in its own place.
  const ys = target.lanes.map(({ session, y }) => at(from.lanes.get(session.id)?.y ?? y, y));
  const originY = origins(sessions, ys, trunkY);
  return {
    ...target,
    trunkY,
    lanes: target.lanes.map((lane, index) => ({
      ...lane,
      startX: at(from.lanes.get(lane.session.id)?.startX ?? lane.startX, lane.startX),
      y: ys[index],
      originY: originY[index],
    })),
    loops: target.loops.map((loop) => ({ ...loop, y: loop.y + trunkY - target.trunkY })),
  };
}
