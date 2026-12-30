// The surface of a tube with round ends, for the 3D view: rings around its center line, each turned from the one before no
// more than the line turns (so the surface isn't twisted), and a half ball at each end.

import * as THREE from "three";

/** Points around a ring. */
const AROUND = 40;
/** Rings of an end's half ball. */
const CAP = 8;

/** The surface of the tube with these center points and the radius at each. */
export function tubeGeometry(points: ReadonlyArray<readonly [number, number, number]>, radii: readonly number[]): THREE.BufferGeometry {
  const centers = points.map((p) => new THREE.Vector3(...p));
  const last = centers.length - 1;
  const ahead = centers.map((_, i) => centers[Math.min(i + 1, last)]!.clone().sub(centers[Math.max(i - 1, 0)]!).normalize());
  // Any direction across the first one to start from.
  const first = ahead[0]!;
  const across = new THREE.Vector3(...(Math.abs(first.x) < 0.9 ? ([1, 0, 0] as const) : ([0, 1, 0] as const))).cross(first).normalize();

  const positions: number[] = [];
  const normals: number[] = [];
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
  for (let c = 0; c < CAP; c++) ring(centers[0]!, radii[0]!, first, (c / CAP - 1) * (Math.PI / 2));
  const turn = new THREE.Quaternion();
  centers.forEach((center, i) => {
    if (i > 0) across.applyQuaternion(turn.setFromUnitVectors(ahead[i - 1]!, ahead[i]!));
    ring(center, radii[i]!, ahead[i]!, 0);
  });
  for (let c = 1; c <= CAP; c++) ring(centers[last]!, radii[last]!, ahead[last]!, (c / CAP) * (Math.PI / 2));

  const index: number[] = [];
  const wide = AROUND + 1;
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
