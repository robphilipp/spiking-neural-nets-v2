// The body view's model: which way a body bends when the muscles along its back and its belly pull. A picture of what
// the muscles do, not a simulation of a body: no weight, no ground to push against. The body view
// (components/BodyView.tsx) draws it. For neurons that feel the bend, the engine works it out by the same rule
// (crates/spikes-network/src/body.rs; a test compares the two).

import type { Body as NetworkBody, ListOf, Network, Neuron, Shape } from "@spikes/client";
import { type BodySpec, selectNeurons } from "./chartView";
import { RESTART_MS } from "./synchrony";

/** The body is drawn in this many sections. */
export const SECTIONS = 60;
/** The 3D view bends networks of up to this many neurons with their body. */
export const BENDS_UP_TO = 5000;
/** How a body moves: how long a muscle keeps pulling after a spike and how long the body takes to follow (time constants, in
 *  simulated ms), how many Hz more one side fires to bend it about 3/4 of the most it can, and that most, in radians over its
 *  whole length (a full circle is 2π). */
export type BodyMotion = Omit<NetworkBody, "muscles" | "touch">;
/** That of a body that the network file doesn't describe: the same as the file's defaults. */
export const USUAL_MOTION: BodyMotion = { pullMs: 150, followMs: 80, fullDifferenceHz: 25, mostBend: 11 };

/** The sides' colors, for their muscles: as strong as they pull, and full at this rate (Hz). */
export const BACK_COLOR = "#2a78d6";
export const BELLY_COLOR = "#e34948";
export const FULL_COLOR_HZ = 40;

/** `strength`: how strongly it pulls, times the usual (1 if left out). */
type Placed = Pick<Neuron, "index" | "position"> & { strength?: number };
export interface Muscle {
  index: number;
  /** Its place along the body: 0 at one end, 1 at the other. */
  at: number;
  /** How strongly it pulls, times the usual (1 if left out). */
  strength?: number;
}

/** The muscles of a body in this network: those that the layout chooses, or else those of the network's own body. Null if
 *  there's neither. */
export function musclesOf(network: Pick<Network, "neurons" | "body">, spec: Partial<BodySpec>): { back: Placed[]; belly: Placed[] } | null {
  if (spec.back && spec.belly) {
    const [back, belly] = [spec.back, spec.belly].map((s) => selectNeurons(network.neurons, s).map((n) => n));
    return { back: back!, belly: belly! };
  }
  if (!network.body) return null;
  const sides = { back: [] as Placed[], belly: [] as Placed[] };
  for (const { side, strength, members } of network.body.muscles)
    for (const [first, end] of members)
      for (let i = first; i < end; i++) {
        const position = network.neurons.at(i)?.position;
        if (position) sides[side].push({ index: i, position, strength });
      }
  return sides;
}

/** Where along the line a point is, in the line's length so far: at the nearest point of the line. */
export function along(points: Shape["points"], p: readonly number[]): number {
  let best = Infinity;
  let at = 0;
  let before = 0;
  for (let i = 1; i < points.length; i++) {
    const a = points[i - 1]!;
    const d = points[i]!.map((v, k) => v - a[k]!);
    const length2 = d.reduce((sum, v) => sum + v * v, 0);
    const f = length2 === 0 ? 0 : Math.min(1, Math.max(0, d.reduce((sum, v, k) => sum + v * (p[k]! - a[k]!), 0) / length2));
    const away = d.reduce((sum, v, k) => sum + (a[k]! + f * v - p[k]!) ** 2, 0);
    const length = Math.sqrt(length2);
    if (away < best) {
      best = away;
      at = before + f * length;
    }
    before += length;
  }
  return at;
}

/** The point this far along the line. */
function pointAlong(points: Shape["points"], at: number): [number, number, number] {
  let before = 0;
  for (let i = 1; i < points.length; i++) {
    const [a, b] = [points[i - 1]!, points[i]!];
    const length = Math.hypot(b[0] - a[0], b[1] - a[1], b[2] - a[2]);
    if (at <= before + length || i === points.length - 1) {
      const f = length > 0 ? Math.min(1, (at - before) / length) : 0;
      return [a[0] + f * (b[0] - a[0]), a[1] + f * (b[1] - a[1]), a[2] + f * (b[2] - a[2])];
    }
    before += length;
  }
  return [...points[0]!];
}

/** The muscles' places along the body: along the network's shape, if it has one, else along the longest side of the
 *  space they take up. The first and the last are at the ends. Those whose position isn't known are left out (in a big
 *  network, the engine lists only some). */
export function placeMuscles(back: ListOf<Placed> | Placed[], belly: ListOf<Placed> | Placed[], shape?: Shape | null): { back: Muscle[]; belly: Muscle[] } {
  const { back: b, belly: v } = placeBody(back, belly, shape);
  return { back: b, belly: v };
}

