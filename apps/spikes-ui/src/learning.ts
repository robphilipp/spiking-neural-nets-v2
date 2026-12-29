// Learning and unlearning, live: how the engine's weights have changed, summed over classes of synapses (within an
// assembly, between assemblies, into and out of them, the rest, inhibitory; or by population), as each class's mean
// weight, its turnover (potentiation and depression per synapse per second), or a matrix of each block's change from
// where it started.
import type { Frame, ListOf, Network, Neuron, ProtocolClient, Synapse, Viewer } from "@spikes/client";
import { BehaviorSubject, map, Subject } from "rxjs";
import { type Datum, emptySeries, TimeSeriesDataSource } from "stream-charts";
import { chartSettings, useChartSettings } from "./chartSettings";
import { type ChartSpec, type LearningShow, selectorTest } from "./chartView";
import { chartData, releaseOnSessionChange, viewStore } from "./live";
import { RunGate } from "./runGate";
import { RESTART_MS } from "./synchrony";

type LearningChart = Extract<ChartSpec, { type: "learning" }>;

/** A partition of the synapses: each one's class (-1: none), and each class's name and size. */
export interface LearningClasses {
  names: string[];
  classOf: Int32Array;
  sizes: number[];
}

type Neurons = ListOf<Pick<Neuron, "name" | "index" | "population">>;

/** Each neuron's group: the first of the chart's groups it's in, else -1. */
function groupOf(neurons: Neurons, chart: Pick<LearningChart, "groups">): Int32Array {
  const tests = chart.groups.map((g) => selectorTest(g.select));
  let size = 0;
  neurons.forEach((n) => (size = Math.max(size, n.index + 1)));
  const of = new Int32Array(size).fill(-1);
  neurons.forEach((n) => (of[n.index] = tests.findIndex((test) => test(n.name))));
  return of;
}

/** Names classes as they're first met (so each is listed once, in the order met), and counts them. */
class Namer {
  readonly names: string[] = [];
  readonly sizes: number[] = [];
  private readonly index = new Map<string, number>();
  of(name: string): number {
    let c = this.index.get(name);
    if (c === undefined) {
      c = this.names.length;
      this.index.set(name, c);
      this.names.push(name);
      this.sizes.push(0);
    }
    this.sizes[c]! += 1;
    return c;
  }
}

/** The fixed order of the summary classes (those with no synapses are left out). */
const SUMMARY = ["within", "between", "into groups", "out of groups", "rest", "inhibitory"] as const;

/**
 * The classes of a learning chart's synapses (the network's listed synapses, in order).
 *
 * For `mean` and `turnover`, with groups: an excitatory synapse is `within` (its two cells in one group), `between`
 * (in two), `into groups` (from a cell in none to one in a group), `out of groups` (the other way) or `rest` (neither
 * in a group); an inhibitory synapse is `inhibitory`. Without groups: by the cells' populations, `exc→exc` and so on.
 *
 * For `matrix`: a class per block, `A→B` for a synapse from a cell of A to one of B, where a cell in no group is in
 * its population.
 */
export function learningClasses(neurons: Neurons, synapses: Pick<Synapse, "pre" | "post" | "inhibitory">[], chart: Pick<LearningChart, "groups" | "show">): LearningClasses {
  const group = groupOf(neurons, chart);
  const population = (n: number) => neurons.at(n)?.population || "cells";
  const label = (n: number) => (group[n]! >= 0 ? chart.groups[group[n]!]!.name : population(n));
  const classOf = new Int32Array(synapses.length).fill(-1);
  if (chart.show === "matrix" || chart.groups.length === 0) {
    const namer = new Namer();
    // (By the blocks' sending group, then receiving, in the groups' order, then the populations'.)
    const order = (n: number) => (group[n]! >= 0 ? group[n]! : chart.groups.length);
    const sorted = synapses.map((_, i) => i).sort((a, b) => {
      const x = synapses[a]!;
      const y = synapses[b]!;
      return order(x.pre) - order(y.pre) || label(x.pre).localeCompare(label(y.pre)) || order(x.post) - order(y.post) || label(x.post).localeCompare(label(y.post));
    });
    const by = chart.show === "matrix" ? label : population;
    for (const i of sorted) classOf[i] = namer.of(`${by(synapses[i]!.pre)}→${by(synapses[i]!.post)}`);
    // (Without groups and not a matrix, the order met is by population already.)
    return { names: namer.names, classOf, sizes: namer.sizes };
  }
  const sizes = SUMMARY.map(() => 0);
  synapses.forEach((s, i) => {
    const a = group[s.pre]!;
    const b = group[s.post]!;
    const c = s.inhibitory ? 5 : a >= 0 && b >= 0 ? (a === b ? 0 : 1) : b >= 0 ? 2 : a >= 0 ? 3 : 4;
    classOf[i] = c;
    sizes[c]! += 1;
  });
  // Leave out the empty classes, renumbering the rest.
  const kept = SUMMARY.flatMap((_, c) => (sizes[c]! > 0 ? [c] : []));
  const renumber = new Int32Array(SUMMARY.length).fill(-1);
  kept.forEach((c, k) => (renumber[c] = k));
  for (let i = 0; i < classOf.length; i++) classOf[i] = renumber[classOf[i]!]!;
  return { names: kept.map((c) => SUMMARY[c]!), classOf, sizes: kept.map((c) => sizes[c]!) };
}

