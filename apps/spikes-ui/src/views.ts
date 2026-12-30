import type { Network, Neuron } from "@spikes/client";
import { create } from "zustand";
import type { ColorBy, PageSettings } from "./chartView";
import type { NeuronMatch } from "./neuronMatch";
import { recall, rememberIn } from "./store";

const PANEL_KEY = "spikes.runPanelCollapsed";

/**
 * The pages' display settings: what each page shows and how, kept in the store, so leaving a page and coming back
 * finds its views as they were. (The 3D views' cameras are kept by `Network3D`, by their `viewKey`; the charts' zoom
 * and buffer settings by `useChartSettings`.) Selections of neurons belong to one network: each page forgets them when
 * the network they were made in is replaced (see `forNetwork`).
 */
export interface Views {
  run: {
    /** Which neurons the raster shows when no region is picked: names starting with some text, or matching a regular
     *  expression. Kept across sessions too, since networks often share name prefixes (e.g. `exc-`). */
    filter: NeuronMatch;
    /** Neurons selected in the 3D view: the raster's rows, instead of the filter. */
    region: number[] | null;
    /** Neurons picked for the inspector. */
    picked: Neuron[];
    /** The network `region` and `picked` were chosen in. */
    network: Network | null;
    show3d: boolean;
    /** The 3D view's colors (see chartView.ts's `ColorBy`). */
    colorBy: ColorBy;
    /** The 3D view draws the connections. */
    connections: boolean;
    /** The 3D view draws the network's shape, if it has one. */
    shape: boolean;
    /** The size of its neurons, times the usual. */
    neuronSize: number;
    /** It bends with the body, if the layout gives its muscles. */
    bending: boolean;
    /** Whether the 3D view draws the body's muscles. */
    muscles: boolean;
    /** The time charts' time window, ms. */
    windowMs: number;
    /** The overview shows the whole run instead. */
    wholeRun: boolean;
    /** Distributed runs: shards step in lockstep. */
    lockstep: boolean;
    /** Record the next run. */
    record: boolean;
    /** The run panel shows only its run controls (Start … Save): at first, and until expanded. Remembered in this browser. */
    panelCollapsed: boolean;
  };
  inputs: {
    /** The selected source, in the selected input file. */
    source: number;
    /** The channels panel's selection (e.g. `0-3, 7`). */
    channels: string;
  };
  test: {
    /** The test panel's neuron group, as it's being typed. */
    draft: NeuronMatch;
  };
  deployment: {
    colorBy: "node" | "shard" | "type";
    /** Neurons selected in the 3D view, and the group picked in the table (its members). */
    selected: number[];
    group: string | null;
    members: number[] | null;
    /** The network these were chosen in. */
    network: Network | null;
  };
  weights: {
    /** The weight histogram's zoom: its scale and offsets. */
    zoom: { k: number; x: number; y: number };
  };
  layout: {
    /** The chart layout last applied (see activeView.ts's `applyView`): its key. */
    applied: string | null;
    /** The page's settings just after it applied (or was saved): what Revert goes back to, and what "modified" is
     *  measured from. */
    snapshot: PageSettings | null;
  };
}

const initial: Views = {
  run: { filter: { mode: "prefix", pattern: "" }, region: null, picked: [], network: null, show3d: true, colorBy: "none", connections: true, shape: true, neuronSize: 1, bending: true, muscles: true, windowMs: 20_000, wholeRun: false, lockstep: true, record: false, panelCollapsed: recall(PANEL_KEY, true) },
  inputs: { source: 0, channels: "" },
  test: { draft: { mode: "prefix", pattern: "" } },
  deployment: { colorBy: "node", selected: [], group: null, members: null, network: null },
  weights: { zoom: { k: 1, x: 0, y: 0 } },
  layout: { applied: null, snapshot: null },
};

export const useViews = create<Views>()(() => initial);
rememberIn(useViews, PANEL_KEY, (s) => s.run.panelCollapsed);

/** Changes some of one page's display settings. */
export function viewChanged<P extends keyof Views>(page: P, change: Partial<Views[P]> | ((v: Views[P]) => Partial<Views[P]>)) {
  useViews.setState((s) => ({ [page]: { ...s[page], ...(typeof change === "function" ? change(s[page]) : change) } }) as Partial<Views>);
}

/** A page's setter for one of its settings, in the form `useState` gives (a value, or a function of the old one). */
export function viewSetter<P extends keyof Views, K extends keyof Views[P]>(page: P, key: K) {
  return (value: Views[P][K] | ((old: Views[P][K]) => Views[P][K])) =>
    viewChanged(page, (v) => ({ [key]: typeof value === "function" ? (value as (old: Views[P][K]) => Views[P][K])(v[key]) : value }) as unknown as Partial<Views[P]>);
}

/** The run page's selections, for `network`: kept when it's the network they were made in; otherwise (a rebuild, or
 *  connections changed) the region is dropped and the picked neurons kept only where they still fit. */
export function runNetworkShown(network: Network | null) {
  viewChanged("run", (v) =>
    v.network === network ? {} : { network, region: null, picked: v.picked.filter((n) => network?.neurons.at(n.index)?.name === n.name) },
  );
}

/** The deployment page's selections, for `network`: dropped unless it's the network they were made in. */
export function deploymentNetworkShown(network: Network | null) {
  viewChanged("deployment", (v) => (v.network === network ? {} : { network, selected: [], group: null, members: null }));
}

/** Back to the defaults (tests). */
export function resetViews() {
  useViews.setState(initial, true);
}
