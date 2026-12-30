// The muscles of a body in the 3D view: strips along its back and its belly, just inside its wall. Each lies where its neuron
// is along and around the body, and reaches halfway to its neighbors in the same row. The harder it pulls, the stronger its
// color, and the shorter and thicker it gets. (How much is a choice, to be seen; it's not from measurements.)

import * as THREE from "three";
import { type Bend3D, bendable } from "./bend3d";
import { along, BACK_COLOR, BELLY_COLOR, type Body, FULL_COLOR_HZ, type Muscle, type PlacedBody, SECTIONS } from "./body";
import type { Shape } from "@spikes/client";

type Point = readonly [number, number, number];

/** Points around a strip, and rings along it (its two ends, points, are the first and the last one). */
const AROUND = 10;
const RINGS = 13;
/** Half a strip's width and thickness, as parts of its distance from the center line. */
const WIDTH = 0.34;
const THICKNESS = 0.1;
/** How far out it is, as a part of the way from the center line to the wall. */
const OUT = 0.84;
/** Muscles whose directions from the center line are this close (radians) are in the same row. */
const SAME_ROW = Math.PI / 6;
/** The part of its length that a strip fills, leaving a gap to the next one. */
const FILLED = 0.94;
/** A strip that pulls with all its color is this much shorter and thicker. */
const SHORTER = 0.25;
const THICKER = 0.5;
/** How solid it is at rest, and when it pulls with all its color. */
const FAINT = 0.16;
const SOLID = 0.85;

/** Where a muscle's strip is: from where to where along the body (0 to 1), in which direction from the center line (radians
 *  from the back's), and how far from the center line its neuron is. */
export interface Strip {
  from: number;
  to: number;
  angle: number;
  distance: number;
}

/** Directions across the body at each point of its center line: `up` to the back, `side` across. */
function frames(body: Pick<PlacedBody, "line" | "up">) {
  const line = body.line.map((p) => new THREE.Vector3(...p));
  const toBack = new THREE.Vector3(...body.up);
  let last = new THREE.Vector3(0, 1, 0);
  return line.map((at, i) => {
    const ahead = line[Math.min(i + 1, line.length - 1)]!.clone().sub(line[Math.max(i - 1, 0)]!).normalize();
    const up = toBack.clone().addScaledVector(ahead, -toBack.dot(ahead));
    if (up.lengthSq() > 1e-6) last = up.normalize(); // (else the line goes straight toward the back there)
    return { at, up: last, side: new THREE.Vector3().crossVectors(ahead, last) };
  });
}

/** The strips of one side's muscles (`angle` where a muscle on the center line goes). */
export function stripsOf(muscles: readonly Muscle[], positions: readonly Point[], body: Pick<PlacedBody, "line" | "up">, angle: number): Strip[] {
  const cross = frames(body);
  const strips = muscles.map(({ at }, i): Strip => {
    const { at: center, up, side } = cross[Math.round(at * SECTIONS)]!;
    const off = new THREE.Vector3(...positions[i]!).sub(center);
    const [u, s] = [off.dot(up), off.dot(side)];
    const distance = Math.hypot(u, s);
    return { from: at, to: at, angle: distance > 1e-6 ? Math.atan2(s, u) : angle, distance };
  });
  // The nearest muscle of the same row each way, looked for outward from each one in their order along the body.
  const order = muscles.map((_, i) => i).sort((a, b) => muscles[a]!.at - muscles[b]!.at);
  const gap = (from: number, step: 1 | -1) => {
    const me = order[from]!;
    for (let k = from + step; k >= 0 && k < order.length; k += step) {
      const other = order[k]!;
      const away = Math.abs(muscles[other]!.at - muscles[me]!.at);
      const turn = Math.abs(strips[other]!.angle - strips[me]!.angle);
      if (away > 1e-6 && Math.min(turn, 2 * Math.PI - turn) < SAME_ROW) return away;
    }
    return undefined;
  };
  order.forEach((me, k) => {
    const [before, after] = [gap(k, -1), gap(k, 1)];
    const at = muscles[me]!.at;
    strips[me]!.from = Math.max(0, at - (before ?? after ?? 0.1) / 2);
    strips[me]!.to = Math.min(1, at + (after ?? before ?? 0.1) / 2);
  });
  return strips;
}