type Point = [number, number, number];
/** The muscles' places along the body, and where the body is while it's at rest. */
export interface PlacedBody {
  back: Muscle[];
  belly: Muscle[];
  /** Its center line: a point at the start of each section, and the last one's end. */
  line: Point[];
  /** The direction (length 1) from its belly to its back. */
  up: Point;
}

/** As {@link placeMuscles}, with the body's center line and which way its back is. */
export function placeBody(back: ListOf<Placed> | Placed[], belly: ListOf<Placed> | Placed[], shape?: Shape | null): PlacedBody {
  const sides = [back, belly].map((side) => side.map((n) => n).flatMap(({ index, position, strength }) => (position ? [{ index, position, strength }] : [])));
  const all = sides.flat();
  const span = (k: number) => {
    let low = Infinity;
    let high = -Infinity;
    for (const n of all) {
      low = Math.min(low, n.position[k]!);
      high = Math.max(high, n.position[k]!);
    }
    return high - low;
  };
  const axis = [0, 1, 2].reduce((best, k) => (span(k) > span(best) ? k : best), 0);
  const raw = sides.map((side) => side.map((n) => (shape && shape.points.length > 1 ? along(shape.points, n.position) : n.position[axis]!)));
  let low = Infinity;
  let high = -Infinity;
  for (const v of raw.flat()) {
    low = Math.min(low, v);
    high = Math.max(high, v);
  }
  const placed = sides.map((side, i) => side.map(({ index, strength }, j): Muscle => ({ index, at: high > low ? (raw[i]![j]! - low) / (high - low) : 0.5, ...(strength !== undefined && strength !== 1 ? { strength } : {}) })));
  // The center line: the shape's, from the first muscle to the last, or straight along the longest side.
  const middle = [0, 1, 2].map((k) => sides.reduce((sum, side) => sum + side.reduce((s, n) => s + n.position[k]!, 0) / Math.max(side.length, 1), 0) / 2) as Point;
  const line = Array.from({ length: SECTIONS + 1 }, (_, s): Point => {
    const at = all.length ? low + ((high - low) * s) / SECTIONS : 0;
    return shape && shape.points.length > 1 ? pointAlong(shape.points, at) : (middle.map((v, k) => (k === axis ? at : v)) as Point);
  });
  // Which way the back is: how far the muscles are from the center line there, the back's one way and the belly's the other.
  const up: Point = [0, 0, 0];
  sides.forEach((side, i) =>
    side.forEach((n, j) => {
      const c = line[Math.round(placed[i]![j]!.at * SECTIONS)]!;
      for (const k of [0, 1, 2] as const) up[k] += ((i === 0 ? 1 : -1) * (n.position[k]! - c[k])) / side.length;
    }),
  );
  const length = Math.hypot(...up);
  return { back: placed[0]!, belly: placed[1]!, line, up: length > 0 ? (up.map((v) => v / length) as Point) : [0, 1, 0] };
}

/** One side's muscles: how hard each pulls, and how that adds up in each section. */
class Side {
  /** Each muscle's recent rate, Hz, times its strength. */
  readonly pull: Float64Array;
  private readonly order = new Map<number, number>();
  /** Each section's muscles and their shares, which add up to 1. */
  private readonly shares: { muscle: number; share: number }[][];

  private readonly strengths: number[];

  constructor(muscles: Muscle[]) {
    this.strengths = muscles.map((m) => m.strength ?? 1);
    this.pull = new Float64Array(muscles.length);
    muscles.forEach((m, i) => this.order.set(m.index, i));
    // A section goes by the muscles near it: within about the distance between neighbors, and at least the nearest one.
    this.shares = Array.from({ length: SECTIONS }, (_, s) => {
      const at = (s + 0.5) / SECTIONS;
      const away = muscles.map((m) => Math.abs(m.at - at));
      const width = Math.max(0.03, Math.min(...away));
      const weights = away.map((d) => Math.exp(-((d / width) ** 2) / 2));
      const sum = weights.reduce((a, b) => a + b, 0);
      return weights.flatMap((w, muscle) => (w / sum > 0.001 ? [{ muscle, share: w / sum }] : []));
    });
  }

  fade(by: number) {
    for (let i = 0; i < this.pull.length; i++) this.pull[i]! *= by;
  }

  spike(index: number, amount: number) {
    const i = this.order.get(index);
    if (i !== undefined) this.pull[i]! += amount * this.strengths[i]!;
  }

  sections(): number[] {
    return this.shares.map((list) => list.reduce((sum, { muscle, share }) => sum + this.pull[muscle]! * share, 0));
  }
}

/** The part of a frame that the body goes by. */
export interface Pulls {
  t0Ms: number;
  t1Ms: number;
  /** The neuron of every spike, and (when known) when it was, ms. */
  neurons: ArrayLike<number>;
  times?: ArrayLike<number>;
}

export class Body {
  private readonly back: Side;
  private readonly belly: Side;
  private now: number | null = null;
  /** How much each section bends, radians over the body's length: above 0 toward the back. */
  readonly bend = new Float64Array(SECTIONS);
  /** How hard each section's muscles pull, as rates in Hz (of muscles of the usual strength). */
  backHz: number[] = Array<number>(SECTIONS).fill(0);
  bellyHz: number[] = Array<number>(SECTIONS).fill(0);