/** A learning chart's series names: a class each; for turnover, a potentiation and a depression line each. */
export function learningSeries(classes: LearningClasses, show: LearningShow): string[] {
  return show === "turnover" ? classes.names.flatMap((n) => [`${n} +`, `${n} −`]) : classes.names;
}

/**
 * Sums a learning chart's weight changes in bins of simulated time: changes go in (a synapse's class and how much
 * its weight moved), and a point per series comes out whenever a bin closes (at the end of the frame that makes it
 * at least `binMs` long):
 *
 * - `mean`: each class's mean weight (with `relative`, over its starting mean);
 * - `turnover`: each class's potentiation and (as a negative) depression, summed over the bin, per synapse per s;
 * - `matrix`: each class's log₂ of its mean weight over its starting mean (0: unchanged; +1: doubled), a
 *   point for each frame (its heatmap does the binning).
 *
 * A change is the move between two weights the engine sent for a synapse, so moves back and forth within one frame
 * of the stream cancel.
 */
export class LearningMeter {
  private readonly sum: Float64Array;
  private readonly startMean: Float64Array;
  private readonly up: Float64Array;
  private readonly down: Float64Array;
  private start: number | null = null;

  constructor(
    private readonly classes: LearningClasses,
    initial: ArrayLike<number>,
    private readonly show: LearningShow,
    private readonly binMs: number,
    private readonly relative = false,
  ) {
    const C = classes.names.length;
    this.sum = new Float64Array(C);
    for (let i = 0; i < initial.length; i++) {
      const c = classes.classOf[i]!;
      if (c >= 0) this.sum[c]! += initial[i]!;
    }
    this.startMean = this.sum.map((s, c) => (classes.sizes[c]! > 0 ? s / classes.sizes[c]! : 0));
    this.up = new Float64Array(C);
    this.down = new Float64Array(C);
  }

  /** Synapse `i`'s weight moved by `delta`. */
  change(i: number, delta: number) {
    const c = this.classes.classOf[i]!;
    if (c < 0) return;
    this.sum[c]! += delta;
    if (delta > 0) this.up[c]! += delta;
    else this.down[c]! -= delta;
  }

  /** A frame from `t0Ms` to `t1Ms` has gone in: the points it completes, as (time, a value per series). */
  tick(t0Ms: number, t1Ms: number): Array<{ t: number; values: number[] }> {
    // (The first frame starts the first bin, keeping the changes that came with it.)
    // (Time going back is a new run; consecutive frames overlap a little, which isn't.)
    if (this.start === null) this.start = t0Ms;
    else if (t0Ms < this.start - RESTART_MS) this.reset(t0Ms);
    const span = t1Ms - this.start;
    if (this.show === "matrix") {
      if (span <= 0) return [];
      this.reset(t1Ms);
      return [{ t: t1Ms, values: this.blocks() }];
    }
    if (span <= 0 || span < this.binMs) return [];
    const { sizes } = this.classes;
    let values: number[];
    if (this.show === "turnover") {
      values = sizes.flatMap((n, c) => (n > 0 ? [(this.up[c]! * 1000) / (n * span), (-this.down[c]! * 1000) / (n * span)] : [0, 0]));
    } else {
      values = sizes.map((n, c) => {
        const mean = n > 0 ? this.sum[c]! / n : 0;
        const start = this.startMean[c]!;
        return this.relative ? (start !== 0 ? mean / start : 0) : mean;
      });
    }
    this.reset(t1Ms);
    return [{ t: t1Ms, values }];
  }

  /** The matrix's values: log₂ of each block's mean weight over its starting mean. */
  private blocks(): number[] {
    return this.classes.sizes.map((n, c) => {
      const mean = n > 0 ? this.sum[c]! / n : 0;
      const start = this.startMean[c]!;
      return start > 0 && mean > 0 ? Math.log2(mean / start) : 0;
    });
  }

  private reset(start: number) {
    this.start = start;
    this.up.fill(0);
    this.down.fill(0);
  }
}

/** A learning chart's data: its classes, and what it shows. */
export interface LearningSpec {
  /** Names the chart (e.g. its place in the layout): the same key with the same settings keeps its data. */
  key: string;
  classes: LearningClasses;
  show: LearningShow;
  binMs: number;
  relative: boolean;
}

interface Entry {
  signature: string;
  meter: LearningMeter;
  source: TimeSeriesDataSource;
}

const signature = (s: LearningSpec) => `${s.classes.names.join("\u0000")}|${s.classes.sizes.join(",")}|${s.show}|${s.binMs}|${s.relative}`;

const key = (post: number, synapse: number) => post * 4_294_967_296 + synapse;

/**
 * The learning charts' view of a session: the weights that change (the engine's weight stream), the current weights of
 * the network's listed synapses, and a meter and data source per chart (see `setCharts`). It needs the network to
 * list its synapses (up to 500,000 of them): for a bigger one the synapses' cells aren't known, and it shows nothing.
 */
