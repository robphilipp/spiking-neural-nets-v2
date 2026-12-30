// The network in 3D: neurons at their positions, spikes flashing, connections of the selection; hover a neuron for its
// name, position and current state, and its outgoing connections (hold shift for only those, ctrl for its incoming ones), or a
// connection for its length and delay; click to inspect it, shift-drag a box to select a region (it becomes the raster's
// rows). Small networks are instanced spheres;
// big ones are point sprites (one vertex per neuron), so 100k+ neurons are one cheap draw call either way.

import { lastSpikeText } from "../neuronText";
import { type ConnectionIndex, incomingOf, outgoingOf } from "../connections";
import { bendable, Bend3D, FIXED } from "../bend3d";
import { BENDS_UP_TO, Body, leaveBody, musclesOf, placeBody, resumeBody, USUAL_MOTION } from "../body";
import { fitDistance, roomToBend } from "../fitView";
import { Muscles3D } from "../muscles3d";
import { TouchBody } from "../touch3d";
import type { BodySpec } from "../chartView";
import { lengthOf, nearestPath, pathOf, pushPieces } from "../connectionPath";
import { cssColor, useThemeMode } from "../theme";
import { glass, tubeGeometry } from "../tubeGeometry";
import { spikeNeurons, spikeTimes } from "../live";
import { type Frame, type ListedNeuron, listedPlaces, type Network, type NeuronState, type SensorInfo } from "@spikes/client";
import { type ReactNode, useEffect, useMemo, useRef, useState } from "react";
import type { Observable } from "rxjs";
import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { LineMaterial } from "three/examples/jsm/lines/LineMaterial.js";
import { LineSegments2 } from "three/examples/jsm/lines/LineSegments2.js";
import { LineSegmentsGeometry } from "three/examples/jsm/lines/LineSegmentsGeometry.js";

const FLASH_MS = 200; // wall-clock fade of a spike flash
/** Above this many neurons, draw them as point sprites (one vertex each) instead of spheres. */
const SPHERES_UP_TO = 5000;
/** The width (px) of the hovered neuron's connections: thin, so they don't hide the network (their color makes them
 *  stand out). Drawn as wide lines, so this can be any width (plain lines are always 1 px). */
const HOVER_LINE_WIDTH = 1;
/** While a neuron is hovered, the other connections are drawn at this fraction of their opacity: quieter, still seen. */
const HOVER_DIM = 0.45;
/** Up to this many connections, all are drawn faintly. */
const MAX_FAINT_LINES = 50_000;
/** Up to this many connections, any can be hovered. With more, only the selected neurons' can: there would be one everywhere. */
const HOVER_ANY_UP_TO = 2_000;
/** Pieces of the selected neurons' connections drawn, at most. */
const MAX_SELECTED_PIECES = 20_000;
/** A connection is hovered within this many px of it. */
const HOVER_REACH = 5;

/** A connection color of the theme (see `--connection-*` and `--highlight-*` in index.css), by the connection's sign. */
function signColors(kind: "connection" | "highlight"): { excitatory: THREE.Color; inhibitory: THREE.Color } {
  return { excitatory: new THREE.Color(cssColor(`--${kind}-excitatory`)), inhibitory: new THREE.Color(cssColor(`--${kind}-inhibitory`)) };
}

/** Adds a connection's color, by its sign, for both ends of each of its pieces (line segments' vertex colors). */
function pushColor(colors: number[], palette: { excitatory: THREE.Color; inhibitory: THREE.Color }, inhibitory: boolean, pieces: number): void {
  const c = inhibitory ? palette.inhibitory : palette.excitatory;
  for (let i = 0; i < pieces; i++) colors.push(c.r, c.g, c.b, c.r, c.g, c.b);
}

/** Neurons as something to draw, color and pick (each by its place in the list): instanced spheres, or points for many. */
interface Drawable {
  object: THREE.Object3D;
  /** A neuron's color, and how lit it is (0…1: a lit sphere swells). */
  setColor(i: number, c: THREE.Color, lit: number): void;
  /** After color changes. */
  commit(): void;
  /** The neuron a raycast hit, if any. */
  hit(ray: THREE.Raycaster): number | undefined;
  /** Draws the neurons `size` times as large as usual. */
  setSize(size: number): void;
  /** Moves the neurons: each one's x, y and z, in their order. (Points, of a large network, stay where they are.) */
  move?(places: Float32Array): void;
  /** Before each draw (rings turn to face the camera). */
  beforeRender?(camera: THREE.Camera): void;
  dispose(): void;
}

/**
 * Instanced spheres; with `rings`, inhibitory neurons are rings instead (a torus turned to face the camera, so it
 * reads as a ring from any side): the shape says excitatory or inhibitory, so the color can say something else.
 */
function spheres(neurons: ListedNeuron[], radius: number, pickRadius: number, base: THREE.Color[], rings: boolean): Drawable {
  const n = neurons.length;
  const geometry = new THREE.SphereGeometry(radius, 12, 8);
  const material = new THREE.MeshLambertMaterial();
  const mesh = new THREE.InstancedMesh(geometry, material, Math.max(n, 1));
  const ringed = neurons.flatMap((neuron, i) => (rings && neuron.inhibitory ? [i] : []));
  /** Each ringed neuron's instance in the ring mesh (-1: a sphere). */
  const ringOf = new Int32Array(n).fill(-1);
  ringed.forEach((i, k) => (ringOf[i] = k));
  const ringGeometry = new THREE.TorusGeometry(radius * 0.85, radius * 0.3, 8, 20);
  const ringMesh = new THREE.InstancedMesh(ringGeometry, material, Math.max(ringed.length, 1));
  ringMesh.count = ringed.length;
  /** Where each is. */
  let where: Float32Array = new Float32Array(n * 3);
  neurons.forEach((neuron, i) => where.set(neuron.position, i * 3));
  const matrix = new THREE.Matrix4();
  const hidden = new THREE.Matrix4().makeScale(0, 0, 0);
  const scale = new Float32Array(n).fill(1);
  let size = 1;
  const facing = new THREE.Quaternion();
  const at = new THREE.Vector3();
  const k3 = new THREE.Vector3();
  const placeRing = (i: number) => {
    const k = scale[i]!;
    matrix.compose(at.fromArray(where, i * 3), facing, k3.set(k, k, k));
    ringMesh.setMatrixAt(ringOf[i]!, matrix);
  };
  neurons.forEach((neuron, i) => {
    if (ringOf[i]! >= 0) {
      mesh.setMatrixAt(i, hidden);
      mesh.setColorAt(i, base[i]!);
      placeRing(i);
      ringMesh.setColorAt(ringOf[i]!, base[i]!);
    } else {
      matrix.makeTranslation(...neuron.position);
      mesh.setMatrixAt(i, matrix);
      mesh.setColorAt(i, base[i]!);
    }
  });
  const place = (i: number) => {
    if (ringOf[i]! >= 0) return placeRing(i);
    const k = scale[i]!;
    matrix.makeScale(k, k, k).setPosition(where[i * 3]!, where[i * 3 + 1]!, where[i * 3 + 2]!);
    mesh.setMatrixAt(i, matrix);
  };
  mesh.count = n;
  const group = new THREE.Group();
  group.add(mesh);
  if (ringed.length) group.add(ringMesh);
  return {
    object: group,
    setColor: (i, c, lit) => {
      scale[i] = size * (1 + 0.6 * lit);
      if (ringOf[i]! >= 0) ringMesh.setColorAt(ringOf[i]!, c);
      else mesh.setColorAt(i, c);
      place(i);
    },
    setSize: (s) => {
      size = s;
      // (A lit one is a bit larger again with the next frame.)
      scale.fill(s);
      for (let i = 0; i < n; i++) place(i);
      mesh.instanceMatrix.needsUpdate = true;
      ringMesh.instanceMatrix.needsUpdate = true;
      // (What's in view is told by these: computed anew.)
      mesh.boundingSphere = ringMesh.boundingSphere = null;
    },
    move: (places) => {
      where = places;
      for (let i = 0; i < n; i++) place(i);
      mesh.instanceMatrix.needsUpdate = true;
      ringMesh.instanceMatrix.needsUpdate = true;
      mesh.boundingSphere = ringMesh.boundingSphere = null;
    },
    commit: () => {
      if (mesh.instanceColor) mesh.instanceColor.needsUpdate = true;
      mesh.instanceMatrix.needsUpdate = true;
      if (ringMesh.instanceColor) ringMesh.instanceColor.needsUpdate = true;
      ringMesh.instanceMatrix.needsUpdate = true;
    },
    // (Only when the camera has turned: the rings face it.)
    beforeRender: (camera) => {
      if (!ringed.length || facing.equals(camera.quaternion)) return;
      facing.copy(camera.quaternion);
      for (const i of ringed) placeRing(i);
      ringMesh.instanceMatrix.needsUpdate = true;
    },
    // The neuron nearest the viewer whose center passes within the pick radius (the spheres are small to click).
    hit: (ray) => {
      const limit = Math.max(pickRadius, radius * size) ** 2;
      const p = new THREE.Vector3();
      let best: number | undefined;
      let bestDistance = Infinity;
      neurons.forEach((_, i) => {
        p.fromArray(where, i * 3);
        if (ray.ray.distanceSqToPoint(p) > limit) return;
        const along = p.sub(ray.ray.origin).dot(ray.ray.direction);
        if (along > 0 && along < bestDistance) {
          bestDistance = along;
          best = i;
        }
      });
      return best;
    },
    dispose: () => {
      geometry.dispose();
      ringGeometry.dispose();
      material.dispose();
    },
  };
}

