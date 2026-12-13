// The Run page's timing figures in fixed-width text: each a fixed number of characters, padded on the left, so in a
// monospace font a figure keeps its width and place as it changes, right-aligned. A value too large for its digits
// shows as "> " and the largest that fits.

/**
 * `value` with `digits` whole digits (grouped in thousands when `group`) and `decimals` decimals, padded on the left
 * to the width of the largest, plus 2 for a "> " when it's over that.
 */
export function fixedNumber(value: number, digits: number, { decimals = 0, group = true } = {}): string {
  const max = 10 ** digits - 10 ** -decimals;
  const fmt = (v: number) => v.toLocaleString("en-US", { minimumFractionDigits: decimals, maximumFractionDigits: decimals, useGrouping: group });
  const width = fmt(max).length + 2;
  const v = Number.isFinite(value) ? Math.max(0, value) : 0;
  const shown = v > max ? `> ${fmt(max)}` : fmt(v);
  return shown.padStart(width, " ");
}

/** Text of `n` characters, padded on the left. */
const pad = (text: string, n: number) => text.padStart(n, " ");

/** Simulated time: `nnn,nnn,nnn.n s`. */
export const simTimeText = (ms: number) => `${fixedNumber(ms / 1000, 9, { decimals: 1 })} s`;
/** Behind the clock: `nnn,nnn ms` (`> 999,999 ms` when further behind). */
export const lagText = (ms: number) => `${fixedNumber(Math.round(ms), 6)} ms`;
/** Frames per second: `nnnn / s`. */
export const framesText = (perS: number) => `${fixedNumber(perS, 4, { group: false })} / s`;
/** Spikes per second: `nnn,nnn / s`. */
export const spikesText = (perS: number) => `${fixedNumber(perS, 6)} / s`;
/** A count of dropped frames or events: `nnn,nnn`. */
export const countText = (n: number) => fixedNumber(n, 6);
/** Text that varies (speed, detail) at a fixed width: right-aligned in `n` characters. */
export const fixedText = (text: string, n: number) => pad(text, n);
