// The network language's help pages, bundled from docs/network-language/ at the repository root (the hand-written
// pages, and the reference pages generated from the schema by `cargo test -p spikes-dna`).

const files = import.meta.glob("../../../docs/network-language/*.md", { query: "?raw", import: "default", eager: true }) as Record<string, string>;

/** The pages in reading order; any page not named here comes after them. */
const ORDER = ["README.md", "neurons.md", "synapses.md", "neuromodulation.md", "chart-layouts.md", "reference-network.md", "reference-neuron-settings.md", "reference-synapses.md"];

const rank = (path: string) => {
  const i = ORDER.indexOf(path);
  return i < 0 ? ORDER.length : i;
};

/** Each page: its file name (how the pages link to each other) and its Markdown. */
export const languageHelpPages: Array<{ path: string; source: string }> = Object.entries(files)
  .map(([key, source]) => ({ path: key.split("/").pop()!, source }))
  .sort((a, b) => rank(a.path) - rank(b.path) || a.path.localeCompare(b.path));
