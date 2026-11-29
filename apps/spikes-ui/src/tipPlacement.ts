export interface TipPlacement {
  left: number;
  top: number;
  width: number;
  /** The most height the tooltip may take, so that it ends inside the window. */
  maxHeight: number;
}

/**
 * Where a tooltip goes. Its top-left corner is `offset` right of and below the pointer (x, y) when it fits; when it
 * doesn't, it moves left or up, and is narrowed or shortened, so that it lies within the window, `pad` from its edges.
 * `width` and `height` are the tooltip's wanted size (its content's height).
 */
export function placeTip(p: { x: number; y: number; width: number; height: number; vw: number; vh: number; pad?: number; offset?: number }): TipPlacement {
  const pad = p.pad ?? 8;
  const offset = p.offset ?? 12;
  const width = Math.min(p.width, Math.max(0, p.vw - 2 * pad));
  const left = Math.max(pad, Math.min(p.x + offset, p.vw - pad - width));
  const room = p.vh - 2 * pad;
  const height = Math.min(p.height, room);
  const top = Math.max(pad, Math.min(p.y + offset, p.vh - pad - height));
  return { left, top, width, maxHeight: Math.max(0, p.vh - pad - top) };
}
