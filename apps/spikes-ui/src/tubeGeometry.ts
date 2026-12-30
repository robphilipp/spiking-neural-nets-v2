// The surface of a tube with round ends, for the 3D view: rings around its center line, each turned from the one before no
// more than the line turns (so the surface isn't twisted), and a part of a ball at each end.
//
// The tube is all balls along its line together. Where it widens, a ball's surface isn't outermost right around its center but
// a little back from there, by how fast it widens: so its ring is tilted back by that.

import * as THREE from "three";

/** Points around a ring. */
const AROUND = 40;
/** Rings of an end's part of a ball. */
const CAP = 8;

/** The tube's places without those whose balls are inside a neighbor's, as at an end where it widens fast. */
function outermost(points: ReadonlyArray<readonly [number, number, number]>, radii: readonly number[]): Array<{ at: THREE.Vector3; r: number }> {
  const kept: Array<{ at: THREE.Vector3; r: number }> = [];
  points.forEach((p, i) => {
    const next = { at: new THREE.Vector3(...p), r: radii[i]! };
    const apart = (k: { at: THREE.Vector3 }) => k.at.distanceTo(next.at);
    while (kept.length && next.r - kept.at(-1)!.r >= apart(kept.at(-1)!)) kept.pop();
    if (!kept.length || kept.at(-1)!.r - next.r < apart(kept.at(-1)!)) kept.push(next);
  });
  return kept;
}

/** The surface of the tube with these center points and the radius at each. `steps`: how many bands to make of each band of the
 *  surface along the line (the same surface, with more vertices to bend it by). */
export function tubeGeometry(points: ReadonlyArray<readonly [number, number, number]>, radii: readonly number[], steps = 1): THREE.BufferGeometry {
  const balls = outermost(points, radii);
  const centers = balls.map((b) => b.at);
  const last = centers.length - 1;
  const ahead = centers.map((_, i) => centers[Math.min(i + 1, last)]!.clone().sub(centers[Math.max(i - 1, 0)]!).normalize());
  if (!last) ahead[0]!.set(1, 0, 0); // (a single ball)
  // How far each ring is tilted (see above).
  const tilts = balls.map((_, i) => {
    const [a, b] = [Math.max(i - 1, 0), Math.min(i + 1, last)];
    let length = 0;
    for (let k = a; k < b; k++) length += centers[k]!.distanceTo(centers[k + 1]!);
    return length > 0 ? -Math.asin((balls[b]!.r - balls[a]!.r) / length) : 0;
  });
  // Any direction across the first one to start from.
  const first = ahead[0]!;
  const across = new THREE.Vector3(...(Math.abs(first.x) < 0.9 ? ([1, 0, 0] as const) : ([0, 1, 0] as const))).cross(first).normalize();

  let positions: number[] = [];
  let normals: number[] = [];
  const ring = (center: THREE.Vector3, radius: number, along: THREE.Vector3, tilt: number) => {
    // `tilt`: how far the surface faces along the line there (-90° to 90°; 0 on the tube's side).
    const other = new THREE.Vector3().crossVectors(along, across);
    for (let k = 0; k <= AROUND; k++) {
      const a = (k / AROUND) * 2 * Math.PI;
      const n = across
        .clone()
        .multiplyScalar(Math.cos(a) * Math.cos(tilt))
        .addScaledVector(other, Math.sin(a) * Math.cos(tilt))
        .addScaledVector(along, Math.sin(tilt));
      positions.push(center.x + radius * n.x, center.y + radius * n.y, center.z + radius * n.z);
      normals.push(n.x, n.y, n.z);
    }
  };
  const end = Math.PI / 2;
  for (let c = 0; c < CAP; c++) ring(centers[0]!, balls[0]!.r, first, -end + (c / CAP) * (tilts[0]! + end));
  const turn = new THREE.Quaternion();
  centers.forEach((center, i) => {
    if (i > 0) across.applyQuaternion(turn.setFromUnitVectors(ahead[i - 1]!, ahead[i]!));
    ring(center, balls[i]!.r, ahead[i]!, tilts[i]!);
  });
  for (let c = 1; c <= CAP; c++) ring(centers[last]!, balls[last]!.r, ahead[last]!, tilts[last]! + (c / CAP) * (end - tilts[last]!));

  const index: number[] = [];
  const wide = AROUND + 1;
  /** With `steps - 1` rings in between each two. */
  const refined = (values: number[]) => {
    const out = values.slice(0, wide * 3);
    for (let r = wide * 3; r < values.length; r += wide * 3)
      for (let k = 1; k <= steps; k++) for (let i = 0; i < wide * 3; i++) out.push(values[r - wide * 3 + i]! + ((values[r + i]! - values[r - wide * 3 + i]!) * k) / steps);
    return out;
  };
  if (steps > 1) [positions, normals] = [refined(positions), refined(normals)];
  for (let r = 0; r + 1 < positions.length / 3 / wide; r++) {
    for (let k = 0; k < AROUND; k++) {
      const a = r * wide + k;
      index.push(a, a + 1, a + wide, a + 1, a + wide + 1, a + wide);
    }
  }
  return new THREE.BufferGeometry()
    .setAttribute("position", new THREE.Float32BufferAttribute(positions, 3))
    .setAttribute("normal", new THREE.Float32BufferAttribute(normals, 3))
    .setIndex(index);
}

/** A see-through material, like thin glass: nearly clear where it faces the viewer, more solid where it curves away, so the
 *  outline shows and what's inside does too. */
export function glass(color: string): THREE.ShaderMaterial {
  return new THREE.ShaderMaterial({
    uniforms: { color: { value: new THREE.Color(color) } },
    transparent: true,
    depthWrite: false,
    side: THREE.DoubleSide,
    vertexShader: `
      varying vec3 vNormal;
      varying vec3 vView;
      void main() {
        vec4 at = modelViewMatrix * vec4(position, 1.0);
        vNormal = normalMatrix * normal;
        vView = -at.xyz;
        gl_Position = projectionMatrix * at;
      }`,
    fragmentShader: `
      uniform vec3 color;
      varying vec3 vNormal;
      varying vec3 vView;
      void main() {
        float facing = abs(dot(normalize(vNormal), normalize(vView)));
        gl_FragColor = vec4(color, 0.05 + 0.45 * pow(1.0 - facing, 2.5));
        #include <colorspace_fragment>
      }`,
  });
}