export class LearningView {
  /** The charts' data sources, by key. */
  readonly sources = new BehaviorSubject<ReadonlyMap<string, TimeSeriesDataSource>>(new Map());
  private readonly frames = new Subject<Frame>();
  private readonly ordinal = new Map<number, number>();
  private readonly initial: Float32Array;
  private readonly weights: Float32Array;
  private entries = new Map<string, Entry>();
  private viewer: Viewer | null = null;
  private lastT = 0;
  private disposed = false;
  private readonly gate = new RunGate();
  private readonly unfollow: () => void;

  private constructor(network: Network) {
    network.synapses.forEach((s, i) => this.ordinal.set(key(s.post, s.synapse), i));
    this.initial = Float32Array.from(network.synapses, (s) => s.weight);
    this.weights = this.initial.slice();
    this.unfollow = useChartSettings.subscribe((s, before) => {
      if (s.keepMs !== before.keepMs) for (const e of this.entries.values()) e.source.setDropDataAfter(s.keepMs);
      if (s.updateMs !== before.updateMs) void this.viewer?.update(LearningView.view()).catch(() => {});
    });
  }

  private static view() {
    return {
      frameMs: chartSettings().updateMs,
      // (Weights that go up and down between two frames don't show in the turnover: rather more data than fewer frames.)
      budgetBytesPerS: 16 << 20,
      spikes: { type: "nothing" as const },
      membrane: [],
      weights: { type: "all" as const },
    };
  }

  static async attach(client: ProtocolClient, session: number, network: Network): Promise<LearningView> {
    const view = new LearningView(network);
    view.viewer = await client.attach(session, LearningView.view(), (f) => view.gate.deliver(f.header.t1Ms, () => view.take(f)));
    return view;
  }

  /** The charts: a data source per spec. One with the same key and settings as before keeps its data. */
  setCharts(specs: LearningSpec[]) {
    if (this.disposed) return;
    const next = new Map<string, Entry>();
    for (const spec of specs) {
      const sig = signature(spec);
      const old = this.entries.get(spec.key);
      if (old && old.signature === sig) {
        next.set(spec.key, old);
        continue;
      }
      // (A new chart starts from the weights as they are now, against the network's starting weights.)
      const meter = new LearningMeter(spec.classes, this.initial, spec.show, spec.binMs, spec.relative);
      for (let i = 0; i < this.weights.length; i++) if (this.weights[i] !== this.initial[i]) meter.change(i, this.weights[i]! - this.initial[i]!);
      const names = learningSeries(spec.classes, spec.show);
      const source = new TimeSeriesDataSource({
        initialData: names.map((n) => emptySeries<Datum>(n)),
        generator: () => this.frames.pipe(map((f) => this.points(meter, names, f))),
        dropDataAfter: chartSettings().keepMs,
      });
      next.set(spec.key, { signature: sig, meter, source: this.gate.add(source) });
    }
    for (const [k, old] of this.entries) {
      if (next.get(k) === old) continue;
      this.gate.remove(old.source);
      old.source.dispose();
    }
    this.entries = next;
    this.sources.next(new Map([...next].map(([k, e]) => [k, e.source])));
  }

  private take(f: Frame) {
    // Time going back is a rebuilt network's new run: back to the starting weights.
    if (f.header.t1Ms < this.lastT - RESTART_MS) this.weights.set(this.initial);
    this.lastT = f.header.t1Ms;
    const w = f.weights;
    if (w) {
      const meters = [...this.entries.values()].map((e) => e.meter);
      for (let k = 0; k < w.post.length; k++) {
        const i = this.ordinal.get(key(w.post[k]!, w.synapse[k]!));
        if (i === undefined) continue;
        const delta = w.weight[k]! - this.weights[i]!;
        if (delta === 0) continue;
        this.weights[i] = w.weight[k]!;
        for (const m of meters) m.change(i, delta);
      }
    }
    this.frames.next(f);
  }

  private points(meter: LearningMeter, names: string[], frame: Frame) {
    const out = new Map<string, Datum[]>();
    for (const { t, values } of meter.tick(frame.header.t0Ms, frame.header.t1Ms)) {
      values.forEach((y, s) => {
        const list = out.get(names[s]!);
        if (list) list.push({ x: t, y });
        else out.set(names[s]!, [{ x: t, y }]);
      });
    }
    return chartData(names, frame.header.t1Ms, out);
  }

  async dispose(): Promise<void> {
    if (this.disposed) return;
    this.disposed = true;
    this.unfollow();
    this.gate.dispose();
    await this.viewer?.detach().catch(() => {});
    for (const e of this.entries.values()) e.source.dispose();
    this.sources.complete();
  }
}

/** The learning charts' view of the current session and build. */
export const useLearning = viewStore<LearningView>();
releaseOnSessionChange(useLearning);

export function connectLearning(client: ProtocolClient, session: number, build: number, network: Network) {
  useLearning.getState().connect(client, session, build, () => LearningView.attach(client, session, network));
}
