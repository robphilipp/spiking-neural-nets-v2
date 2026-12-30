import { describe, expect, it } from "vitest";
import * as THREE from "three";
import { Bend3D } from "../src/bend3d";
import { SECTIONS } from "../src/body";
import { FILLS, fitDistance, roomToBend } from "../src/fitView";

const ahead = new THREE.Vector3(0, 0, 1);
const middle = new THREE.Vector3();
/** How much of the view's width and height the points take up, seen from there (1: just up to the edge). */
function filled(points: ArrayLike<number>, center: THREE.Vector3, direction: THREE.Vector3, aspect: number, distance: number) {
  const camera = new THREE.PerspectiveCamera(45, aspect, 0.1, 1e6);
  camera.position.copy(center).addScaledVector(direction.clone().normalize(), distance);
  camera.lookAt(center);
  camera.updateMatrixWorld();
  let [x, y] = [0, 0];
  for (let i = 0; i < points.length; i += 3) {
    const v = new THREE.Vector3(points[i], points[i + 1], points[i + 2]).project(camera);
    [x, y] = [Math.max(x, Math.abs(v.x)), Math.max(y, Math.abs(v.y))];
  }
  return { x, y };
}

describe("fitting a network into a view", () => {
  const long = [-300, 0, 0, 300, 0, 0, 0, 20, 5, 0, -20, -5];
  it("fills the width with a long one, and the height with a tall one", () => {
    const wide = filled(long, middle, ahead, 2.5, fitDistance(long, middle, ahead, 45, 2.5));
    expect(wide.x).toBeCloseTo(FILLS, 5);
    expect(wide.y).toBeLessThan(FILLS);
    const tall = [0, -300, 0, 0, 300, 0];
    expect(filled(tall, middle, ahead, 2.5, fitDistance(tall, middle, ahead, 45, 2.5)).y).toBeCloseTo(FILLS, 5);
    // In a narrow view it has to be further away.
    expect(fitDistance(long, middle, ahead, 45, 0.5)).toBeGreaterThan(fitDistance(long, middle, ahead, 45, 2.5) * 4);
  });
  it("keeps every point in view, seen at an angle and wherever it is", () => {
    const center = new THREE.Vector3(50, -20, 10);
    const direction = new THREE.Vector3(0.3, -0.2, 1.4);
    const points = Array.from({ length: 300 }, (_, i) => center.getComponent(i % 3) + 100 * Math.sin(i * 12.9898));
    for (const aspect of [0.6, 1, 2.8]) {
      const seen = filled(points, center, direction, aspect, fitDistance(points, center, direction, 45, aspect));
      expect(Math.max(seen.x, seen.y)).toBeCloseTo(FILLS, 5);
    }
  });
  it("leaves room around the points", () => {
    expect(fitDistance(long, middle, ahead, 45, 2.5, 10)).toBeGreaterThan(fitDistance(long, middle, ahead, 45, 2.5));
    expect(fitDistance([0, 0, 0], middle, ahead, 45, 2.5, 1)).toBeGreaterThan(2); // a single neuron
  });
  it("leaves room to bend, up and down, but a body that doesn't bend needs none", () => {
    const line = Array.from({ length: SECTIONS + 1 }, (_, i): [number, number, number] => [(i * 600) / SECTIONS - 300, 0, 0]);
    const body = { line, up: [0, 1, 0] as [number, number, number] };
    const points = line.flat();
    const highest = (most: number) => {
      const room = roomToBend(points, body, most);
      expect(Array.from(room.slice(0, points.length))).toEqual(Array.from(Float32Array.from(points)));
      const ys = room.filter((_, i) => i % 3 === 1);
      return [Math.max(...ys), -Math.min(...ys)];
    };
    const [up, down] = highest(8);
    expect(up).toBeGreaterThan(50);
    expect(up).toBeLessThan(300);
    expect(down! / up!).toBeCloseTo(1, 1);
    expect(highest(0)[0]).toBeCloseTo(0, 3);
    // Any curl fits in, however tight.
    const room = roomToBend(points, body, 8);
    const tallest = Math.max(...room.filter((_, i) => i % 3 === 1));
    for (let bend = 1; bend <= 8; bend++) {
      const b = new Bend3D(body);
      b.set(new Float64Array(SECTIONS).fill(bend));
      for (const p of line) expect(Math.abs(b.move(p, b.placeOf(p))[1]!)).toBeLessThan(tallest * 1.01);
    }
  });
});
