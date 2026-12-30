import { describe, expect, it } from "vitest";
import * as THREE from "three";
import { tubeGeometry } from "../src/tubeGeometry";

type Point = [number, number, number];

/** The surface's points, and the way it faces at each. */
function surface(points: Point[], radii: number[]) {
  const g = tubeGeometry(points, radii);
  const [p, n] = [g.getAttribute("position"), g.getAttribute("normal")];
  return Array.from({ length: p.count }, (_, i) => ({ at: new THREE.Vector3().fromBufferAttribute(p, i), normal: new THREE.Vector3().fromBufferAttribute(n, i) }));
}

describe("tubeGeometry", () => {
  it("is a radius away from the center line, all around, with round ends", () => {
    for (const { at, normal } of surface([[0, 0, 0], [50, 0, 0], [100, 0, 0]], [10, 10, 10])) {
      const nearest = new THREE.Vector3(Math.min(100, Math.max(0, at.x)), 0, 0);
      expect(at.distanceTo(nearest)).toBeCloseTo(10, 4);
      expect(at.clone().sub(nearest).normalize().dot(normal)).toBeCloseTo(1, 4);
    }
    const g = tubeGeometry([[0, 0, 0], [100, 0, 0]], [10, 20]);
    g.computeBoundingBox();
    expect(g.boundingBox!.min.x).toBeCloseTo(-10, 4);
    expect(g.boundingBox!.max.x).toBeCloseTo(120, 4);
    expect(g.boundingBox!.max.y).toBeCloseTo(20, 0); // (between two rings of the end)
  });

  it("is the outline of the balls along the line, also where the radius changes fast", () => {
    // Narrow at both ends, where it widens faster than it gets longer: the first balls are inside the next ones.
    const n = 400;
    const line = Array.from({ length: n + 1 }, (_, i): Point => [(200 * i) / n, 0, 0]);
    const radii = line.map((_, i) => 40 * Math.max(0, Math.sin((Math.PI * i) / n)) ** 0.3);
    const all = surface(line, radii);
    for (const { at, normal } of all) {
      const outside = Math.min(...line.map(([x], i) => at.distanceTo(new THREE.Vector3(x, 0, 0)) - radii[i]!));
      expect(Math.abs(outside)).toBeLessThan(0.5);
      expect(normal.length()).toBeCloseTo(1, 4);
    }
    // So it reaches as far as they do: beyond the ends of the line.
    expect(Math.min(...all.map(({ at }) => at.x))).toBeCloseTo(Math.min(...line.map(([x], i) => x - radii[i]!)), 1);
    expect(surface([[5, 0, 0]], [3]).every(({ at }) => Math.abs(at.distanceTo(new THREE.Vector3(5, 0, 0)) - 3) < 1e-4)).toBe(true);
  });

  it("follows a bend without twisting, whichever way the line runs", () => {
    const bent = Array.from({ length: 60 }, (_, i): Point => [100 * Math.sin(i / 20), 100 * Math.cos(i / 20), i]);
    const all = surface(bent, bent.map(() => 5));
    expect(all.every(({ at, normal }) => Number.isFinite(at.length()) && Math.abs(normal.length() - 1) < 1e-5)).toBe(true);
    // Each point of a ring is close to the same one of the next ring (41 to a ring).
    for (let i = 0; i + 41 < all.length; i++) expect(all[i]!.at.distanceTo(all[i + 41]!.at)).toBeLessThan(8);
    // Straight along each axis works too.
    for (const end of [[9, 0, 0], [0, 9, 0], [0, 0, -9]] as Point[]) expect(surface([[0, 0, 0], end], [1, 1]).every(({ at }) => Number.isFinite(at.length()))).toBe(true);
  });
});
