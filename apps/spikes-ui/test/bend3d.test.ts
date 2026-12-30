import { describe, expect, it } from "vitest";
import * as THREE from "three";
import { Bend3D, bendable } from "../src/bend3d";
import { centerLine, placeBody, SECTIONS } from "../src/body";
import { glass, tubeGeometry } from "../src/tubeGeometry";
import { parseView, serializeView } from "../src/chartView";

type Point = [number, number, number];
const L = 600;
const straight = { line: Array.from({ length: SECTIONS + 1 }, (_, i): Point => [(i * L) / SECTIONS, 0, 0]), up: [0, 1, 0] as Point };
const distance = (a: ArrayLike<number>, b: ArrayLike<number>) => Math.hypot(a[0]! - b[0]!, a[1]! - b[1]!, a[2]! - b[2]!);
const moved = (b: Bend3D, p: Point) => Array.from(b.move(p, b.placeOf(p)));

describe("placing the body", () => {
  it("finds its center line along the shape, and which way its back is", () => {
    const shape = { type: "tube" as const, points: [[0, 0, 0], [0, 100, 0], [100, 100, 0]] as Point[], radii: [10, 10, 10] };
    const at = (index: number, position: Point) => ({ index, position });
    const b = placeBody([at(0, [0, 0, 8]), at(1, [100, 100, 8])], [at(2, [0, 0, -8]), at(3, [100, 100, -8])], shape);
    expect(b.line[0]).toEqual([0, 0, 0]);
    expect(b.line[SECTIONS / 2]).toEqual([0, 100, 0]);
    expect(b.line[SECTIONS]).toEqual([100, 100, 0]);
    expect(b.up).toEqual([0, 0, 1]);
  });
  it("goes straight along the longest side without a shape", () => {
    const b = placeBody([{ index: 0, position: [0, 10, 0] }, { index: 1, position: [100, 10, 0] }], [{ index: 2, position: [50, -10, 0] }]);
    expect(b.line[0]).toEqual([0, 0, 0]);
    expect(b.line[SECTIONS]).toEqual([100, 0, 0]);
    expect(b.up[1]).toBeCloseTo(1);
  });
});

describe("bending in 3D", () => {
  it("leaves everything in place at rest, and with a bend of 0", () => {
    const b = new Bend3D(straight);
    for (const p of [[0, 5, 5], [333, -12, 7], [-40, 0, 3]] as Point[]) {
      expect(distance(moved(b, p), p)).toBeLessThan(1e-3);
      b.set(new Float64Array(SECTIONS));
      expect(distance(moved(b, p), p)).toBeLessThan(1e-3);
      b.rest();
    }
  });
  it("bends as the body chart does, toward the back", () => {
    const bend = Float64Array.from({ length: SECTIONS }, (_, i) => 6 * Math.sin(i / 8));
    const b = new Bend3D(straight);
    b.set(bend);
    const flat = centerLine(bend);
    for (const i of [0, 13, 30, 60]) {
      const p = moved(b, straight.line[i]!);
      expect(p[0]! - L / 2).toBeCloseTo(flat[i]!.x * L, 0);
      expect(p[1]!).toBeCloseTo(flat[i]!.y * L, 0);
      expect(p[2]!).toBeCloseTo(0);
    }
    b.set(new Float64Array(SECTIONS).fill(4));
    // Toward the back is up: both ends above the middle.
    expect(moved(b, [0, 0, 0])[1]).toBeGreaterThan(moved(b, [L / 2, 0, 0])[1]! + 50);
  });
  it("keeps the line's length, and each neuron's distance from it", () => {
    // (At rest it's curved already.)
    const curved = { line: straight.line.map(([x]): Point => [x, 40 * Math.sin(x / 90), 0]), up: [0, 1, 0] as Point };
    const b = new Bend3D(curved);
    b.set(new Float64Array(SECTIONS).fill(7));
    const now = curved.line.map((p) => moved(b, p));
    for (let i = 1; i <= SECTIONS; i++) expect(distance(now[i]!, now[i - 1]!)).toBeCloseTo(distance(curved.line[i]!, curved.line[i - 1]!), 1);
    for (const z of [-20, 20]) {
      const c = curved.line[25]!;
      expect(distance(moved(b, [c[0], c[1], z]), now[25]!)).toBeCloseTo(20, 1);
    }
  });
  it("cuts lines so that they follow, and keeps their ends on the neurons", () => {
    const b = new Bend3D(straight);
    const [from, to]: [Point, Point] = [[10, 5, 0], [590, -5, 0]];
    expect(b.cut([from, to]).length).toBeGreaterThan(30);
    b.set(new Float64Array(SECTIONS).fill(6));
    const path = b.path([from, to]);
    expect(distance(path[0]!, moved(b, from))).toBeLessThan(1e-3);
    expect(distance(path.at(-1)!, moved(b, to))).toBeLessThan(1e-3);
    // Inside a body of radius 10, all along.
    const line = straight.line.map((p) => moved(b, p));
    for (const p of path) expect(Math.min(...line.map((c) => distance(p, c)))).toBeLessThan(10);
  });
  it("draws what's bent by each vertex's place", () => {
    const b = new Bend3D(straight);
    const places = b.places([0, 3, 0, 300, 0, 9]);
    expect(Array.from(places.array)).toEqual([0, SECTIONS / 2]);
    const m = bendable(glass("#888"), b);
    expect(m.vertexShader).toContain("modelViewMatrix * vec4(bentAlong(vec4(position, 1.0)), 1.0)");
    expect(m.vertexShader).toContain("normalMatrix * bentAlong(vec4(normal, 0.0))");
    expect(m.uniforms.bendRows!.value).toBe(b.rows);
    expect(THREE.ShaderChunk.begin_vertex).toContain("transformed");
  });
  it("a finer tube has the same surface", () => {
    const args = [[[0, 0, 0], [100, 20, 0], [200, 0, 0]] as Point[], [10, 20, 10]] as const;
    const [coarse, fine] = [tubeGeometry(...args), tubeGeometry(...args, 4)];
    const count = (g: THREE.BufferGeometry) => g.getAttribute("position").count / 41;
    expect(count(fine)).toBe((count(coarse) - 1) * 4 + 1);
    for (const g of [coarse, fine]) g.computeBoundingBox();
    expect(fine.boundingBox!.min.distanceTo(coarse.boundingBox!.min)).toBeLessThan(1e-3);
  });
});

describe("a 3D view that bends, in a layout", () => {
  const view = (more: string) => parseView(`name = "a"\n[[chart]]\ntype = "network3d"\n${more}`);
  it("reads and writes its muscles", () => {
    const v = view('back = { prefix = "MD" }\nbelly = { prefix = "MV" }\nbend = 0.5\nbending = false');
    expect(v.charts[0]).toMatchObject({ body: { back: { match: { pattern: "MD" } }, bend: 0.5 }, bending: false });
    expect(parseView(serializeView(v))).toEqual(v);
    expect(view("").charts[0]).toMatchObject({ bending: true });
    expect(view("").charts[0]).not.toHaveProperty("body");
  });
  it("needs both sides", () => {
    expect(() => view('back = { prefix = "MD" }')).toThrow("chart[1]: needs both back and belly");
    expect(view("bend = 2").charts[0]).toMatchObject({ body: { bend: 2 } }); // (with the network's own muscles)
  });
});
