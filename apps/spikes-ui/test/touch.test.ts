import * as THREE from "three";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { Bend3D } from "../src/bend3d";
import { SECTIONS } from "../src/body";
import { TouchBody } from "../src/touch3d";
import { LEAST_MS, TOUCH_SENSOR, TouchInput } from "../src/touch";

const neuron = (index: number, x: number, y = 5) => ({ index, name: `n${index}`, position: [x, y, 0] as [number, number, number], inhibitory: false, kind: "x", cell: 0 });
const reach = (aheadUm: number, behindUm: number, members: [number, number][], rateHz = 100) => ({ aheadUm, behindUm, rateHz, inputMv: 12, members });

/** A body from x = 0 (its head) to 1000, 40 thick, thin at the tail; muscles from 100 to 900. */
function body(touch = [reach(200, 0, [[0, 2]]), reach(0, 300, [[2, 3]])]) {
  const listed = [neuron(0, 500), neuron(1, 300, -5), neuron(2, 500)];
  const network = {
    neurons: { at: (i: number) => listed[i] },
    body: { pullMs: 1, followMs: 1, fullDifferenceHz: 1, mostBend: 1, muscles: [], touch },
    shape: { type: "tube" as const, points: [[0, 0, 0], [500, 0, 0], [1000, 0, 0]] as [number, number, number][], radii: [20, 20, 1] },
  };
  const line = Array.from({ length: SECTIONS + 1 }, (_, i): [number, number, number] => [100 + (800 * i) / SECTIONS, 0, 0]);
  const space = new Bend3D({ line, up: [0, 1, 0] });
  return { space, body: new TouchBody(network as never, { line }, space) };
}
const from = (x: number, y: number) => new THREE.Ray(new THREE.Vector3(x, y, 500), new THREE.Vector3(0, 0, -1));

it("a neuron feels its stretch of the body, ahead toward the head, whichever side it is on", () => {
  const { body: b } = body();
  expect(b.feel(50)).toEqual([]);
  expect(b.feel(150)).toEqual([1]);
  expect(b.feel(300)).toEqual([0, 1]);
  expect(b.feel(450)).toEqual([0]);
  expect(b.feel(700)).toEqual([2]);
  expect(b.feel(900)).toEqual([]);
});

it("the pointer finds the place of the body that it is on, also beyond the muscles", () => {
  const { body: b } = body();
  expect(b.hit(from(300, 12))).toBeCloseTo(300, 0);
  expect(b.hit(from(30, 0))).toBeCloseTo(30, 0);
  expect(b.hit(from(300, 25))).toBeUndefined();
  // Behind the viewer.
  expect(b.hit(new THREE.Ray(new THREE.Vector3(300, 0, 500), new THREE.Vector3(0, 0, 1)))).toBeUndefined();
  // The thin tail, only with some pixels' room.
  expect(b.hit(from(995, 5))).toBeUndefined();
  expect(b.hit(from(995, 5), () => 10)).toBeCloseTo(995, 0);
});

it("a bent body is touched where it is drawn", () => {
  const { body: b, space } = body();
  space.set(new Float64Array(SECTIONS).fill(6));
  const { center, direction, radius } = b.now(250);
  expect(Math.abs(center.y)).toBeGreaterThan(25);
  expect(direction.length()).toBeCloseTo(1);
  expect(radius).toBe(20);
  expect(b.hit(from(center.x, center.y))).toBeCloseTo(250, 0);
  expect(b.hit(from(250, 0))).toBeUndefined();
});

/** An engine that notes the samples it gets. */
function engine(fails = false) {
  const sent: { sensor: number; t0Ms: number; values: number[] }[] = [];
  const disconnected: number[] = [];
  const connectSensor = vi.fn(async (_session: number, _spec: unknown) => {
    if (fails) throw new Error("gone");
    const id = connectSensor.mock.calls.length;
    return { id, sendSamples: (t0: bigint, _dt: number, _n: number, values: ArrayLike<number>) => void sent.push({ sensor: id, t0Ms: Number(t0) / 1e6, values: Array.from(values) }), sendEvents: () => {}, disconnect: async () => void disconnected.push(id) };
  });
  return { sent, disconnected, connectSensor };
}
const touchNetwork = { body: { pullMs: 1, followMs: 1, fullDifferenceHz: 1, mostBend: 1, muscles: [], touch: [reach(1, 0, [[2, 4]]), reach(1, 0, [[7, 8]], 50)] } };
beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

