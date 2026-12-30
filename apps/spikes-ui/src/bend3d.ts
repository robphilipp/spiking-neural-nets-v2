// Bends the 3D view's space along a body's center line, as its muscles pull (see body.ts): the neurons, the connections and the
// network's shape are carried along with the part of the line that they're next to. The neurons are moved here; the lines
// and the shape, with many more points, on the graphics card, by the same numbers (see `bendable`).

import * as THREE from "three";
import { type PlacedBody, SECTIONS } from "./body";

type Point = readonly [number, number, number];
/** The center line's points: one at the start of each section, and the last one's end. */
const STATIONS = SECTIONS + 1;
/** The place of something that isn't part of the body: it stays where it is. */
export const FIXED = -1;
/** A line is cut into pieces no longer than this part of the body, so that it can follow the bend. */
const PIECE = 1 / 40;

export class Bend3D {
  /** How each point of the center line moves what's next to it: 3 rows of 4 numbers each (a turn and a shift). */
  readonly rows = new Float32Array(STATIONS * 12);
  /** Whether it's bent at all now. */
  bent = false;
  private readonly line: THREE.Vector3[];
  /** The axis that each section turns around, to bend toward the back. */
  private readonly axes: THREE.Vector3[];
  private readonly axis = new THREE.Vector3();
  private readonly piece: number;
  /** Each section at rest, 7 numbers: its start, its way to the next one, and 1 / its length². (For speed: a network has many lines.) */
  private readonly sections = new Float64Array(SECTIONS * 7);

  constructor(body: Pick<PlacedBody, "line" | "up">) {
    this.line = body.line.map((p) => new THREE.Vector3(...p));
    const up = new THREE.Vector3(...body.up);
    let last = new THREE.Vector3(0, 0, 1);
    let length = 0;
    this.axes = this.line.slice(1).map((p, i) => {
      const start = this.line[i]!;
      const along = p.clone().sub(start);
      const square = along.lengthSq();
      this.sections.set([start.x, start.y, start.z, along.x, along.y, along.z, square > 0 ? 1 / square : 0], i * 7);
      length += along.length();
      const axis = along.cross(up);
      // (Where the line goes straight toward the back there's none: the one before.)
      if (axis.lengthSq() > 1e-12) last = axis.normalize();
      this.axis.add(last);
      return last;
    });
    if (this.axis.lengthSq() > 0) this.axis.normalize();
    this.piece = Math.max(length * PIECE, 1e-6);
    this.rest();
  }

  /** Straightens it: everything where the network has it. */
  rest(): void {
    this.rows.fill(0);
    for (let s = 0; s < STATIONS; s++) for (let k = 0; k < 3; k++) this.rows[s * 12 + k * 5] = 1;
    this.bent = false;
  }

  /** Bends it: `bend` as a {@link Body} has it, in radians over the body's length, on top of its shape at rest. Like in the body
   *  chart, it stays level on average and in the same place, as nothing says where it would go. */
  set(bend: ArrayLike<number>): void {
    let angle = 0;
    let level = 0;
    for (let i = 0; i < SECTIONS; i++) level += (angle += bend[i]! / SECTIONS);
    const turn = new THREE.Quaternion().setFromAxisAngle(this.axis, -level / STATIONS);
    const step = new THREE.Quaternion();
    const v = new THREE.Vector3();
    const at = new THREE.Vector3();
    const turns = [turn.clone()];
    const points = [at.clone()];
    for (let i = 0; i < SECTIONS; i++) {
      // (The section itself is turned by half of its bend.)
      step.setFromAxisAngle(this.axes[i]!, bend[i]! / SECTIONS / 2);
      turn.multiply(step);
      at.add(v.subVectors(this.line[i + 1]!, this.line[i]!).applyQuaternion(turn));
      turn.multiply(step);
      turns.push(turn.clone());
      points.push(at.clone());
    }
    // Its middle stays where it was.
    const middle = (list: THREE.Vector3[]) => new THREE.Box3().setFromPoints(list).getCenter(new THREE.Vector3());
    const shift = middle(this.line).sub(middle(points));
    const m = new THREE.Matrix4();
    for (let s = 0; s < STATIONS; s++) {
      // From the line's point at rest to where it is now, turned: x ↦ R(x − rest) + now.
      const e = m.makeRotationFromQuaternion(turns[s]!).elements;
      const rest = this.line[s]!;
      const now = points[s]!.add(shift);
      for (let k = 0; k < 3; k++) {
        const [a, b, c] = [e[k]!, e[4 + k]!, e[8 + k]!];
        this.rows.set([a, b, c, now.getComponent(k) - a * rest.x - b * rest.y - c * rest.z], (s * 3 + k) * 4);
      }
    }
    this.bent = true;
  }

  /** Where along the body a point is: the nearest place of the center line, in sections from its start. */
  placeOf(p: Point): number {
    return this.nearest(p[0], p[1], p[2]);
  }

