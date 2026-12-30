import { describe, expect, it } from "vitest";
import * as THREE from "three";
import { Bend3D } from "../src/bend3d";
import { FULL_COLOR_HZ, placeBody } from "../src/body";
import { Muscles3D, stripsOf } from "../src/muscles3d";

type Point = [number, number, number];
// Four rows of 5, each 100 µm after the last one: the back's at y = 10 and the belly's at -10, on the left and the right.
const row = (first: number, y: number, z: number) => Array.from({ length: 5 }, (_, i) => ({ index: first + i, position: [i * 100, y, z] as Point }));
const [back, belly] = [
  [...row(0, 10, 10), ...row(5, 10, -10)],
  [...row(10, -10, 10), ...row(15, -10, -10)],
];
const all = [...back, ...belly];
const shape = { type: "tube" as const, points: [[0, 0, 0], [400, 0, 0]] as Point[], radii: [40, 40] };
const make = (withShape = true) => {
  const placed = placeBody(back, belly, withShape ? shape : null);
  const bend = new Bend3D(placed);
  return { placed, bend, muscles: new Muscles3D(placed, (i) => all[i]!.position, withShape ? shape : null, bend) };
};
const EACH = 130; // (a strip's vertices)
const points = (m: Muscles3D, strip: number) => {
  const p = m.mesh.geometry.getAttribute("position").array;
  return Array.from({ length: EACH }, (_, i): Point => [p[(strip * EACH + i) * 3]!, p[(strip * EACH + i) * 3 + 1]!, p[(strip * EACH + i) * 3 + 2]!]);
};
const span = (ps: Point[], k: number) => Math.max(...ps.map((p) => p[k]!)) - Math.min(...ps.map((p) => p[k]!));
const pulling = (which: number, hz: number): { pulls: [Float64Array, Float64Array] } => ({ pulls: [Float64Array.from({ length: 10 }, (_, i) => (i === which ? hz : 0)), new Float64Array(10)] });

describe("the muscles in the 3D view", () => {
  it("reach halfway to their neighbors in the same row, not to the one across", () => {
    const { placed } = make();
    const strips = stripsOf(placed.back, back.map((n) => n.position), placed, 0);
    expect(strips[2]!.from).toBeCloseTo(0.375);
    expect(strips[2]!.to).toBeCloseTo(0.625);
    expect([strips[0]!.from, strips[0]!.to]).toEqual([0, expect.closeTo(0.125)]); // (not beyond the body's end)
    expect(strips[7]!.from).toBeCloseTo(0.375);
    // The two rows are either side of the back's middle.
    expect(strips[2]!.angle).toBeCloseTo(-strips[7]!.angle);
    expect(Math.abs(strips[2]!.angle)).toBeCloseTo(Math.PI / 4, 2);
  });
  it("lie inside the wall, on their own side", () => {
    const { muscles } = make();
    muscles.set({ pulls: [new Float64Array(10).fill(1000), new Float64Array(10).fill(1000)] }); // (as thick as they get)
    all.forEach((n, i) => {
      for (const p of points(muscles, i)) {
        expect(Math.hypot(p[1], p[2])).toBeLessThan(40);
        expect(Math.hypot(p[1], p[2])).toBeGreaterThan(20);
        expect(Math.sign(p[1])).toBe(Math.sign(n.position[1]));
        expect(Math.sign(p[2])).toBe(Math.sign(n.position[2]));
      }
    });
  });
  it("get shorter, thicker and stronger in color as they pull, each by itself", () => {
    const { muscles } = make();
    const alpha = (strip: number) => muscles.mesh.geometry.getAttribute("color").getW(strip * EACH);
    const [before, other, faint] = [points(muscles, 2), points(muscles, 3), alpha(2)];
    expect(muscles.set(pulling(2, FULL_COLOR_HZ))).toBe(true);
    const after = points(muscles, 2);
    expect(span(after, 0) / span(before, 0)).toBeCloseTo(0.75, 1);
    expect(span(after, 1)).toBeGreaterThan(span(before, 1) * 1.3);
    expect(alpha(2)).toBeGreaterThan(faint * 3);
    expect(points(muscles, 3)).toEqual(other);
    expect(muscles.shown[0]).toEqual([0, 0, 1, 0, 0, 0, 0, 0, 0, 0]);
    // The same again changes nothing; at rest it's as before.
    expect(muscles.set(pulling(2, FULL_COLOR_HZ))).toBe(false);
    muscles.set(pulling(2, 0));
    expect(points(muscles, 2)).toEqual(before);
  });
  it("have their outsides outward", () => {
    const { muscles } = make();
    const { position, normal } = muscles.mesh.geometry.attributes as Record<string, THREE.BufferAttribute>;
    const index = muscles.mesh.geometry.getIndex()!;
    const v = (a: THREE.BufferAttribute, i: number) => new THREE.Vector3().fromBufferAttribute(a, index.getX(i));
    let [out, faces] = [0, 0];
    for (let i = 0; i < index.count; i += 3) {
      const face = v(position!, i + 1).sub(v(position!, i)).cross(v(position!, i + 2).sub(v(position!, i)));
      if (face.length() < 1e-3) continue; // (at the pointed ends)
      faces++;
      if (face.dot(v(normal!, i).add(v(normal!, i + 1)).add(v(normal!, i + 2))) > 0) out++;
    }
    expect(faces).toBeGreaterThan(1000);
    expect(out / faces).toBeGreaterThan(0.99);
  });
  it("need no shape, and no distance from the center line", () => {
    const { muscles } = make(false);
    for (const p of points(muscles, 2)) expect(p.every(Number.isFinite)).toBe(true);
    const line = [0, 1, 2, 3].map((i) => ({ index: i, position: [i * 100, 0, 0] as Point }));
    const placed = placeBody(line.slice(0, 2), line.slice(2));
    const m = new Muscles3D(placed, (i) => line[i]!.position, null, new Bend3D(placed));
    expect(Array.from(m.mesh.geometry.getAttribute("position").array).every(Number.isFinite)).toBe(true);
  });
});