it("a touch sends samples to those that feel it for as long as it is held", async () => {
  const { sent, disconnected, connectSensor } = engine();
  const touch = new TouchInput({ connectSensor } as never, 5, touchNetwork, () => {}, () => Date.now());
  expect(connectSensor).not.toHaveBeenCalled(); // (only once it's needed)
  touch.press([3]);
  await vi.advanceTimersByTimeAsync(1000);
  expect(connectSensor.mock.calls).toEqual([
    [5, { name: TOUCH_SENSOR, targets: [[2], [3]], encoding: { type: "rate", maxHz: 100, mv: 12 }, bufferWhilePaused: false }],
    [5, { name: TOUCH_SENSOR, targets: [[7]], encoding: { type: "rate", maxHz: 50, mv: 12 }, bufferWhilePaused: false }],
  ]);
  expect(sent.length).toBe(51);
  expect(new Set(sent.map((s) => JSON.stringify([s.sensor, s.values])))).toEqual(new Set(["[1,[0,1]]"]));
  expect(sent.every((s, i) => i === 0 || Math.abs(s.t0Ms - sent[i - 1]!.t0Ms - 20) < 0.01)).toBe(true);

  // It moves on: others feel it.
  touch.press([7]);
  await vi.advanceTimersByTimeAsync(100);
  expect(sent.at(-1)).toMatchObject({ sensor: 2, values: [1] });
  touch.release();
  const before = sent.length;
  await vi.advanceTimersByTimeAsync(500);
  expect(sent.length).toBeLessThanOrEqual(before + 1);
  // Again, with the same sensors.
  touch.press([2]);
  await vi.advanceTimersByTimeAsync(400);
  expect(sent.length).toBeGreaterThan(before + 15);
  expect(connectSensor).toHaveBeenCalledTimes(2);
  touch.close();
  expect(disconnected).toEqual([1, 2]);
  const last = sent.length;
  await vi.advanceTimersByTimeAsync(500);
  expect(sent.length).toBe(last);
});

it("a click is a touch of a set length in the simulation, whatever its speed", async () => {
  for (const [speed, ms] of [[1, LEAST_MS], [2, LEAST_MS / 2], [0.01, 2000]] as const) {
    const { sent, connectSensor } = engine();
    const touch = new TouchInput({ connectSensor } as never, 5, touchNetwork, () => {}, () => Date.now());
    touch.press([2]);
    touch.release(speed); // (before it's even connected)
    await vi.advanceTimersByTimeAsync(5000);
    expect(Math.abs(sent.length * 20 - ms), `at ${speed}`).toBeLessThanOrEqual(20);
    touch.close();
  }
});

it("a page that is busy for a while sends all that is due", async () => {
  const { sent, connectSensor } = engine();
  let now = 0;
  const touch = new TouchInput({ connectSensor } as never, 5, touchNetwork, () => {}, () => now);
  touch.press([2]);
  for (let i = 0; i < 5; i++) {
    now += 200;
    await vi.advanceTimersByTimeAsync(20);
  }
  expect(sent.length).toBeGreaterThanOrEqual(40);
  // After a long pause of the page, it goes on from there.
  now += 60_000;
  const before = sent.length;
  await vi.advanceTimersByTimeAsync(20);
  expect(sent.length).toBe(before + 1);
  touch.close();
});

it("says so when the engine doesn't take it, and tries again with the next one", async () => {
  const { connectSensor } = engine(true);
  const errors: string[] = [];
  const touch = new TouchInput({ connectSensor } as never, 5, touchNetwork, (e) => errors.push(e), () => Date.now());
  touch.press([2]);
  await vi.advanceTimersByTimeAsync(50);
  expect(errors).toEqual(["The touch didn't get to the network: gone"]);
  touch.release();
  touch.press([2]);
  await vi.advanceTimersByTimeAsync(50);
  expect(errors.length).toBe(2);
});