/** The radius of the shape at the nearest place to a point. */
function radiusAt(shape: Shape, p: Point): number {
  let left = along(shape.points, p);
  for (let i = 1; i < shape.points.length; i++) {
    const [a, b] = [shape.points[i - 1]!, shape.points[i]!];
    const length = Math.hypot(b[0] - a[0], b[1] - a[1], b[2] - a[2]);
    if (left <= length) return shape.radii[i - 1]! + ((shape.radii[i]! - shape.radii[i - 1]!) * left) / Math.max(length, 1e-9);
    left -= length;
  }
  return shape.radii.at(-1)!;
}

export class Muscles3D {
  readonly mesh: THREE.Mesh<THREE.BufferGeometry, THREE.MeshLambertMaterial>;
  private readonly sides: Array<{ color: THREE.Color; strips: Strip[] }>;
  /** Of each vertex, 7 numbers: the point of its strip's middle line that it belongs to, how far it is off that, and its place
   *  along the body. */
  private readonly rest: Float32Array;
  /** Each strip's middle: a point and its place along the body. */
  private readonly middles: Float32Array;
  /** How hard each strip was pulling when it was last drawn (0 to 1). */
  private readonly drawn: Float32Array;

  /** `positionOf`: where a muscle's neuron is. */
  constructor(placed: PlacedBody, positionOf: (neuron: number) => Point, shape: Shape | null | undefined, bend: Bend3D) {
    const cross = frames(placed);
    const length = cross.reduce((sum, c, i) => sum + (i ? c.at.distanceTo(cross[i - 1]!.at) : 0), 0);
    const walls = shape && shape.points.length > 1 ? placed.line.map((p) => radiusAt(shape, p) * OUT) : null;
    this.sides = (
      [
        [BACK_COLOR, placed.back, 0],
        [BELLY_COLOR, placed.belly, Math.PI],
      ] as const
    ).map(([color, muscles, angle]) => ({ color: new THREE.Color(color), strips: stripsOf(muscles, muscles.map((m) => positionOf(m.index)), placed, angle) }));
    const strips = this.sides.flatMap((s) => s.strips);
    const each = AROUND * RINGS;
    this.rest = new Float32Array(strips.length * each * 7);
    this.middles = new Float32Array(strips.length * 4);
    this.drawn = new Float32Array(strips.length).fill(-1);
    const normals = new Float32Array(strips.length * each * 3);
    const index: number[] = [];

    /** The strip's middle line at a place along the body, the way out of the body there, and how far out it is. */
    const middleLine = (strip: Strip, at: number) => {
      const s = Math.min(at * SECTIONS, SECTIONS - 1e-6);
      const [a, b, f] = [cross[Math.floor(s)]!, cross[Math.floor(s) + 1]!, s % 1];
      const mix = (key: "at" | "up" | "side") => a[key].clone().lerp(b[key], f);
      const out = mix("up").normalize().multiplyScalar(Math.cos(strip.angle)).addScaledVector(mix("side").normalize(), Math.sin(strip.angle)).normalize();
      const wall = walls && walls[Math.floor(s)]! * (1 - f) + walls[Math.floor(s) + 1]! * f;
      const far = wall ?? Math.max(strip.distance, length * 0.03);
      return { point: mix("at").addScaledVector(out, far), out, far };
    };
    strips.forEach((strip, m) => {
      const middle = (strip.from + strip.to) / 2;
      const half = ((strip.to - strip.from) / 2) * FILLED;
      const center = middleLine(strip, middle);
      this.middles.set([...center.point.toArray(), middle * SECTIONS], m * 4);
      const first = m * each;
      for (let r = 0; r < RINGS; r++) {
        const t = -Math.cos((r / (RINGS - 1)) * Math.PI); // -1 to 1, with more rings near the ends
        const at = middle + t * half;
        const { point, out, far } = middleLine(strip, at);
        const ahead = middleLine(strip, Math.min(1, at + 0.002)).point.sub(middleLine(strip, Math.max(0, at - 0.002)).point).normalize();
        const across = new THREE.Vector3().crossVectors(ahead, out).normalize();
        const full = Math.max(0, 1 - t * t) ** 0.4; // blunt ends
        const [wide, thick] = [far * WIDTH * full, far * THICKNESS * full];
        for (let k = 0; k < AROUND; k++) {
          const v = first + r * AROUND + k;
          const [c, s] = [Math.cos((k / AROUND) * 2 * Math.PI), Math.sin((k / AROUND) * 2 * Math.PI)];
          const off = across.clone().multiplyScalar(c * wide).addScaledVector(out, s * thick);
          this.rest.set([point.x, point.y, point.z, off.x, off.y, off.z, at * SECTIONS], v * 7);
          const normal = across.clone().multiplyScalar(c * THICKNESS).addScaledVector(out, s * WIDTH).normalize();
          if (r === 0 || r === RINGS - 1) normal.copy(ahead).multiplyScalar(r ? 1 : -1);
          normals.set(normal.toArray(), v * 3);
          if (r + 1 < RINGS) {
            const next = first + r * AROUND + ((k + 1) % AROUND);
            index.push(v, v + AROUND, next, next, v + AROUND, next + AROUND);
          }
        }
      }
    });
    const vertices = strips.length * each;
    const geometry = new THREE.BufferGeometry()
      .setAttribute("position", new THREE.BufferAttribute(new Float32Array(vertices * 3), 3))
      .setAttribute("normal", new THREE.BufferAttribute(normals, 3))
      .setAttribute("color", new THREE.BufferAttribute(new Float32Array(vertices * 4), 4))
      .setAttribute("place", new THREE.BufferAttribute(new Float32Array(vertices), 1))
      .setIndex(index);
    this.mesh = new THREE.Mesh(geometry, bendable(new THREE.MeshLambertMaterial({ vertexColors: true, transparent: true, depthWrite: false }), bend));
    this.mesh.frustumCulled = false; // (bent, it may be in view where it isn't at rest)
    this.set(null);
  }