/** A round sprite, drawn once: a filled disc, or (`ring`) a ring. */
function sprite(ring: boolean): THREE.CanvasTexture {
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = 32;
  const g = canvas.getContext("2d")!;
  g.beginPath();
  if (ring) {
    g.arc(16, 16, 12, 0, Math.PI * 2);
    g.lineWidth = 6;
    g.strokeStyle = "#fff";
    g.stroke();
  } else {
    g.arc(16, 16, 15, 0, Math.PI * 2);
    g.fillStyle = "#fff";
    g.fill();
  }
  return new THREE.CanvasTexture(canvas);
}

/** Points, for many neurons: discs; with `rings`, inhibitory neurons are a second cloud, of rings. */
function points(neurons: ListedNeuron[], radius: number, pickRadius: number, base: THREE.Color[], rings: boolean): Drawable {
  const n = neurons.length;
  const ringOf = (i: number) => rings && neurons[i]!.inhibitory;
  /** Each cloud's neurons, and each neuron's cloud and place in it. */
  const members: [number[], number[]] = [[], []];
  const cloudOf = new Uint8Array(n);
  const slot = new Uint32Array(n);
  for (let i = 0; i < n; i++) {
    const c = ringOf(i) ? 1 : 0;
    cloudOf[i] = c;
    slot[i] = members[c].length;
    members[c].push(i);
  }
  const clouds = members.map((list, c) => {
    const positions = new Float32Array(list.length * 3);
    const colors = new Float32Array(list.length * 3);
    list.forEach((i, j) => {
      positions.set(neurons[i]!.position, j * 3);
      colors.set([base[i]!.r, base[i]!.g, base[i]!.b], j * 3);
    });
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
    const color = new THREE.BufferAttribute(colors, 3);
    geometry.setAttribute("color", color);
    const texture = sprite(c === 1);
    const material = new THREE.PointsMaterial({ size: radius * 2, vertexColors: true, map: texture, alphaTest: 0.5, sizeAttenuation: true });
    return { cloud: new THREE.Points(geometry, material), colors, color, geometry, material, texture, list };
  });
  const group = new THREE.Group();
  for (const c of clouds) if (c.list.length) group.add(c.cloud);
  let reach = pickRadius;
  return {
    object: group,
    setColor: (i, col) => {
      const { colors } = clouds[cloudOf[i]!]!;
      const j = slot[i]! * 3;
      colors[j] = col.r;
      colors[j + 1] = col.g;
      colors[j + 2] = col.b;
    },
    commit: () => {
      for (const c of clouds) c.color.needsUpdate = true;
    },
    setSize: (s) => {
      for (const c of clouds) c.material.size = radius * 2 * s;
      reach = Math.max(pickRadius, radius * s);
    },
    hit: (ray) => {
      ray.params.Points = { threshold: reach };
      const found = ray.intersectObjects(clouds.filter((c) => c.list.length).map((c) => c.cloud))[0];
      if (!found || found.index === undefined) return undefined;
      return clouds.find((c) => c.cloud === found.object)?.list[found.index];
    },
    dispose: () => {
      for (const c of clouds) {
        c.geometry.dispose();
        c.material.dispose();
        c.texture.dispose();
      }
    },
  };
}

/** What {@link nearestSpacing} found (several pages show the same network). */
const spacings = new WeakMap<ListedNeuron[], number>();

/** The median distance from a neuron to its nearest neighbor (over a sample of up to 300 neurons). */
function nearestSpacing(ns: ListedNeuron[]): number {
  let spacing = spacings.get(ns);
  if (spacing === undefined) spacings.set(ns, (spacing = findSpacing(ns)));
  return spacing;
}

function findSpacing(ns: ListedNeuron[]): number {
  if (ns.length < 2) return Infinity;
  const step = Math.max(1, Math.floor(ns.length / 300));
  const nearest: number[] = [];
  for (let i = 0; i < ns.length; i += step) {
    const [x, y, z] = ns[i]!.position;
    let best = Infinity;
    for (let j = 0; j < ns.length; j++) {
      if (j === i) continue;
      const [a, b, c] = ns[j]!.position;
      const d = (a - x) ** 2 + (b - y) ** 2 + (c - z) ** 2;
      if (d > 0 && d < best) best = d;
    }
    if (best < Infinity) nearest.push(Math.sqrt(best));
  }
  nearest.sort((a, b) => a - b);
  return nearest.length ? nearest[Math.floor(nearest.length / 2)]! : Infinity;
}

// Muted Okabe–Ito hues (blue, reddish purple) at rest, so a spike's bright orange (a hue neither has) stands out;
// still distinguishable for color-blind viewers.
const EXCITATORY = 0x8fb3cf;
const INHIBITORY = 0xd3a6c3;
const FLASH = 0xff8c00;
/** Sensors: Okabe–Ito bluish green, apart from both neuron kinds and the flash. */
const SENSOR = 0x009e73;
/** Lines from one sensor to its neurons, at most. */
const MAX_SENSOR_LINES = 5000;

/** Frees a group's geometries, materials and textures. */
function disposeGroup(group: THREE.Group) {
  group.traverse((o) => {
    if (o instanceof THREE.Mesh || o instanceof THREE.LineSegments || o instanceof THREE.Sprite) {
      if ("geometry" in o && o.geometry) o.geometry.dispose();
      const material = o.material as THREE.Material & { map?: THREE.Texture | null };
      material.map?.dispose();
      material.dispose();
    }
  });
}

/** A text label that always faces the camera (scale it to the scene). */
function textSprite(text: string, color: string): THREE.Sprite {
  const canvas = document.createElement("canvas");
  canvas.width = 512;
  canvas.height = 96;
  const g = canvas.getContext("2d")!;
  g.font = "500 52px system-ui, sans-serif";
  g.fillStyle = color;
  g.textAlign = "center";
  g.textBaseline = "middle";
  g.fillText(text.length > 24 ? `${text.slice(0, 23)}…` : text, 256, 48);
  const sprite = new THREE.Sprite(new THREE.SpriteMaterial({ map: new THREE.CanvasTexture(canvas), transparent: true, depthTest: false }));
  sprite.scale.set(1, 96 / 512, 1);
  return sprite;
}

interface Props {
  network: Network;
  frames: Observable<Frame>;
  width: number;
  height: number;
  /** Neurons whose connections are drawn (and which are highlighted). */
  selected: number[];
  /** Connected sensors: drawn above the network, with lines to the neurons they drive. */
  sensors?: SensorInfo[];
  onPick: (neuron: number) => void;
  onRegion: (neurons: number[]) => void;
  /** Told which neuron the pointer is over (null: none). */
  onHover?: (neuron: number | null) => void;
  /** A neuron's current state, for the hover tooltip (none for a replay, whose neurons have no live state). */
  queryState?: (neuron: number) => Promise<NeuronState>;
  /** Show a tooltip (and a halo) for the neuron under the pointer (default on). */
  tooltips?: boolean;
  /** What clicking and shift-dragging do, for the help line (default: the Run page's inspect and raster). */
  pickHint?: string;
  /** The color (CSS) of each neuron that the network lists, instead of excitatory and inhibitory ones (spikes still flash). */
  colors?: string[] | null;
  /** Inhibitory neurons drawn as rings (excitatory ones stay discs): for when the colors say something else, e.g.
   *  the layout's groups. */
  inhibitoryRings?: boolean;
  /** Neurons to pick out (e.g. a hovered legend entry's): the others fade into the background. */
  emphasis?: ReadonlySet<number> | null;
  /** How large to draw the neurons, times their usual size (which goes by how far apart they are). */
  neuronSize?: number;
  /** Draw the connections: all of them faintly, and the selected neurons' (default on). The hovered neuron's are drawn
   *  either way. */
  connections?: boolean;
  /** Draw the network's shape around it, if it has one (default on). */
  shape?: boolean;
  /** The body that the network is in, which bends as its muscles pull (see body.ts), and everything here with it: its
   *  muscles, if they aren't those of the network's own body, and how strongly it bends. Not for a network of more than {@link BENDS_UP_TO} neurons. */
  body?: BodySpec | null;
  /** Whether it bends now (default on); otherwise everything is where the network has it. */
  bending?: boolean;
  /** Whether the body's muscles are drawn (default on). */
  showMuscles?: boolean;
  /** Pressing the mouse on the body touches it there, if this is given: `press` gets the neurons that feel it, again when
   *  the pointer moves on while it's held, and `release` its end. `note`: what to say while it can't be touched. */
  touch?: { press: (neurons: number[]) => void; release: () => void; note?: string } | null;
  /** More about a neuron, for its tooltip. */
  describe?: (neuron: number) => ReactNode;
  /** Names this view, so its camera (rotation, position, zoom) is kept while the app runs: a view of the same name
   *  showing a network of the same extent picks up where it was left (after leaving the page and coming back, a
   *  theme change, a rebuild). */
  viewKey?: string;
}