  private nearest(x: number, y: number, z: number): number {
    const s = this.sections;
    let best = Infinity;
    let place = 0;
    for (let i = 0, k = 0; i < SECTIONS; i++, k += 7) {
      // (One by one, not taken out of an array: that's many times as slow.)
      const px = x - s[k]!;
      const py = y - s[k + 1]!;
      const pz = z - s[k + 2]!;
      const dx = s[k + 3]!;
      const dy = s[k + 4]!;
      const dz = s[k + 5]!;
      let f = (px * dx + py * dy + pz * dz) * s[k + 6]!;
      f = f < 0 ? 0 : f > 1 ? 1 : f;
      const ax = px - f * dx;
      const ay = py - f * dy;
      const az = pz - f * dz;
      const away = ax * ax + ay * ay + az * az;
      if (away < best) {
        best = away;
        place = i + f;
      }
    }
    return place;
  }

  /** Where a point is now, by its place along the body. */
  move([x, y, z]: Point, place: number, to: Float32Array | number[] = [0, 0, 0], offset = 0): Float32Array | number[] {
    const k = Math.min(Math.floor(place), SECTIONS - 1);
    const f = place - k;
    for (let c = 0; c < 3; c++) {
      let sum = 0;
      for (const [s, share] of [
        [k, 1 - f],
        [k + 1, f],
      ] as const) {
        const r = (s * 3 + c) * 4;
        sum += share * (this.rows[r]! * x + this.rows[r + 1]! * y + this.rows[r + 2]! * z + this.rows[r + 3]!);
      }
      to[offset + c] = sum;
    }
    return to;
  }

  /** A line cut into pieces short enough to follow the bend. */
  cut(path: readonly Point[]): Point[] {
    const out: Point[] = path.slice(0, 1);
    for (let i = 1; i < path.length; i++) {
      const [a, b] = [path[i - 1]!, path[i]!];
      const pieces = Math.max(1, Math.ceil(Math.hypot(b[0] - a[0], b[1] - a[1], b[2] - a[2]) / this.piece));
      for (let k = 1; k < pieces; k++) out.push([a[0] + ((b[0] - a[0]) * k) / pieces, a[1] + ((b[1] - a[1]) * k) / pieces, a[2] + ((b[2] - a[2]) * k) / pieces]);
      out.push(b);
    }
    return out;
  }

  /** A line as it is now. */
  path(path: readonly Point[]): Point[] {
    return this.cut(path).map((p) => this.move(p, this.placeOf(p)) as [number, number, number]);
  }

  /** Each vertex's place along the body, for a geometry drawn with a {@link bendable} material. */
  places(positions: ArrayLike<number>): THREE.BufferAttribute {
    const places = new Float32Array(positions.length / 3);
    for (let i = 0, k = 0; i < places.length; i++, k += 3) {
      const x = positions[k]!;
      const y = positions[k + 1]!;
      const z = positions[k + 2]!;
      // (A line's pieces each start where the last one ended.)
      const same = i > 0 && x === positions[k - 3] && y === positions[k - 2] && z === positions[k - 1];
      places[i] = same ? places[i - 1]! : this.nearest(x, y, z);
    }
    return new THREE.BufferAttribute(places, 1);
  }
}

const GLSL = `
attribute float place;
uniform vec4 bendRows[${STATIONS * 3}];
vec3 bendBy(int s, vec4 p) { return vec3(dot(bendRows[3 * s], p), dot(bendRows[3 * s + 1], p), dot(bendRows[3 * s + 2], p)); }
/** p: a point (w = 1), or a direction (w = 0). */
vec3 bentAlong(vec4 p) {
  if (place < 0.0) return p.xyz;
  int s = int(min(floor(place), ${SECTIONS - 1}.0));
  return mix(bendBy(s, p), bendBy(s + 1, p), place - float(s));
}
`;

/** Makes a material draw its geometry bent (each vertex by its `place`, see {@link Bend3D.places}): one of three's, or a shader
 *  with `position` and `normal` in the lines marked below. */
export function bendable<M extends THREE.Material>(material: M, bend: Bend3D): M {
  if (material instanceof THREE.ShaderMaterial) {
    material.uniforms.bendRows = { value: bend.rows };
    material.vertexShader =
      GLSL + material.vertexShader.replace("vec4(position, 1.0)", "vec4(bentAlong(vec4(position, 1.0)), 1.0)").replace("normalMatrix * normal", "normalMatrix * bentAlong(vec4(normal, 0.0))");
    return material;
  }
  material.onBeforeCompile = (shader) => {
    shader.uniforms.bendRows = { value: bend.rows };
    shader.vertexShader = GLSL + shader.vertexShader.replace("#include <begin_vertex>", "vec3 transformed = bentAlong(vec4(position, 1.0));").replace("#include <beginnormal_vertex>", "vec3 objectNormal = bentAlong(vec4(normal, 0.0));");
  };
  material.customProgramCacheKey = () => "bent";
  return material;
}