  /** Draws the muscles as hard as they pull in this body now (null: not at all). Whether that changed anything. */
  set(body: Pick<Body, "pulls"> | null): boolean {
    const { position, color, place } = this.mesh.geometry.attributes as Record<string, THREE.BufferAttribute>;
    const [p, c, at] = [position!.array, color!.array, place!.array];
    const each = AROUND * RINGS;
    let changed = false;
    let m = 0;
    this.sides.forEach(({ color: rgb, strips }, side) => {
      const pulls = body?.pulls[side];
      for (let i = 0; i < strips.length; i++, m++) {
        const pull = Math.min(1, (pulls?.[i] ?? 0) / FULL_COLOR_HZ);
        if (Math.abs(pull - this.drawn[m]!) < 0.004) continue; // (not to be seen)
        this.drawn[m] = pull;
        changed = true;
        const shorter = SHORTER * pull;
        const thicker = 1 + THICKER * pull;
        const alpha = FAINT + (SOLID - FAINT) * pull;
        for (let v = m * each; v < (m + 1) * each; v++) {
          for (let k = 0; k < 3; k++) {
            const on = this.rest[v * 7 + k]!;
            p[v * 3 + k] = on + (this.middles[m * 4 + k]! - on) * shorter + this.rest[v * 7 + 3 + k]! * thicker;
          }
          const rest = this.rest[v * 7 + 6]!;
          at[v] = rest + (this.middles[m * 4 + 3]! - rest) * shorter;
          c[v * 4] = rgb.r;
          c[v * 4 + 1] = rgb.g;
          c[v * 4 + 2] = rgb.b;
          c[v * 4 + 3] = alpha;
        }
      }
    });
    if (changed) for (const a of [position!, color!, place!]) a.needsUpdate = true;
    return changed;
  }

  /** How hard the back's and the belly's muscles are drawn to pull, each from 0 to 1. */
  get shown(): [number[], number[]] {
    const n = this.sides[0]!.strips.length;
    return [Array.from(this.drawn.slice(0, n)), Array.from(this.drawn.slice(n))];
  }

  dispose() {
    this.mesh.geometry.dispose();
    this.mesh.material.dispose();
  }
}
