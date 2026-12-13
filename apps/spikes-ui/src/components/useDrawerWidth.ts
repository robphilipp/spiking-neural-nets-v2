import { useEffect, useState } from "react";

const MIN_WIDTH = 360;
const EDGE = 32;

/** A width kept inside the window: at least 360 px (or the window, less a margin, when that's narrower). */
const clampWidth = (w: number) => Math.max(Math.min(MIN_WIDTH, window.innerWidth - EDGE), Math.min(w, window.innerWidth - EDGE));

function initialWidth(storageKey: string, fallback: (windowWidth: number) => number): number {
  try {
    const saved = Number(localStorage.getItem(storageKey));
    if (Number.isFinite(saved) && saved > 0) return clampWidth(saved);
  } catch {
    // no storage: the default
  }
  return clampWidth(Math.round(fallback(window.innerWidth)));
}

/**
 * The width of a drawer on the right that is resized by dragging its left edge: what the user last dragged it to
 * (kept under `storageKey`), else `fallback` (3/4 of the window), and always inside the window. Returns the width and the handler
 * for the edge's `onPointerDown`.
 */
export function useDrawerWidth(
  storageKey: string,
  fallback: (windowWidth: number) => number = (w) => w * 0.75,
): [number, (e: React.PointerEvent<HTMLElement>) => void] {
  const [width, setWidth] = useState(() => initialWidth(storageKey, fallback));
  useEffect(() => {
    const onResize = () => setWidth((w) => clampWidth(w));
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);
  const drag = (e: React.PointerEvent<HTMLElement>) => {
    e.preventDefault();
    const el = e.currentTarget;
    el.setPointerCapture(e.pointerId);
    const move = (m: PointerEvent) => setWidth(clampWidth(window.innerWidth - m.clientX));
    const up = () => {
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerup", up);
      setWidth((w) => {
        try {
          localStorage.setItem(storageKey, String(w));
        } catch {
          // not kept
        }
        return w;
      });
    };
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", up);
  };
  return [width, drag];
}
