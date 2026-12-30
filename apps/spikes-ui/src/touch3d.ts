// Touching a body in the 3D view: which place of it is under the pointer, as it's drawn now, and which neurons feel a touch
// there (their `touch` in the network file). Places are distances along the body's center line from its start (its head), µm.
// See touch.ts for how the touch gets to the neurons.

import type { Network } from "@spikes/client";
import * as THREE from "three";
import type { Bend3D } from "./bend3d";
import { along, type PlacedBody } from "./body";

type Point = [number, number, number];

/** The body is looked for at this many places along its center line, each a ball as wide as the body there. */
const PLACES = 200;
/** How thick a body without a shape is, as a part of its length: half of it, as in the body chart. */
const HALF_WIDTH = 0.034;

/** A neuron that feels a touch between two places of the body. */
export interface Feeler {
  neuron: number;
  from: number;
  to: number;
}

/** The neurons of the network that feel a touch on this center line. Those whose position isn't known are left out. */
export function feelersOf(network: Pick<Network, "neurons" | "body">, line: Point[]): Feeler[] {
  const feelers: Feeler[] = [];
  for (const { aheadUm, behindUm, members } of network.body?.touch ?? [])
    for (const [first, end] of members)
      for (let neuron = first; neuron < end; neuron++) {
        const position = network.neurons.at(neuron)?.position;
        if (!position) continue;
        const at = along(line, position);
        feelers.push({ neuron, from: at - aheadUm, to: at + behindUm });
      }
  return feelers;
}

/** A place of the body, where it is now: its center, the direction the body goes there (length 1), and how thick it is. */
export interface TouchedPlace {
  center: THREE.Vector3;
  direction: THREE.Vector3;
  radius: number;
}

export class TouchBody {
  readonly feelers: Feeler[];
  private readonly places: { at: number; rest: Point; radius: number; station: number }[] = [];

  constructor(
    network: Pick<Network, "neurons" | "body" | "shape">,
    placed: Pick<PlacedBody, "line">,
    private readonly space: Bend3D,
  ) {
    const shape = network.shape && network.shape.points.length > 1 ? network.shape : null;
    const line: Point[] = shape ? shape.points : placed.line;
    this.feelers = feelersOf(network, line);
    const lengths = [0];
    for (let i = 1; i < line.length; i++) lengths.push(lengths[i - 1]! + Math.hypot(...line[i]!.map((v, k) => v - line[i - 1]![k]!)));
    const length = lengths.at(-1)!;
    for (let p = 0, i = 1; p <= PLACES; p++) {
      const at = (length * p) / PLACES;
      while (i < line.length - 1 && lengths[i]! < at) i++;
      const f = Math.min(1, (at - lengths[i - 1]!) / Math.max(lengths[i]! - lengths[i - 1]!, 1e-9));
      const mix = (a: number, b: number) => a + f * (b - a);
      const rest = line[i]!.map((v, k) => mix(line[i - 1]![k]!, v)) as Point;
      const radius = shape ? mix(shape.radii[i - 1]!, shape.radii[i]!) : length * HALF_WIDTH;
      this.places.push({ at, rest, radius, station: space.placeOf(rest) });
    }
  }

  private center(i: number): THREE.Vector3 {
    const { rest, station } = this.places[i]!;
    return new THREE.Vector3(...(this.space.move(rest, station) as Point));
  }

  /** The place of the body that a ray meets, if any: the one whose middle it comes nearest to, for how thick the body is.
   *  `least` says how thick the body counts at the least at a distance from the ray's start, so that a thin end can be met too. */
  hit(ray: THREE.Ray, least: (distance: number) => number = () => 0): number | undefined {
    let best = 1;
    let found: number | undefined;
    this.places.forEach(({ at, radius }, i) => {
      const center = this.center(i);
      const ahead = center.clone().sub(ray.origin).dot(ray.direction);
      if (ahead <= 0) return;
      const away = ray.distanceToPoint(center) / Math.max(radius, least(ahead), 1e-9);
      if (away <= best) {
        best = away;
        found = at;
      }
    });
    return found;
  }

  /** The neurons that feel a touch at this place, whichever side it's on. */
  feel(at: number): number[] {
    return this.feelers.filter((f) => f.from <= at && at <= f.to).map((f) => f.neuron);
  }

  /** Where a place of the body is now. */
  now(at: number): TouchedPlace {
    const last = this.places.length - 1;
    const i = Math.min(last, Math.max(0, Math.round((at / Math.max(this.places[last]!.at, 1e-9)) * last)));
    const direction = this.center(Math.min(i + 1, last)).sub(this.center(Math.max(i - 1, 0)));
    return { center: this.center(i), direction: direction.lengthSq() > 0 ? direction.normalize() : new THREE.Vector3(1, 0, 0), radius: this.places[i]!.radius };
  }
}