  constructor(
    muscles: { back: Muscle[]; belly: Muscle[] },
    private readonly strength = 1,
    private readonly motion: BodyMotion = USUAL_MOTION,
  ) {
    this.back = new Side(muscles.back);
    this.belly = new Side(muscles.belly);
  }

  /** How hard each muscle pulls, of the back and of the belly, as {@link backHz}. */
  get pulls(): [Float64Array, Float64Array] {
    return [this.back.pull, this.belly.pull];
  }

  /** Goes on from where another one is, of the same muscles. */
  continue(from: Body) {
    if (from === this || from.back.pull.length !== this.back.pull.length || from.belly.pull.length !== this.belly.pull.length) return;
    this.back.pull.set(from.back.pull);
    this.belly.pull.set(from.belly.pull);
    this.bend.set(from.bend);
    [this.backHz, this.bellyHz] = [from.backHz, from.bellyHz];
    this.now = from.now;
  }

  add({ t0Ms, t1Ms, neurons, times }: Pulls) {
    const { pullMs, followMs, fullDifferenceHz, mostBend } = this.motion;
    // Time went back (a new run, or a replay from an earlier place): straight again.
    // (Not a little back: the last frame of a run may end a few ms before the one before it did.)
    if (this.now !== null && t1Ms < this.now - RESTART_MS) {
      this.back.fade(0);
      this.belly.fade(0);
      this.bend.fill(0);
      this.now = null;
    }
    const now = Math.max(t1Ms, this.now ?? t1Ms);
    const passed = now - (this.now ?? t0Ms);
    this.now = now;
    const fade = Math.exp(-passed / pullMs);
    this.back.fade(fade);
    this.belly.fade(fade);
    for (let i = 0; i < neurons.length; i++) {
      const amount = (1000 / pullMs) * Math.exp(-Math.max(0, now - (times ? times[i]! : (t0Ms + t1Ms) / 2)) / pullMs);
      this.back.spike(neurons[i]!, amount);
      this.belly.spike(neurons[i]!, amount);
    }
    this.backHz = this.back.sections();
    this.bellyHz = this.belly.sections();
    const follow = 1 - Math.exp(-passed / followMs);
    for (let s = 0; s < SECTIONS; s++) {
      const to = mostBend * Math.tanh((this.strength * (this.backHz[s]! - this.bellyHz[s]!)) / fullDifferenceHz);
      this.bend[s]! += (to - this.bend[s]!) * follow;
    }
  }
}

/** The bodies of views that are gone, by the frames that they followed and their view's name. */
const left = new WeakMap<object, Map<string, Body>>();

/** Keeps a view's body for the next view of the same name, as when the 3D view goes to the full window and back: a stopped
 *  run has no more spikes to bend a new one. */
export function leaveBody(frames: object, view: string, body: Body): void {
  let bodies = left.get(frames);
  if (!bodies) left.set(frames, (bodies = new Map()));
  bodies.set(view, body);
}

/** Lets a view's body go on from the one that its last view left, if there was one for these frames. */
export function resumeBody(frames: object, view: string, body: Body): void {
  const last = left.get(frames)?.get(view);
  if (last) body.continue(last);
}

/** A point of the body's center line, and the direction the body goes there (radians). */
export interface Place {
  x: number;
  y: number;
  angle: number;
}

/** The center line of a body 1 long that bends like this: `y` up, toward the back when it lies straight. Where it is and
 *  how it's turned isn't known (nothing holds or pushes it), so it's centered and level on average. */
export function centerLine(bend: ArrayLike<number>): Place[] {
  const step = 1 / bend.length;
  const angles = [0];
  for (let i = 0; i < bend.length; i++) angles.push(angles[i]! + bend[i]! * step);
  const level = angles.reduce((a, b) => a + b, 0) / angles.length;
  const line: Place[] = [{ x: 0, y: 0, angle: angles[0]! - level }];
  for (let i = 1; i < angles.length; i++) {
    const last = line[i - 1]!;
    const middle = (angles[i - 1]! + angles[i]!) / 2 - level;
    line.push({ x: last.x + Math.cos(middle) * step, y: last.y + Math.sin(middle) * step, angle: angles[i]! - level });
  }
  const middle = (key: "x" | "y") => (Math.min(...line.map((p) => p[key])) + Math.max(...line.map((p) => p[key]))) / 2;
  const [cx, cy] = [middle("x"), middle("y")];
  return line.map((p) => ({ ...p, x: p.x - cx, y: p.y - cy }));
}

/** Half the body's thickness at each point of its center line, in body lengths: rounded ends, widest in the middle. */
export const halfWidth = (at: number): number => 0.034 * Math.max(0, Math.sin(Math.PI * Math.min(1, Math.max(0, at)))) ** 0.4;
