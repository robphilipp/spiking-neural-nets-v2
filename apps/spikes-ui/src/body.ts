// The body view's model: which way a body bends when the muscles along its back and its belly pull. A picture of what
// the muscles do, not a simulation of a body: no weight, no ground to push against, and nothing goes back to the
// network. The body view (components/BodyView.tsx) draws it.

import type { ListOf, Neuron, Shape } from "@spikes/client";

/** The body is drawn in this many sections. */
export const SECTIONS = 60;
/** How long a muscle keeps pulling after a spike, in simulated ms (its pull fades with this time constant). */
export const PULL_MS = 150;
/** How long the body takes to follow, in simulated ms. */
const FOLLOW_MS = 80;
/** One side firing this many Hz more than the other bends the body by about 3/4 of the most it can. */
const FULL_HZ = 25;
/** The most it bends, in radians over its whole length (a full circle is 2π). */
const MOST = 11;

type Placed = Pick<Neuron, "index" | "position">;
export interface Muscle {
  index: number;
  /** Its place along the body: 0 at one end, 1 at the other. */
  at: number;
}

/** Where along the line a point is, in the line's length so far: at the nearest point of the line. */
function along(points: Shape["points"], p: readonly number[]): number {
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

/** The muscles' places along the body: along the network's shape, if it has one, else along the longest side of the
 *  space they take up. The first and the last are at the ends. Those whose position isn't known are left out (in a big
 *  network, the engine lists only some). */
export function placeMuscles(back: ListOf<Placed> | Placed[], belly: ListOf<Placed> | Placed[], shape?: Shape | null): { back: Muscle[]; belly: Muscle[] } {
  const sides = [back, belly].map((side) => side.map((n) => n).flatMap(({ index, position }) => (position ? [{ index, position }] : [])));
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
  const placed = sides.map((side, i) => side.map(({ index }, j) => ({ index, at: high > low ? (raw[i]![j]! - low) / (high - low) : 0.5 })));
  return { back: placed[0]!, belly: placed[1]! };
}

/** One side's muscles: how hard each pulls, and how that adds up in each section. */
class Side {
  /** Each muscle's recent rate, Hz. */
  private readonly pull: Float64Array;
  private readonly order = new Map<number, number>();
  /** Each section's muscles and their shares, which add up to 1. */
  private readonly shares: { muscle: number; share: number }[][];

  constructor(muscles: Muscle[]) {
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
    if (i !== undefined) this.pull[i]! += amount;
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
  /** How hard each section's muscles pull, as rates in Hz. */
  backHz: number[] = Array<number>(SECTIONS).fill(0);
  bellyHz: number[] = Array<number>(SECTIONS).fill(0);

  constructor(
    muscles: { back: Muscle[]; belly: Muscle[] },
    private readonly strength = 1,
  ) {
    this.back = new Side(muscles.back);
    this.belly = new Side(muscles.belly);
  }

  add({ t0Ms, t1Ms, neurons, times }: Pulls) {
    // Time went back (a new run, or a replay from an earlier place): straight again.
    if (this.now !== null && t1Ms < this.now) {
      this.back.fade(0);
      this.belly.fade(0);
      this.bend.fill(0);
      this.now = null;
    }
    const passed = t1Ms - (this.now ?? t0Ms);
    this.now = t1Ms;
    const fade = Math.exp(-passed / PULL_MS);
    this.back.fade(fade);
    this.belly.fade(fade);
    for (let i = 0; i < neurons.length; i++) {
      const amount = (1000 / PULL_MS) * Math.exp(-Math.max(0, t1Ms - (times ? times[i]! : (t0Ms + t1Ms) / 2)) / PULL_MS);
      this.back.spike(neurons[i]!, amount);
      this.belly.spike(neurons[i]!, amount);
    }
    this.backHz = this.back.sections();
    this.bellyHz = this.belly.sections();
    const follow = 1 - Math.exp(-passed / FOLLOW_MS);
    for (let s = 0; s < SECTIONS; s++) {
      const to = MOST * Math.tanh((this.strength * (this.backHz[s]! - this.bellyHz[s]!)) / FULL_HZ);
      this.bend[s]! += (to - this.bend[s]!) * follow;
    }
  }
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
