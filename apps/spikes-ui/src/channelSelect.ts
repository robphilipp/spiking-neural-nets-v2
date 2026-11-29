// Which channels to show: "all" (or nothing written), "none", or a list of numbers and ranges: "0-7, 12, 20-" (a range's ends are
// included; "20-" runs to the last channel).

export type ChannelSelection = { channels: number[] } | { error: string };

/** The channels (sorted, without repeats) that `text` selects of `count`. */
export function parseChannelSelection(text: string, count: number): ChannelSelection {
  const all = Array.from({ length: count }, (_, i) => i);
  const trimmed = text.trim();
  if (trimmed === "" || trimmed.toLowerCase() === "all") return { channels: all };
  if (trimmed.toLowerCase() === "none") return { channels: [] };
  const picked = new Set<number>();
  for (const part of trimmed.split(/[,\s]+/).filter(Boolean)) {
    const m = /^(\d+)(?:\s*-\s*(\d*))?$/.exec(part);
    if (!m) return { error: `'${part}' isn't a channel or a range (like 3 or 0-7 or 20-)` };
    const from = Number(m[1]);
    const to = m[2] === undefined ? from : m[2] === "" ? count - 1 : Number(m[2]);
    if (to < from) return { error: `the range ${part} runs backwards` };
    if (from >= count) return { error: `channel ${from} doesn't exist (there are ${count}: 0–${count - 1})` };
    for (let c = from; c <= Math.min(to, count - 1); c++) picked.add(c);
  }
  return { channels: [...picked].sort((a, b) => a - b) };
}

/** The shortest text that selects exactly `channels` of `count` ("" for all of them). */
export function formatChannelSelection(channels: number[], count: number): string {
  const sorted = [...new Set(channels)].sort((a, b) => a - b);
  if (sorted.length === count) return "";
  if (sorted.length === 0) return "none";
  const parts: string[] = [];
  for (let i = 0; i < sorted.length; ) {
    let j = i;
    while (j + 1 < sorted.length && sorted[j + 1] === sorted[j]! + 1) j++;
    parts.push(j > i ? `${sorted[i]}-${j === sorted.length - 1 && sorted[j] === count - 1 ? "" : sorted[j]}` : `${sorted[i]}`);
    i = j + 1;
  }
  return parts.join(", ");
}
