import * as THREE from "three";
import { Bend3D } from "./bend3d";
import { SECTIONS } from "./body";

/** How much of the view the network fills, along its height or its width (whichever it reaches first). */
export const FILLS = 0.92;

/** How far from `center` a camera has to be, looking at it from `direction` (upright), for all points (x, y, z one after the
 *  other), each with `margin` around it, to fit in the view: `fov` is the camera's vertical angle in degrees, `aspect` the
 *  view's width / height. */
export function fitDistance(points: ArrayLike<number>, center: THREE.Vector3, direction: THREE.Vector3, fov: number, aspect: number, margin = 0): number {
  const back = direction.clone().normalize();
  const right = new THREE.Vector3(0, 1, 0).cross(back).normalize();
  const up = back.clone().cross(right);
  const tall = Math.tan(THREE.MathUtils.degToRad(fov / 2)) * FILLS;
  const wide = tall * aspect;
  let distance = margin + margin / Math.min(tall, wide);
  const p = new THREE.Vector3();
  for (let i = 0; i + 2 < points.length; i += 3) {
    p.set(points[i]! - center.x, points[i + 1]! - center.y, points[i + 2]! - center.z);
    const away = Math.max((Math.abs(p.dot(right)) + margin) / wide, (Math.abs(p.dot(up)) + margin) / tall);
    distance = Math.max(distance, p.dot(back) + margin + away);
  }
  return distance;
}

/** A body that curls into a C is tallest (or deepest) at this bend: bent more, its ends come back toward each other. In radians over its length. */
const TALLEST = 4.66;

/** The points, and where they get to as the body makes waves or curls up, bent up to `most` (in radians over its length): the
 *  room that a view needs for it. */
export function roomToBend(points: ArrayLike<number>, body: ConstructorParameters<typeof Bend3D>[0], most: number): Float32Array {
  const curl = Math.min(most, TALLEST);
  const shapes: Array<(s: number) => number> = [() => curl, () => -curl];
  // (One half curled up and the other straight, which then stands up.)
  for (const sign of [curl, -curl]) shapes.push((s) => (s < 0.5 ? sign * 2 : 0), (s) => (s < 0.5 ? 0 : sign * 2));
  for (let k = 0; k < 8; k++) shapes.push((s) => most * Math.sin(2 * Math.PI * (s + k / 8)));
  const space = new Bend3D(body);
  const places = space.places(points).array;
  const all = new Float32Array(points.length * (shapes.length + 1));
  all.set(points);
  shapes.forEach((shape, k) => {
    space.set(Float64Array.from({ length: SECTIONS }, (_, i) => shape(i / SECTIONS)));
    const from = points.length * (k + 1);
    for (let i = 0; i < places.length; i++) space.move([points[i * 3]!, points[i * 3 + 1]!, points[i * 3 + 2]!], places[i]!, all, from + i * 3);
  });
  return all;
}
