import { useEffect, useEffectEvent, useRef, useState, type PointerEvent } from "react";

/** Less than this is a click. */
const MIN_DISTANCE = 3;
/** Near the edges of the view, the list scrolls. */
const EDGE = 56;
const MAX_SPEED_PER_MS = 0.9;

interface Grab {
  id: string;
  pointerId: number;
  startY: number;
  /** From the top of the row to the pointer. */
  inset: number;
}

interface Drag {
  id: string;
  from: number;
  /** Where the row lands, as an index and in pixels. */
  to: number;
  slotTop: number;
  height: number;
  /** How far the row is from its place. */
  offset: number;
  /** The order it was measured in. */
  order: string;
}

/**
 * Drags the rows of a list to change their order, with pointer events: Tauri
 * takes the ones from HTML drag and drop, for the folders dropped on the window.
 * The rows are the first children of the list and may have different heights.
 */
export function useRowDrag(ids: string[], onReorder: (id: string, index: number) => void) {
  const listRef = useRef<HTMLUListElement>(null);
  const scrollRef = useRef<HTMLElement>(null);
  const [grab, setGrab] = useState<Grab | null>(null);
  const [drag, setDrag] = useState<Drag | null>(null);
  const order = ids.join("\n");
  // After a drop, the row stays where it was left until the list has the new order.
  if (drag && drag.order !== order) setDrag(null);

  const follow = useEffectEvent((id: string, top: number) => {
    const next = listRef.current && measure(listRef.current, ids, id, top);
    if (!next) return stop();
    setDrag((current) => (current && isSame(current, next) ? current : next));
  });
  const drop = useEffectEvent(() => {
    setGrab(null);
    if (drag && drag.to !== drag.from) onReorder(drag.id, drag.to);
    else setDrag(null);
  });

  function stop() {
    setGrab(null);
    setDrag(null);
  }

  useEffect(() => {
    if (!grab) return;
    let y = grab.startY;
    let hasMoved = false;
    let last = performance.now();
    const step = (time: number) => {
      const list = listRef.current;
      const view = scrollRef.current;
      if (hasMoved && list && view) {
        view.scrollTop += scrollSpeed(view, y) * Math.max(0, time - last);
        follow(grab.id, y - list.getBoundingClientRect().top - grab.inset);
      }
      last = time;
      frame = requestAnimationFrame(step);
    };
    let frame = requestAnimationFrame(step);

    const listeners = new AbortController();
    const listen = <Name extends keyof WindowEventMap>(
      name: Name,
      listener: (event: WindowEventMap[Name]) => void,
    ) => window.addEventListener(name, listener, { capture: true, signal: listeners.signal });
    listen("pointermove", (event) => {
      if (event.pointerId !== grab.pointerId) return;
      // A fast one may reach another row before the capture starts.
      event.stopPropagation();
      y = event.clientY;
      hasMoved ||= Math.abs(y - grab.startY) >= MIN_DISTANCE;
    });
    listen("pointerup", (event) => {
      if (event.pointerId === grab.pointerId) drop();
    });
    listen("pointercancel", (event) => {
      if (event.pointerId === grab.pointerId) stop();
    });
    // The other keys wait for the drop.
    listen("keydown", (event) => {
      event.preventDefault();
      event.stopPropagation();
      if (event.key === "Escape") stop();
    });
    return () => {
      cancelAnimationFrame(frame);
      listeners.abort();
    };
  }, [grab]);

  return {
    listRef,
    scrollRef,
    drag,
    startDrag: (id: string, event: PointerEvent<HTMLElement>) => {
      const row = event.currentTarget.closest("li");
      if (!row || event.button !== 0 || !event.isPrimary) return;
      // The row goes on receiving the pointer outside the window.
      event.currentTarget.setPointerCapture(event.pointerId);
      const { pointerId, clientY: startY } = event;
      setGrab({ id, pointerId, startY, inset: startY - row.getBoundingClientRect().top });
    },
  };
}

/** How far a row moves to make room for the one being dragged. */
export function shiftOf(index: number, { from, to, height }: Drag) {
  if (index > from && index <= to) return -height;
  if (index < from && index >= to) return height;
  return 0;
}

/** The items in the order they have after the drag. */
export function moved<T>(items: T[], from: number, to: number) {
  const rest = items.filter((_, index) => index !== from);
  return [...rest.slice(0, to), items[from], ...rest.slice(to)];
}

/** `top` is where the pointer takes the row. It never leaves the list. */
function measure(list: HTMLElement, ids: string[], id: string, top: number): Drag | null {
  const from = ids.indexOf(id);
  if (from < 0) return null;
  // The transforms do not change these.
  const rows = ([...list.children] as HTMLElement[]).slice(0, ids.length).map((row) => ({
    top: row.offsetTop,
    height: row.offsetHeight,
    middle: row.offsetTop + row.offsetHeight / 2,
  }));
  const { height, top: place } = rows[from];
  const end = rows[rows.length - 1].top + rows[rows.length - 1].height;
  const shownTop = Math.round(Math.max(0, Math.min(top, end - height)));
  const above = rows.filter(({ middle }, index) => index < from && shownTop < middle);
  const below = rows.filter(({ middle }, index) => index > from && shownTop + height > middle);
  const total = (passed: typeof rows) => passed.reduce((sum, row) => sum + row.height, 0);
  return {
    id,
    from,
    to: from + below.length - above.length,
    slotTop: place + total(below) - total(above),
    height,
    offset: shownTop - place,
    order: ids.join("\n"),
  };
}

function isSame(a: Drag, b: Drag) {
  return (Object.keys(a) as (keyof Drag)[]).every((key) => a[key] === b[key]);
}

/** In pixels per millisecond. Faster closer to the edge. */
function scrollSpeed(view: HTMLElement, y: number) {
  const { top, bottom } = view.getBoundingClientRect();
  const near = (distance: number) => Math.min(1, Math.max(0, 1 - distance / EDGE));
  return (near(bottom - y) - near(y - top)) * MAX_SPEED_PER_MS;
}
