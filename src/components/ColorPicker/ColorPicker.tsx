import { useLayoutEffect, useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import { text } from "../../i18n";
import { fromHsv, isHex, toHsv, type Hsv } from "../../theme/color";
import { Button } from "../Button/Button";
import styles from "./ColorPicker.module.css";

const GAP = 8;
const STEP = 0.02;

interface ColorPickerProps {
  /** What the color is for. */
  label: string;
  /** Opens beside it. */
  anchor: HTMLElement;
  /** As `#rrggbb`. */
  value: string;
  /** What undoing goes back to. */
  original: string;
  suggestions: string[];
  /** Beside the code, such as the contrast. */
  note?: string;
  onChange: (value: string) => void;
  onClose: () => void;
}

/** Changes the color right away. Escape or a click outside closes it. */
export function ColorPicker({
  label,
  anchor,
  value,
  original,
  suggestions,
  note,
  onChange,
  onClose,
}: ColorPickerProps) {
  const ref = useRef<HTMLDivElement>(null);
  // A gray or a black has no hue, so the last one the user chose stays here.
  const [picked, setPicked] = useState(() => toHsv(value));
  const [code, setCode] = useState<string | null>(null);
  const color = fromHsv(picked) === value ? picked : toHsv(value);

  useLayoutEffect(() => {
    const popover = ref.current;
    if (!popover) return;
    popover.showPopover();
    const place = () => {
      const { right, left, top } = anchor.getBoundingClientRect();
      const { offsetWidth: width, offsetHeight: height } = popover;
      const fits = right + GAP + width <= window.innerWidth - GAP;
      popover.style.left = `${fits ? right + GAP : Math.max(GAP, left - GAP - width)}px`;
      popover.style.top = `${Math.max(GAP, Math.min(top, window.innerHeight - height - GAP))}px`;
    };
    place();
    // So that the keyboard goes on from here. Closing gives the focus back.
    popover.querySelector<HTMLElement>("[tabindex]")?.focus({ preventScroll: true });
    window.addEventListener("resize", place);
    // Of any element, since the anchor may be in a list that scrolls.
    window.addEventListener("scroll", place, { capture: true });
    return () => {
      window.removeEventListener("resize", place);
      window.removeEventListener("scroll", place, { capture: true });
    };
  }, [anchor]);

  function pick(changes: Partial<Hsv>) {
    const next = { ...color, ...changes };
    setPicked(next);
    setCode(null);
    onChange(fromHsv(next));
  }

  function choose(hex: string) {
    setPicked(toHsv(hex));
    setCode(null);
    onChange(hex);
  }

  function type(typed: string) {
    setCode(typed);
    const hex = `#${typed.replace(/^#/, "")}`.toLowerCase();
    if (!isHex(hex)) return;
    setPicked(toHsv(hex));
    onChange(hex);
  }

  function dragSquare(event: PointerEvent<HTMLDivElement>) {
    if (event.type === "pointerdown") event.currentTarget.setPointerCapture(event.pointerId);
    else if (!event.currentTarget.hasPointerCapture(event.pointerId)) return;
    const { left, top, width, height } = event.currentTarget.getBoundingClientRect();
    pick({
      saturation: clamp((event.clientX - left) / width),
      value: 1 - clamp((event.clientY - top) / height),
    });
  }

  function moveInSquare(event: KeyboardEvent) {
    const [x, y] = ARROWS[event.key] ?? [0, 0];
    if (!x && !y) return;
    event.preventDefault();
    const step = event.shiftKey ? STEP * 5 : STEP;
    pick({
      saturation: clamp(color.saturation + x * step),
      value: clamp(color.value + y * step),
    });
  }

  return (
    <div
      ref={ref}
      popover="auto"
      role="dialog"
      aria-label={label}
      className={styles.picker}
      onToggle={(event) => event.newState === "closed" && onClose()}
    >
      <div
        className={styles.square}
        style={{ backgroundColor: fromHsv({ hue: color.hue, saturation: 1, value: 1 }) }}
        role="slider"
        tabIndex={0}
        aria-label={text.saturationAndBrightness}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={Math.round(color.saturation * 100)}
        aria-valuetext={`${Math.round(color.saturation * 100)}%, ${Math.round(color.value * 100)}%`}
        onPointerDown={dragSquare}
        onPointerMove={dragSquare}
        onKeyDown={moveInSquare}
      >
        <span
          className={styles.handle}
          style={{
            left: `${color.saturation * 100}%`,
            top: `${(1 - color.value) * 100}%`,
            background: value,
          }}
        />
      </div>
      <input
        type="range"
        className={styles.hue}
        min={0}
        max={359}
        value={Math.round(color.hue) % 360}
        aria-label={text.hue}
        onChange={(event) => pick({ hue: Number(event.target.value) })}
      />
      <div className={styles.code}>
        <input
          className={styles.input}
          value={code ?? value}
          aria-label={text.hexColor}
          spellCheck={false}
          maxLength={7}
          onChange={(event) => type(event.target.value)}
          onBlur={() => setCode(null)}
        />
        {note && <span className={styles.note}>{note}</span>}
      </div>
      <div className={styles.bottom}>
        {suggestions.map((suggestion) => (
          <button
            key={suggestion}
            type="button"
            className={styles.suggestion}
            style={{ background: suggestion }}
            aria-label={suggestion}
            aria-pressed={suggestion === value}
            onClick={() => choose(suggestion)}
          />
        ))}
        <Button
          variant="quiet"
          className={styles.undo}
          disabled={value === original}
          onClick={() => choose(original)}
        >
          {text.undoColor}
        </Button>
      </div>
    </div>
  );
}

const ARROWS: Record<string, [number, number] | undefined> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, 1],
  ArrowDown: [0, -1],
};

function clamp(value: number) {
  return Math.min(1, Math.max(0, value));
}