/** A view's camera, and the extent of the network it was looking at. */
interface SavedView {
  fit: string;
  position: THREE.Vector3;
  target: THREE.Vector3;
  up: THREE.Vector3;
  zoom: number;
}

/** The named views' cameras, kept for as long as the app runs. */
const savedViews = new Map<string, SavedView>();

const fitOf = (center: THREE.Vector3, size: number) => [center.x, center.y, center.z, size].map((v) => v.toPrecision(6)).join(",");

/** How often the hovered neuron's state is refreshed, ms. */
const HOVER_REFRESH_MS = 250;

/** A thin end of a body is found within this many pixels. */
const TOUCH_REACH = 6;
/** The mark of a touch that no neuron feels. */
const UNFELT = 0x8a8a8a;

/** What a touch says: who feels it. */
const feltBy = (names: string[], held: boolean) =>
  names.length === 0
    ? "Nothing feels a touch here"
    : `${held ? "Touching" : "Felt here by"}: ${names.slice(0, 8).join(", ")}${names.length > 8 ? ` and ${names.length - 8} more` : ""}`;

const fmt = (v: number, digits = 1) => (Number.isFinite(v) ? v.toFixed(digits) : "—");

export function Network3D({ network, frames, width, height, selected, sensors = [], onPick, onRegion, onHover, queryState, tooltips = true, pickHint, colors, inhibitoryRings = false, emphasis = null, neuronSize = 1, connections = true, shape = true, body = null, bending = true, showMuscles = true, touch = null, describe, viewKey }: Props) {
  const mode = useThemeMode();
  const mount = useRef<HTMLDivElement>(null);
  const scene = useRef<{
    renderer: THREE.WebGLRenderer;
    camera: THREE.PerspectiveCamera;
    neurons: Drawable;
    /** Every connection, faintly (dimmed while a neuron is hovered). */
    faint: THREE.LineSegments;
    /** The selected neurons' connections (dimmed while a neuron is hovered). */
    lines: THREE.LineSegments;
    /** The two's opacities when nothing is hovered. */
    opacity: { faint: number; lines: number };
    /** The connections' colors, by sign (the theme's). */
    lineColors: { excitatory: THREE.Color; inhibitory: THREE.Color };
    /** The hovered neuron's outgoing (or, with ctrl held, incoming) connections, or the hovered one, as wide lines; and the way
     *  that each takes, and its sign. */
    hoverLines: LineSegments2;
    hoverPaths: Array<{ path: ReadonlyArray<readonly [number, number, number]>; inhibitory: boolean }>;
    flash: Float32Array;
    /** Neurons currently lit (so each frame touches only them). */
    lit: Set<number>;
    base: THREE.Color[];
    controls: OrbitControls;
    /** Moves the camera so that the network fills the view, unless someone has moved it. */
    fitView: () => void;
    /** Something changed: draw the next animation frame. */
    invalidate: () => void;
    bounds: THREE.Box3;
    size: number;
    radius: number;
    /** The sensors' markers, labels and lines. */
    sensors: THREE.Group;
    /** Marks the hovered neuron. */
    halo: THREE.Mesh;
    /** The network's shape, if it has one. */
    shape: THREE.Mesh | null;
    /** The body's muscles, if it has one. */
    muscles: Muscles3D | null;
    /** Where the body is touched, or would be: a ring around it, and the neurons that feel it. */
    ring: THREE.Mesh<THREE.TorusGeometry, THREE.MeshBasicMaterial>;
    feeling: THREE.InstancedMesh<THREE.SphereGeometry, THREE.MeshBasicMaterial>;
    /** Where each neuron is drawn, in their order. */
    places: Float32Array;
    /** Moves everything to where it is now, before the next draw. */
    bend: () => void;
  } | null>(null);
  /** The neuron under the pointer, and where the pointer is (in the view). */
  const [hover, setHover] = useState<{ neuron: number; x: number; y: number } | null>(null);
  /** The connection under the pointer, if no neuron is (which of the network's synapses). */
  const [link, setLink] = useState<{ synapse: number; x: number; y: number } | null>(null);
  /** The modifier keys held: shift shows only the hovered neuron's outgoing connections, ctrl only its incoming ones
   *  (either hides its tooltip). */
  const [keys, setKeys] = useState({ shift: false, ctrl: false });
  /** The hovered neuron's connections shown: its incoming ones while ctrl is held, otherwise its outgoing ones. */
  const direction: "incoming" | "outgoing" = keys.ctrl ? "incoming" : "outgoing";
  const [hoverState, setHoverState] = useState<NeuronState | null>(null);
  const hoverFrame = useRef(0);
  /** Counts scene builds (a new network or theme), so the selection's lines are redrawn into each. */
  const [built, setBuilt] = useState(0);
  const [box, setBox] = useState<{ x0: number; y0: number; x1: number; y1: number } | null>(null);
  const callbacks = useRef({ onPick, onRegion });
  callbacks.current = { onPick, onRegion };

  // The body, if there is one. (By what the layout says: one that's edited gives new objects each time.)
  const bodyKey = JSON.stringify([body?.back, body?.belly]);
  const bent = useMemo(() => {
    if (!body || network.listed.length > BENDS_UP_TO) return null;
    const found = musclesOf(network, body);
    const placed = found && placeBody(found.back, found.belly, network.shape);
    if (!placed || !placed.back.length || !placed.belly.length) return null;
    const space = new Bend3D(placed);
    return { placed, space, stations: network.listed.map((n) => space.placeOf(n.position)) };
  }, [network, bodyKey]); // eslint-disable-line react-hooks/exhaustive-deps
  const touchBody = useMemo(() => (touch && bent && network.body?.touch.length ? new TouchBody(network, bent.placed, bent.space) : null), [touch === null, bent, network]); // eslint-disable-line react-hooks/exhaustive-deps
  /** The place under the pointer that a press touches, or that is being touched, and the neurons that feel it. */
  const [touched, setTouched] = useState<{ at: number; neurons: number[]; held: boolean } | null>(null);
  const strength = body?.bend ?? 1;
  const muscles = useMemo(() => bent && new Body(bent.placed, strength, network.body ?? undefined), [bent, strength]) // (`bent` changes with the network);
  /** A connection's way as it's drawn now. */
  const drawnPath = (synapse: Parameters<typeof pathOf>[1]) => {
    const path = pathOf(network, synapse);
    return path && bent?.space.bent ? bent.space.path(path) : path;
  };

  // Of a big network, only the listed neurons are shown: each neuron's place among them (undefined: not shown).
  const placeOf = useMemo(() => listedPlaces(network), [network]);
  /** The synapses of the selected neurons (both directions). */
  const selectedSynapses = useMemo(() => {
    const picks = new Set(selected);
    return picks.size ? network.synapses.flatMap((syn, i) => (picks.has(syn.pre) || picks.has(syn.post) ? [i] : [])) : [];
  }, [selected, network]);

  // Build the scene for this network.
  useEffect(() => {
    const el = mount.current;
    if (!el) return;
    const shown = network.listed;
    const n = shown.length;
    const renderer = new THREE.WebGLRenderer({ antialias: true, preserveDrawingBuffer: true });
    renderer.setPixelRatio(window.devicePixelRatio);
    renderer.setSize(width, height);
    renderer.setClearColor(cssColor("--card"));
    el.appendChild(renderer.domElement);

    // What there is to see.
    const bounds = new THREE.Box3();
    for (const neuron of shown) bounds.expandByPoint(new THREE.Vector3(...neuron.position));
    // (With the shape that it's in, shown or not, so switching it doesn't move the view.)
    const tube = network.shape ? tubeGeometry(network.shape.points, network.shape.radii, bent ? 6 : 1) : null;
    if (tube) {
      tube.computeBoundingBox();
      bounds.union(tube.boundingBox!);
    }
    const center = bounds.getCenter(new THREE.Vector3());
    const size = Math.max(bounds.getSize(new THREE.Vector3()).length(), 1);
    const camera = new THREE.PerspectiveCamera(45, width / height, size / 1000, size * 20);
    const controls = new OrbitControls(camera, renderer.domElement);
    controls.target.copy(center);
    // Zoom is shift + scroll (as on the charts) or ctrl + scroll, which is also how a trackpad pinch arrives; scrolling
    // alone scrolls the page. OrbitControls' own wheel zoom is off; this moves the camera toward or away from the
    // target. (With shift held, macOS turns a vertical scroll into a horizontal one: either delta counts.)
    controls.enableZoom = false;
    const onWheel = (e: WheelEvent) => {
      if (!e.shiftKey && !e.ctrlKey) return;
      const delta = e.deltaY !== 0 ? e.deltaY : e.deltaX;
      if (delta === 0) return;
      e.preventDefault(); // (and ctrl + scroll doesn't zoom the page)
      // A pinch comes as many small deltas: more zoom per unit than a scroll wheel's.
      const per = e.ctrlKey ? 100 : 300;
      const scale = Math.exp(Math.max(-1, Math.min(1, delta / per))); // > 1: away, < 1: closer
      const offset = camera.position.clone().sub(controls.target).multiplyScalar(scale);
      const distance = Math.min(Math.max(offset.length(), camera.near * 2), camera.far / 2);
      camera.position.copy(controls.target).add(offset.setLength(distance));
      controls.update();
      noteView();
    };
    renderer.domElement.addEventListener("wheel", onWheel, { passive: false });
    // Neuron size: a small fraction of the typical spacing, so the structure and connections show; clicks reach a
    // little further than the drawn neuron.
    const spacing = Math.min(nearestSpacing(shown), size / Math.cbrt(Math.max(n, 1)));
    const radius = Math.max(spacing * 0.22, size / 4000);
    const pickRadius = Math.max(spacing * 0.4, radius);
    // It starts as near as the whole network fits, with room to bend if it has a body.
    const outline = shown.flatMap((neuron) => neuron.position);
    if (tube) for (const v of tubeGeometry(network.shape!.points, network.shape!.radii).getAttribute("position").array) outline.push(v);
    const inView = bent ? roomToBend(outline, bent.placed, (network.body ?? USUAL_MOTION).mostBend * Math.tanh(1)) : outline;
    const direction = new THREE.Vector3(0, -0.2, 1.4).normalize();
    let left = false; // whether someone has moved the view: from then on it stays as they left it
    const fitView = () => {
      if (left) return;
      camera.position.copy(center).addScaledVector(direction, fitDistance(inView, center, direction, camera.fov, camera.aspect, pickRadius));
      controls.update();
    };
    // Where this view was left, if it was looking at a network of the same extent.
    const fit = fitOf(center, size);
    const saved = viewKey ? savedViews.get(viewKey) : undefined;
    if (saved && saved.fit === fit) {
      camera.position.copy(saved.position);
      camera.up.copy(saved.up);
      camera.zoom = saved.zoom;
      camera.updateProjectionMatrix();
      controls.target.copy(saved.target);
      left = true;
    }
    fitView();
    controls.update();
    const save = () => {
      if (!viewKey || !left) return;
      savedViews.set(viewKey, {
        fit,
        position: camera.position.clone(),
        target: controls.target.clone(),
        up: camera.up.clone(),
        zoom: camera.zoom,
      });
    };

    const noteView = () => {
      left = true;
      save();
    };

    const world = new THREE.Scene();
    world.add(new THREE.AmbientLight(0xffffff, 1.2));
    const light = new THREE.DirectionalLight(0xffffff, 1.5);
    light.position.set(1, 1, 2);
    world.add(light);

    const excitatory = new THREE.Color(EXCITATORY);
    const inhibitory = new THREE.Color(INHIBITORY);
    const base = shown.map((neuron) => (neuron.inhibitory ? inhibitory : excitatory));
    const neurons = n <= SPHERES_UP_TO ? spheres(shown, radius, pickRadius, base, inhibitoryRings) : points(shown, radius, pickRadius, base, inhibitoryRings);
    world.add(neurons.object);

    // Every connection, faintly (up to a limit: beyond it they'd be a fog), and the selection's, strongly: each in its
    // sign's color, excitatory or inhibitory (the colors are the theme's, solid; the opacity makes them faint).
    const lineColors = signColors("connection");
    const all: number[] = [];
    const allColors: number[] = [];
    if (network.synapses.length <= MAX_FAINT_LINES) {
      for (const syn of network.synapses) {
        const way = pathOf(network, syn);
        const path = way && bent ? bent.space.cut(way) : way;
        if (path) pushColor(allColors, lineColors, syn.inhibitory, pushPieces(all, path));
      }
    }
    const allGeometry = new THREE.BufferGeometry()
      .setAttribute("position", new THREE.Float32BufferAttribute(all, 3))
      .setAttribute("color", new THREE.Float32BufferAttribute(allColors, 3));
    const opacity = { faint: n > 500 ? 0.07 : 0.18, lines: 0.7 };
    // (What bends is drawn bent, by each vertex's place along the body; its geometry stays as it is at rest.)
    if (bent) allGeometry.setAttribute("place", bent.space.places(all));
    const bends = <M extends THREE.Material>(material: M): M => (bent ? bendable(material, bent.space) : material);
    const faint = new THREE.LineSegments(
      allGeometry,
      bends(new THREE.LineBasicMaterial({ vertexColors: true, transparent: true, opacity: opacity.faint })),
    );
    world.add(faint);
    const lines = new THREE.LineSegments(
      new THREE.BufferGeometry(),
      bends(new THREE.LineBasicMaterial({ vertexColors: true, transparent: true, opacity: opacity.lines })),
    );
    world.add(lines);

    const surface = tube && new THREE.Mesh(tube, bends(glass(cssColor("--muted-foreground"))));
    if (surface) world.add(surface);
    if (bent && tube) tube.setAttribute("place", bent.space.places(tube.getAttribute("position").array));
    // (Bent, they may be in view where they aren't at rest.)
    if (bent) for (const o of [faint, lines, surface]) if (o) o.frustumCulled = false;

    const strips = bent && new Muscles3D(bent.placed, (i) => network.neurons.at(i)!.position!, network.shape, bent.space);
    if (strips) world.add(strips.mesh);

    const flash = new Float32Array(n); // wall time (ms) each shown neuron last spiked
    const litSet = new Set<number>();
    const flashColor = new THREE.Color(FLASH);
    const color = new THREE.Color();
    let frame = 0;
    // Draw only when something changed (a flash, the camera, a resize, the connection lines): a paused or quiet
    // network costs nothing.
    let dirty = true;
    const invalidate = () => {
      dirty = true;
    };
    controls.addEventListener("change", invalidate);
    // (A click starts and ends a drag as well, without moving anything.)
    const lookingFrom = () => [...camera.position.toArray(), ...controls.target.toArray()].join();
    let before = "";
    controls.addEventListener("start", () => void (before = lookingFrom()));
    controls.addEventListener("end", () => void (lookingFrom() !== before && noteView()));
    const draw = () => {
      frame = requestAnimationFrame(draw);
      controls.update();
      if (!dirty && !litSet.size) return;
      dirty = false;
      scene.current?.bend();
      if (litSet.size) {
        const now = performance.now();
        for (const i of litSet) {
          const age = now - flash[i]!;
          const lit = Math.max(0, 1 - age / FLASH_MS);
          color.copy(base[i]!).lerp(flashColor, lit);
          neurons.setColor(i, color, lit);
          if (age >= FLASH_MS) litSet.delete(i); // back to its base color: no more work for it
        }
        neurons.commit();
      }
      neurons.beforeRender?.(camera);
      renderer.render(world, camera);
    };
    draw();
    const sensorGroup = new THREE.Group();
    world.add(sensorGroup);
    // The hovered neuron's halo: drawn over everything, so it shows even behind other neurons.
    const halo = new THREE.Mesh(
      new THREE.SphereGeometry(radius * 2.2, 20, 14),
      new THREE.MeshBasicMaterial({ color: cssColor("--highlight"), transparent: true, opacity: 0.45, depthTest: false }),
    );
    halo.renderOrder = 10;
    halo.visible = false;
    world.add(halo);
    // The hovered neuron's connections (see HOVER_LINE_WIDTH), drawn over everything, like the halo, so none hide behind
    // other neurons.
    const hoverMaterial = new LineMaterial({ vertexColors: true, linewidth: HOVER_LINE_WIDTH, transparent: true, depthTest: false });
    hoverMaterial.resolution.set(width, height);
    const hoverLines = new LineSegments2(new LineSegmentsGeometry(), hoverMaterial);
    hoverLines.renderOrder = 9;
    hoverLines.visible = false;
    world.add(hoverLines);
    // Where the body is touched: seen through everything, as the neurons are inside.
    const over = { color: SENSOR, transparent: true, depthTest: false };
    const ring = new THREE.Mesh(new THREE.TorusGeometry(1, 0.06, 8, 48), new THREE.MeshBasicMaterial(over));
    const feeling = new THREE.InstancedMesh(new THREE.SphereGeometry(Math.max(radius * 2, size * 0.007), 14, 10), new THREE.MeshBasicMaterial(over), Math.max(1, bent ? n : 0));
    feeling.frustumCulled = false;
    for (const mark of [ring, feeling]) {
      mark.renderOrder = 8;
      mark.visible = false;
      world.add(mark);
    }
    scene.current = {
      renderer,
      camera,
      neurons,
      faint,
      lines,
      opacity,
      lineColors,
      hoverLines,
      hoverPaths: [],
      flash,
      lit: litSet,
      base,
      controls,
      fitView,
      invalidate,
      bounds,
      size,
      radius,
      sensors: sensorGroup,
      halo,
      ring,
      feeling,
      shape: surface,
      muscles: strips,
      places: Float32Array.from(shown.flatMap((neuron) => neuron.position)),
      bend: () => {},
    };
    setBuilt((b) => b + 1); // the selection's lines go into the new scene
    return () => {
      cancelAnimationFrame(frame);
      save();
      renderer.domElement.removeEventListener("wheel", onWheel);
      controls.dispose();
      neurons.dispose();
      lines.geometry.dispose();
      allGeometry.dispose();
      surface?.geometry.dispose();
      surface?.material.dispose();
      strips?.dispose();
      disposeGroup(sensorGroup);
      halo.geometry.dispose();
      for (const mark of [ring, feeling]) {
        mark.geometry.dispose();
        mark.material.dispose();
      }
      feeling.dispose();
      hoverLines.geometry.dispose();
      hoverMaterial.dispose();
      (halo.material as THREE.Material).dispose();
      renderer.dispose();
      renderer.domElement.remove();
      scene.current = null;
    };
    // The scene is rebuilt for a new network or theme; size changes are handled below.
  }, [network, mode, inhibitoryRings, bent]); // eslint-disable-line react-hooks/exhaustive-deps

  // Neuron colors: given ones, or excitatory and inhibitory; with an emphasis (a legend entry hovered), the others
  // fade most of the way into the background.
  useEffect(() => {
    const s = scene.current;
    if (!s) return;
    const excitatory = new THREE.Color(EXCITATORY);
    const inhibitory = new THREE.Color(INHIBITORY);
    const background = new THREE.Color(cssColor("--card"));
    const given = new Map<string, THREE.Color>();
    const faded = new Map<THREE.Color, THREE.Color>();
    network.listed.forEach((neuron, i) => {
      const css = colors?.[i];
      let c = neuron.inhibitory ? inhibitory : excitatory;
      if (css) {
        c = given.get(css) ?? new THREE.Color(css);
        given.set(css, c);
      }
      if (emphasis && !emphasis.has(neuron.index)) {
        let f = faded.get(c);
        if (!f) faded.set(c, (f = c.clone().lerp(background, 0.85)));
        c = f;
      }
      s.base[i] = c;
      if (!s.lit.has(i)) s.neurons.setColor(i, c, 0);
    });
    s.neurons.commit();
    s.invalidate();
  }, [colors, emphasis, built]); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => {
    const s = scene.current;
    if (!s) return;
    s.renderer.setSize(width, height);
    s.hoverLines.material.resolution.set(width, height);
    s.camera.aspect = width / height;
    s.camera.updateProjectionMatrix();
    s.fitView();
    s.invalidate();
  }, [width, height]);

  // Spikes flash their neurons.
  useEffect(() => {
    const byCell = new Map<number, number[]>();
    network.listed.forEach((n, i) => {
      let list = byCell.get(n.cell);
      if (!list) byCell.set(n.cell, (list = []));
      list.push(i);
    });
    const share = network.listed.length / Math.max(network.neurons.length, 1);
    const sub = frames.subscribe((f) => {
      const s = scene.current;
      if (!s) return;
      const now = performance.now();
      const light = (i: number | undefined) => {
        if (i === undefined) return; // not shown
        s.flash[i] = now;
        s.lit.add(i);
      };
      for (const n of f.spikes?.neuron ?? []) light(placeOf(n));
      for (const n of f.spikeCounts?.neuron ?? []) light(placeOf(n));
      // Cells (the lowest level of detail) say how many spikes, not which neurons: light that many of the cell's
      // neurons, at random, so the display shows the real amount of activity (of a big network, as many as a part of all
      // spikes as the shown neurons are of all neurons).
      const bins = f.spikeBins;
      if (bins) {
        bins.cell.forEach((cell, i) => {
          const members = byCell.get(cell);
          if (!members?.length) return;
          for (let k = Math.min(Math.floor(bins.count[i]! * share + (share < 1 ? Math.random() : 0)), members.length); k > 0; k--) light(members[(Math.random() * members.length) | 0]!);
        });
      }
    });
    return () => sub.unsubscribe();
  }, [frames, network, placeOf]);

  // The body bends with its muscles' spikes, and everything with it. (It's drawn once for each drawn picture, however many
  // frames come.)
  const hoverAgain = useRef(() => {});
  const touchAgain = useRef(() => {});
  useEffect(() => {
    const s = scene.current;
    if (!s || !bent || !muscles) return;
    const view = `${viewKey ?? ""}:${bodyKey}`;
    resumeBody(frames, view, muscles);
    let moved = true;
    let pulls = muscles.pulls.map((side) => side.slice());
    s.bend = () => {
      if (!moved) return;
      moved = false;
      if (bending) bent.space.set(muscles.bend);
      else bent.space.rest();
      network.listed.forEach((neuron, i) => void bent.space.move(neuron.position, bent.stations[i]!, s.places, i * 3));
      s.neurons.move?.(s.places);
      if (s.muscles?.mesh.visible) s.muscles.set(muscles);
      hoverAgain.current();
      touchAgain.current();
    };
    s.invalidate();
    const sub = frames.subscribe((f) => {
      const times = spikeTimes(f);
      const still = muscles.bend.every((b) => Math.abs(b) < 1e-3);
      muscles.add({ t0Ms: f.header.t0Ms, t1Ms: f.header.t1Ms, neurons: spikeNeurons(f) ?? [], ...(times ? { times } : {}) });
      // (Its muscles show how hard they pull, also if it doesn't bend.)
      const same = (now: Float64Array, before: Float64Array) => now.every((v, i) => Math.abs(v - before[i]!) < 0.05);
      const quiet = muscles.pulls.every((side, k) => same(side, pulls[k]!));
      if (quiet && (!bending || (still && muscles.bend.every((b) => Math.abs(b) < 1e-3)))) return;
      if (!quiet) pulls = muscles.pulls.map((side) => side.slice());
      moved = true;
      s.invalidate();
    });
    return () => {
      sub.unsubscribe();
      leaveBody(frames, view, muscles);
      s.bend = () => {};
    };
  }, [frames, network, bent, muscles, bending, built]);

  // Connections of the selected neurons (both directions).
  useEffect(() => {
    const s = scene.current;
    if (!s) return;
    const points: number[] = [];
    const colors: number[] = [];
    for (const i of selectedSynapses) {
      const syn = network.synapses[i]!;
      const way = pathOf(network, syn);
      const path = way && bent ? bent.space.cut(way) : way;
      if (path) pushColor(colors, s.lineColors, syn.inhibitory, pushPieces(points, path));
      if (points.length > 6 * MAX_SELECTED_PIECES) break;
    }
    s.lines.geometry.dispose();
    s.lines.geometry = new THREE.BufferGeometry()
      .setAttribute("position", new THREE.Float32BufferAttribute(points, 3))
      .setAttribute("color", new THREE.Float32BufferAttribute(colors, 3));
    if (bent) s.lines.geometry.setAttribute("place", bent.space.places(points));
    s.invalidate();
  }, [selectedSynapses, network, built]); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => {
    const s = scene.current;
    if (!s) return;
    s.neurons.setSize(neuronSize);
    s.halo.scale.setScalar(neuronSize);
    s.invalidate();
  }, [neuronSize, built]);

  useEffect(() => {
    const s = scene.current;
    if (!s) return;
    s.faint.visible = connections;
    s.lines.visible = connections;
    s.invalidate();
  }, [connections, built]);

  useEffect(() => {
    const s = scene.current;
    if (!s?.shape) return;
    s.shape.visible = shape;
    s.invalidate();
  }, [shape, built]);

  // The muscles, if they're wanted.
  useEffect(() => {
    const s = scene.current;
    if (!s?.muscles) return;
    s.muscles.mesh.visible = showMuscles;
    if (showMuscles) s.muscles.set(muscles); // (hidden, they weren't kept up)
    s.invalidate();
  }, [showMuscles, built, muscles]);

  // Sensors: a diamond each, above the network near the neurons it drives, labeled, with lines to them. Rebuilt when
  // the sensors change; a sensor glows while its data flows.
  const wiring = sensors.map((x) => `${x.id}:${x.name}:${x.channels.map((c) => c.join(",")).join(";")}`).join("|");
  const samples = useRef(new Map<number, number>());
  useEffect(() => {
    const s = scene.current;
    if (!s) return;
    disposeGroup(s.sensors);
    s.sensors.clear();
    const top = s.bounds.max.y + s.size * 0.18;
    sensors.forEach((sensor, k) => {
      const targets = [...new Set(sensor.channels.flat())].flatMap((i) => {
        const position = network.neurons.at(i)?.position;
        return position ? [position] : [];
      });
      const center = new THREE.Vector3();
      for (const position of targets) center.add(new THREE.Vector3(...position));
      if (targets.length) center.divideScalar(targets.length);
      else s.bounds.getCenter(center);
      // Spread several sensors out sideways so they don't overlap.
      const at = new THREE.Vector3(center.x + (k - (sensors.length - 1) / 2) * s.size * 0.12, top, center.z);
      const marker = new THREE.Mesh(
        new THREE.OctahedronGeometry(Math.max(s.radius * 3, s.size * 0.015)),
        new THREE.MeshLambertMaterial({ color: SENSOR, emissive: SENSOR, emissiveIntensity: 0.2 }),
      );
      marker.position.copy(at);
      marker.userData = { sensor: sensor.id };
      s.sensors.add(marker);
      const label = textSprite(sensor.name, mode === "dark" ? "#e5e5e5" : "#262626");
      label.position.copy(at).add(new THREE.Vector3(0, s.size * 0.07, 0));
      label.scale.multiplyScalar(s.size * 0.3);
      s.sensors.add(label);
      const points: number[] = [];
      for (const position of targets.slice(0, MAX_SENSOR_LINES)) points.push(at.x, at.y, at.z, ...position);
      const material = new THREE.LineBasicMaterial({ color: SENSOR, transparent: true, opacity: 0.45 });
      const geometry = new THREE.BufferGeometry().setAttribute("position", new THREE.Float32BufferAttribute(points, 3));
      const lines = new THREE.LineSegments(geometry, bent ? bendable(material, bent.space) : material);
      if (bent) {
        // (The sensor's end of each stays where the sensor is.)
        const places = bent.space.places(points);
        for (let i = 0; i < places.count; i += 2) places.setX(i, FIXED);
        geometry.setAttribute("place", places);
        lines.frustumCulled = false;
      }
      s.sensors.add(lines);
    });
    s.invalidate();
    // (Only when the sensors' shape changes; their counters are handled below.)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [wiring, network, built, mode]);
  useEffect(() => {
    const s = scene.current;
    if (!s) return;
    for (const sensor of sensors) {
      const before = samples.current.get(sensor.id);
      samples.current.set(sensor.id, sensor.samples);
      const active = before !== undefined && sensor.samples > before;
      for (const child of s.sensors.children) {
        if (child instanceof THREE.Mesh && child.userData.sensor === sensor.id) {
          (child.material as THREE.MeshLambertMaterial).emissiveIntensity = active ? 1 : 0.2;
          child.scale.setScalar(active ? 1.35 : 1);
        }
      }
    }
    s.invalidate();
  }, [sensors]);

  // For tests and debugging: where a neuron is in the view (px from its top left), and the connections highlighted for the
  // hovered neuron, or the hovered one (each from the sending neuron's position to the receiving one's, by way of its corners).
  useEffect(() => {
    Object.assign(window, {
      __spikes3d: {
        project: (i: number) => {
          const s = scene.current;
          const place = placeOf(i);
          if (!s || place === undefined) return null;
          const v = new THREE.Vector3().fromArray(s.places, place * 3).project(s.camera);
          return { x: ((v.x + 1) / 2) * width, y: ((1 - v.y) / 2) * height };
        },
        hoverDirection: () => direction,
        hoverLines: () => scene.current?.hoverPaths.map((h) => h.path) ?? [],
        // Where a place (µm) is in the view.
        projectPoint: (p: [number, number, number]) => {
          const v = scene.current && new THREE.Vector3(...p).project(scene.current.camera);
          return v && { x: ((v.x + 1) / 2) * width, y: ((1 - v.y) / 2) * height };
        },
        // The pieces of lines drawn: of all connections, of the selection's.
        pieces: () => scene.current && [scene.current.faint, scene.current.lines].map((l) => (l.geometry.getAttribute("position")?.count ?? 0) / 2),
        // The hovered neuron's connections' colors (one hex color a line), and the theme's highlight colors.
        hoverColors: () => {
          const vivid = signColors("highlight");
          return scene.current?.hoverPaths.map((h) => `#${(h.inhibitory ? vivid.inhibitory : vivid.excitatory).getHexString()}`) ?? [];
        },
        highlightColors: () => {
          const v = signColors("highlight");
          return { excitatory: `#${v.excitatory.getHexString()}`, inhibitory: `#${v.inhibitory.getHexString()}` };
        },
        // How large the neurons are drawn, times their usual size.
        neuronSize: () => scene.current?.halo.scale.x,
        // Whether they're drawn at all: [all, the selection's].
        connectionsShown: () => {
          const s = scene.current;
          return s && [s.faint.visible, s.lines.visible];
        },
        // How hard the muscles are drawn to pull, the back's and the belly's (null: not drawn).
        muscles: () => {
          const m = scene.current?.muscles;
          return m?.mesh.visible ? m.shown : null;
        },
        // Where the body's center is now, this far along it (µm), if it can be touched.
        bodyAt: (at: number) => {
          const v = scene.current && touchBody?.now(at).center.project(scene.current.camera);
          return v ? { x: ((v.x + 1) / 2) * width, y: ((1 - v.y) / 2) * height } : null;
        },
        // How far the neurons are from where the network has them, at the most, µm.
        moved: () => {
          const s = scene.current;
          return s && Math.max(0, ...network.listed.map((n, i) => Math.hypot(...n.position.map((v, k) => s.places[i * 3 + k]! - v))));
        },
        // Whether the network's shape is drawn (null: it has none), and the box around it.
        shape: () => {
          const s = scene.current?.shape;
          const box = s?.geometry.boundingBox;
          return s && box ? { visible: s.visible, min: box.min.toArray(), max: box.max.toArray() } : null;
        },
        // The other connections' opacity: [all, the selection's].
        dimmed: () => {
          const s = scene.current;
          if (!s) return null;
          return [(s.faint.material as THREE.LineBasicMaterial).opacity, (s.lines.material as THREE.LineBasicMaterial).opacity];
        },
      },
    });
  }, [network, width, height, direction, placeOf, touchBody]);

  // Tooltips turned off: nothing is hovered.
  useEffect(() => {
    if (!tooltips) {
      cancelAnimationFrame(hoverFrame.current);
      setHover(null);
      setLink(null);
    }
  }, [tooltips]);
  // (Another network has other synapses.)
  useEffect(() => setLink(null), [network]);

  // Tell the page which neuron is hovered (and that none is, on leaving).
  const hoverNeuron = hover?.neuron ?? null;
  useEffect(() => {
    onHover?.(hoverNeuron);
  }, [hoverNeuron]); // eslint-disable-line react-hooks/exhaustive-deps

  // Each neuron's connections, both ways (for highlighting the hovered neuron's).
  const outgoing = useMemo(() => outgoingOf(network), [network]);
  const incoming = useMemo(() => incomingOf(network), [network]);

  // The modifier keys, as they're pressed and released (so holding one changes the view without moving the pointer).
  useEffect(() => {
    const update = (e: KeyboardEvent) =>
      setKeys((old) => (old.shift === e.shiftKey && old.ctrl === e.ctrlKey ? old : { shift: e.shiftKey, ctrl: e.ctrlKey }));
    const release = () => setKeys({ shift: false, ctrl: false });
    window.addEventListener("keydown", update);
    window.addEventListener("keyup", update);
    window.addEventListener("blur", release);
    return () => {
      window.removeEventListener("keydown", update);
      window.removeEventListener("keyup", update);
      window.removeEventListener("blur", release);
    };
  }, []);

  // Hover: the halo follows the neuron under the pointer, and its outgoing (or, with ctrl held, incoming) connections are
  // highlighted, in the intense versions of their signs' colors, with the other connections dimmed (still seen). So is a
  // connection under the pointer.
  const highlight = () => {
    const s = scene.current;
    if (!s) return;
    const at = hover?.neuron;
    const place = at !== undefined ? placeOf(at) : undefined;
    const position = place !== undefined ? s.places.subarray(place * 3, place * 3 + 3) : undefined;
    s.halo.visible = position !== undefined;
    if (position) s.halo.position.fromArray(position);
    const index: ConnectionIndex = direction === "incoming" ? incoming : outgoing;
    const points: number[] = [];
    const colors: number[] = [];
    const vivid = signColors("highlight");
    const shown = at !== undefined && position ? index.synapses.subarray(index.offsets[at]!, index.offsets[at + 1]!) : link ? [link.synapse] : [];
    s.hoverPaths = [];
    for (const i of shown) {
      const syn = network.synapses[i];
      const path = syn && drawnPath(syn);
      if (!path) continue;
      pushColor(colors, vivid, syn.inhibitory, pushPieces(points, path));
      s.hoverPaths.push({ path, inhibitory: syn.inhibitory });
    }
    s.hoverLines.geometry.dispose();
    s.hoverLines.geometry = new LineSegmentsGeometry();
    if (points.length > 0) s.hoverLines.geometry.setPositions(points).setColors(colors);
    s.hoverLines.visible = points.length > 0;
    const dim = position !== undefined || s.hoverPaths.length > 0 ? HOVER_DIM : 1;
    (s.faint.material as THREE.LineBasicMaterial).opacity = s.opacity.faint * dim;
    (s.lines.material as THREE.LineBasicMaterial).opacity = s.opacity.lines * dim;
    s.invalidate();
  };
  // (Again as the body bends, while there's something to highlight.)
  hoverAgain.current = () => void ((hover || link) && highlight());
  useEffect(highlight, [hover?.neuron, link?.synapse, network, outgoing, incoming, direction, built]); // eslint-disable-line react-hooks/exhaustive-deps

  // Marks where the body is touched, or would be, and the neurons that feel it: faintly until it's pressed.
  const markTouch = () => {
    const s = scene.current;
    if (!s) return;
    s.ring.visible = s.feeling.visible = touched !== null && touchBody !== null;
    if (touched && touchBody) {
      const { center, direction, radius } = touchBody.now(touched.at);
      s.ring.position.copy(center);
      s.ring.quaternion.setFromUnitVectors(new THREE.Vector3(0, 0, 1), direction);
      s.ring.scale.setScalar(Math.max(radius * 1.15, s.radius * 2));
      s.ring.material.color.set(touched.neurons.length ? SENSOR : UNFELT);
      s.ring.material.opacity = touched.held ? 1 : 0.4;
      s.feeling.material.opacity = touched.held ? 0.7 : 0.25;
      const m = new THREE.Matrix4();
      let count = 0;
      for (const n of touched.neurons) {
        const place = placeOf(n);
        if (place === undefined) continue;
        m.makeScale(neuronSize, neuronSize, neuronSize).setPosition(s.places[place * 3]!, s.places[place * 3 + 1]!, s.places[place * 3 + 2]!);
        s.feeling.setMatrixAt(count++, m);
      }
      s.feeling.count = count;
      s.feeling.instanceMatrix.needsUpdate = true;
    }
  };
  touchAgain.current = () => void (touched && markTouch());
  useEffect(() => {
    markTouch();
    scene.current?.invalidate();
  }, [touched, touchBody, neuronSize, built]); // eslint-disable-line react-hooks/exhaustive-deps

  const touching = useRef(false);
  const touchCallbacks = useRef(touch);
  touchCallbacks.current = touch ?? touchCallbacks.current;
  /** Looks for the body under the pointer; `held`: and touches it there. False if it isn't there. */
  const touchAt = (x: number, y: number, held: boolean): boolean => {
    const s = scene.current;
    if (!touchBody || !s) return false;
    const ray = new THREE.Raycaster();
    ray.setFromCamera(new THREE.Vector2((x / width) * 2 - 1, -(y / height) * 2 + 1), s.camera);
    const pixel = (2 * Math.tan(THREE.MathUtils.degToRad(s.camera.fov / 2))) / s.camera.zoom / height; // (at a distance of 1)
    const at = touchBody.hit(ray.ray, (distance) => TOUCH_REACH * pixel * distance);
    // (Held beyond the body, the touch stays where it was.)
    if (at === undefined) {
      if (!held && touched) setTouched(null);
      return false;
    }
    const neurons = touchBody.feel(at);
    setTouched({ at, neurons, held });
    if (held && !touchCallbacks.current?.note) touchCallbacks.current?.press(neurons);
    return true;
  };
  const letGo = () => {
    if (!touching.current) return;
    touching.current = false;
    if (scene.current) scene.current.controls.enabled = true;
    touchCallbacks.current?.release();
    setTouched((t) => t && { ...t, held: false });
  };
  // Another network or no more touching: it's let go, also if the button is still down.
  useEffect(
    () => () => {
      letGo();
      setTouched(null);
    },
    [touchBody], // eslint-disable-line react-hooks/exhaustive-deps
  );
  // (The window may lose the pointer while it's held.)
  useEffect(() => {
    window.addEventListener("blur", letGo);
    return () => window.removeEventListener("blur", letGo);
  }, []); // eslint-disable-line react-hooks/exhaustive-deps

  // The hovered neuron's state, refreshed while it's hovered.
  const hovered = hover?.neuron;
  useEffect(() => {
    setHoverState(null);
    if (hovered === undefined || !queryState) return;
    let stop = false;
    const poll = () =>
      queryState(hovered)
        .then((state) => !stop && setHoverState(state))
        .catch(() => {});
    void poll();
    const timer = setInterval(poll, HOVER_REFRESH_MS);
    return () => {
      stop = true;
      clearInterval(timer);
    };
  }, [hovered, queryState]);

  /** The neuron at a point of the view, if any. */
  const neuronAt = (x: number, y: number) => {
    const s = scene.current;
    if (!s) return undefined;
    const ray = new THREE.Raycaster();
    ray.setFromCamera(new THREE.Vector2((x / width) * 2 - 1, -(y / height) * 2 + 1), s.camera);
    const i = s.neurons.hit(ray);
    return i === undefined ? undefined : network.listed[i]!.index;
  };

  /** The connection at a point of the view, if any: among the selected neurons', or, with none selected, all of a small network. */
  const synapseAt = (x: number, y: number) => {
    const s = scene.current;
    if (!s || !connections) return undefined;
    if (!selected.length && network.synapses.length > HOVER_ANY_UP_TO) return undefined;
    const among = selected.length ? selectedSynapses.slice(0, MAX_SELECTED_PIECES) : network.synapses.map((_, i) => i);
    const v = new THREE.Vector3();
    const project = (p: readonly [number, number, number]) => {
      v.set(...p).project(s.camera);
      return v.z < 1 ? { x: ((v.x + 1) / 2) * width, y: ((1 - v.y) / 2) * height } : null;
    };
    const found = nearestPath(among.map((i) => drawnPath(network.synapses[i]!)), project, { x, y }, HOVER_REACH);
    return found === undefined ? undefined : among[found];
  };

  // Click: pick the neuron under the pointer. Shift-drag: select the neurons inside the box.
  const pointer = (e: React.PointerEvent) => {
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    return { x: e.clientX - rect.left, y: e.clientY - rect.top };
  };
  const onPointerDown = (e: React.PointerEvent) => {
    const p = pointer(e);
    if (e.shiftKey && scene.current) {
      scene.current.controls.enabled = false;
      setBox({ x0: p.x, y0: p.y, x1: p.x, y1: p.y });
    } else if (e.button === 0 && scene.current && touchAt(p.x, p.y, true)) {
      // (It doesn't turn the view then.)
      touching.current = true;
      scene.current.controls.enabled = false;
      setHover(null);
      setLink(null);
    }
    (e.currentTarget as HTMLElement).dataset.down = `${p.x},${p.y}`;
  };
  const onPointerMove = (e: React.PointerEvent) => {
    const p = pointer(e);
    if (box) {
      setBox({ ...box, x1: p.x, y1: p.y });
      return;
    }
    if (touching.current) return void touchAt(p.x, p.y, true);
    if (touchBody && !e.buttons) touchAt(p.x, p.y, false);
    // While dragging (orbiting), or with tooltips off, no tooltip; otherwise look for a neuron, at most once per
    // animation frame.
    if (e.buttons || !tooltips) {
      if (hover) setHover(null);
      if (link) setLink(null);
      return;
    }
    cancelAnimationFrame(hoverFrame.current);
    hoverFrame.current = requestAnimationFrame(() => {
      const neuron = neuronAt(p.x, p.y);
      setHover(neuron === undefined ? null : { neuron, x: p.x, y: p.y });
      const synapse = neuron === undefined ? synapseAt(p.x, p.y) : undefined;
      setLink(synapse === undefined ? null : { synapse, x: p.x, y: p.y });
    });
  };
  const onPointerLeave = () => {
    cancelAnimationFrame(hoverFrame.current);
    setHover(null);
    setLink(null);
    if (!touching.current) setTouched(null);
  };
  const onPointerUp = (e: React.PointerEvent) => {
    const s = scene.current;
    if (!s) return;
    if (touching.current) return letGo();
    const p = pointer(e);
    const [dx, dy] = ((e.currentTarget as HTMLElement).dataset.down ?? "0,0").split(",").map(Number) as [number, number];
    if (box) {
      const [x0, x1] = [Math.min(box.x0, p.x), Math.max(box.x0, p.x)];
      const [y0, y1] = [Math.min(box.y0, p.y), Math.max(box.y0, p.y)];
      const v = new THREE.Vector3();
      const inside = network.listed
        .filter((_, i) => {
          v.fromArray(s.places, i * 3).project(s.camera);
          const sx = ((v.x + 1) / 2) * width;
          const sy = ((1 - v.y) / 2) * height;
          return v.z < 1 && sx >= x0 && sx <= x1 && sy >= y0 && sy <= y1;
        })
        .map((n) => n.index);
      setBox(null);
      s.controls.enabled = true;
      if (inside.length) callbacks.current.onRegion(inside);
      return;
    }
    if (Math.hypot(p.x - dx, p.y - dy) > 4) return; // a drag (orbit), not a click
    const hit = neuronAt(p.x, p.y);
    if (hit !== undefined) callbacks.current.onPick(hit);
  };

  /** Beside the pointer, on whichever side has room: below it in the top half, above it in the bottom half. */
  const beside = ({ x, y }: { x: number; y: number }) => ({
    left: x + 16 + 220 > width ? undefined : x + 16,
    right: x + 16 + 220 > width ? width - x + 16 : undefined,
    top: y < height / 2 ? y + 12 : undefined,
    bottom: y < height / 2 ? undefined : height - y + 12,
  });
  const hoveredSynapse = link && !hover ? network.synapses[link.synapse] : undefined;
  const hoveredPath = hoveredSynapse && pathOf(network, hoveredSynapse);
  const hoveredNeuron = hover ? network.neurons.at(hover.neuron) : undefined;
  const spikedJustNow = hover !== null && scene.current !== null && performance.now() - (scene.current.flash[placeOf(hover.neuron) ?? -1] ?? 0) < 500;

  return (
    <div className="flex flex-col gap-1">
      <div
        ref={mount}
        data-testid="network-3d"
        className="relative cursor-grab touch-none"
        style={{ width, height }}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerLeave={onPointerLeave}
        onPointerCancel={letGo}
      >
        {touchBody && (touched || touch?.note) && (
          <div className="pointer-events-none absolute bottom-2 left-2 z-10 rounded-md border bg-popover/90 px-2 py-1 text-xs text-popover-foreground" data-testid="touch-note" data-held={touched?.held ?? false}>
            {touch?.note ?? feltBy(touched!.neurons.map((n) => network.neurons.at(n)?.name ?? `${n}`), touched!.held)}
          </div>
        )}
        {/* (hidden while shift or ctrl is held, to show the neuron's connections unobstructed) */}
        {hover && hoveredNeuron && !keys.shift && !keys.ctrl && (
          <div
            role="tooltip"
            data-testid="neuron-tooltip"
            className="pointer-events-none absolute z-10 min-w-48 rounded-md border bg-popover px-3 py-2 text-xs text-popover-foreground shadow-md"
            style={beside(hover)}
          >
            <div className="mb-1 flex items-center gap-2 text-sm font-medium">
              <span className="inline-block size-2 rounded-full" style={{ background: hoveredNeuron.inhibitory ? "#d3a6c3" : "#8fb3cf" }} />
              {hoveredNeuron.name}
              {spikedJustNow && <span className="rounded bg-[#ff8c00] px-1 text-[10px] text-black">spike</span>}
            </div>
            <div className="text-muted-foreground">
              {hoveredNeuron.kind.replace("_", " ")} · {hoveredNeuron.inhibitory ? "inhibitory" : "excitatory"}
            </div>
            <div className="tabular-nums text-muted-foreground">
              ({hoveredNeuron.position?.map((v) => fmt(v)).join(", ")}) µm
            </div>
            {describe?.(hover.neuron)}
            {queryState && (
              <div className="mt-1.5 grid grid-cols-[auto_1fr] gap-x-3 tabular-nums" data-testid="neuron-tooltip-state">
                <span className="text-muted-foreground">Membrane</span>
                <span>{hoverState ? `${fmt(hoverState.membraneMv, 2)} mV` : "…"}</span>
                <span className="text-muted-foreground">Threshold shift</span>
                <span>{hoverState ? `${fmt(hoverState.intrinsicMv, 2)} mV` : "…"}</span>
                <span className="text-muted-foreground">Spikes</span>
                <span>{hoverState ? hoverState.spikes.toLocaleString() : "…"}</span>
                <span className="text-muted-foreground">Last spike</span>
                <span data-testid="tooltip-last-spike">{hoverState ? lastSpikeText(hoverState) : "…"}</span>
                {hoverState?.tonic && (
                  <>
                    <span className="text-muted-foreground">Firing</span>
                    <span>tonically</span>
                  </>
                )}
              </div>
            )}
          </div>
        )}
        {link && hoveredSynapse && hoveredPath && !keys.shift && !keys.ctrl && (
          <div
            role="tooltip"
            data-testid="connection-tooltip"
            className="pointer-events-none absolute z-10 min-w-48 rounded-md border bg-popover px-3 py-2 text-xs text-popover-foreground shadow-md"
            style={beside(link)}
          >
            <div className="mb-1 text-sm font-medium">
              {network.neurons.at(hoveredSynapse.pre)?.name} → {network.neurons.at(hoveredSynapse.post)?.name}
            </div>
            <div className="text-muted-foreground">{hoveredSynapse.inhibitory ? "inhibitory" : "excitatory"} connection</div>
            <div className="mt-1.5 grid grid-cols-[auto_1fr] gap-x-3 tabular-nums">
              <span className="text-muted-foreground">Length</span>
              <span>{fmt(lengthOf(hoveredPath))} µm</span>
              {hoveredPath.length > 2 && (
                <>
                  <span className="text-muted-foreground">Straight line</span>
                  <span>{fmt(lengthOf([hoveredPath[0]!, hoveredPath.at(-1)!]))} µm (leaves the shape)</span>
                </>
              )}
              {hoveredSynapse.delayMs !== undefined && (
                <>
                  <span className="text-muted-foreground">Delay</span>
                  <span>{fmt(hoveredSynapse.delayMs, 3)} ms</span>
                </>
              )}
            </div>
          </div>
        )}
        {box && (
          <div
            className="pointer-events-none absolute border border-highlight bg-foreground/5"
            style={{
              left: Math.min(box.x0, box.x1),
              top: Math.min(box.y0, box.y1),
              width: Math.abs(box.x1 - box.x0),
              height: Math.abs(box.y1 - box.y0),
              borderColor: "var(--highlight)",
            }}
          />
        )}
      </div>
      <p className="text-xs text-muted-foreground">
        {network.listed.length < network.neurons.length &&
          `Showing ${network.listed.length.toLocaleString()} of ${network.neurons.length.toLocaleString()} neurons, some of each population. `}
        {tooltips
          ? `Hover a neuron for its ${queryState ? "state" : "details"} and outgoing connections (shift: only those, ctrl: the incoming ones)${network.synapses.length === 0 ? "," : `, or a${network.synapses.length > HOVER_ANY_UP_TO ? " selected neuron's" : ""} connection for its length and delay;`} drag`
          : "Drag"}{" "}
        to orbit, shift- or ctrl-scroll (or pinch) to zoom,{" "}
        {pickHint ?? "click a neuron to inspect it, shift-drag to select a region for the raster."}
        {touchBody && " Press on the body to touch it, for as long as you hold it."}
        {" Blue connections are excitatory, pink inhibitory."}
        {sensors.length > 0 && " Green diamonds are sensors, with lines to the neurons they drive; they light up while their data flows."}
      </p>
    </div>
  );
}
