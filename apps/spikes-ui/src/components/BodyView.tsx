import type { Frame, Network } from "@spikes/client";
import { useEffect, useMemo, useRef, useState } from "react";
import type { Observable } from "rxjs";
import { Body, centerLine, halfWidth, musclesOf, placeMuscles, SECTIONS } from "../body";
import type { BodySpec } from "../chartView";
import { spikeNeurons, spikeTimes } from "../live";
import { cssColor, useThemeMode } from "../theme";

/** The sides' colors; a side's part is drawn in it as strongly as its muscles pull. */
const BACK = "#2a78d6";
const BELLY = "#e34948";
/** A muscle at this rate (Hz) has its side's full color. */
const FULL_COLOR_HZ = 40;

interface Props {
  network: Network;
  /** The whole network's frames. */
  frames: Observable<Frame>;
  /** Its muscles, if they aren't the network's own body's, and how strongly it bends. */
  spec: BodySpec;
  width: number;
  height: number;
}

/** A body that bends as the muscles along its back and its belly pull (see body.ts). */
export function BodyView({ network, frames, spec, width, height }: Props) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const mode = useThemeMode();
  /** The frames don't say which neurons fired (a very large network's). */
  const [blind, setBlind] = useState(false);
  // (By what they say: a layout being edited gives new objects each time.)
  const key = JSON.stringify([spec.back, spec.belly]);
  const chosen = spec.back !== undefined;
  const found = useMemo(() => musclesOf(network, spec), [network, key]); // eslint-disable-line react-hooks/exhaustive-deps
  const muscles = useMemo(() => placeMuscles(found?.back ?? [], found?.belly ?? [], network.shape), [network, found]);
  const missing = muscles.back.length === 0 || muscles.belly.length === 0;
  const body = useMemo(() => (missing ? null : new Body(muscles, spec.bend, network.body ?? undefined)), [muscles, missing, spec.bend, network]);

  useEffect(() => {
    const c = canvas.current;
    if (!body || !c) return;
    const [outline, fill] = [cssColor("--muted-foreground"), cssColor("--muted")];
    let waiting = 0;
    const draw = () => {
      waiting = 0;
      drawBody(c, body, width, height, { outline, fill });
    };
    const soon = () => (waiting ||= requestAnimationFrame(draw));
    soon();
    const sub = frames.subscribe((f) => {
      const neurons = spikeNeurons(f);
      setBlind(neurons === null && !!f.spikeBins);
      const times = spikeTimes(f);
      body.add({ t0Ms: f.header.t0Ms, t1Ms: f.header.t1Ms, neurons: neurons ?? [], ...(times ? { times } : {}) });
      soon();
    });
    return () => {
      sub.unsubscribe();
      cancelAnimationFrame(waiting);
    };
  }, [body, frames, width, height, mode]);

  if (missing)
    return (
      <p className="text-sm text-muted-foreground" data-testid="body-missing">
        {!found ? (
          <>
            Which neurons are the muscles? The network file has no <code>body</code>, and the layout gives no <code>back</code> and <code>belly</code>.
          </>
        ) : (
          <>
            {chosen ? "The layout's" : "The network's"} <code>{muscles.back.length === 0 ? "back" : "belly"}</code> {chosen ? "picks" : "has"} no neurons in this network (or none whose position is known).
          </>
        )}
      </p>
    );
  return (
    <div className="grid gap-1">
      <canvas ref={canvas} style={{ width, height }} role="img" aria-label="A body that bends as its muscles pull" data-testid="body-view" />
      <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-muted-foreground">
        {[
          { name: "Back", color: BACK, count: muscles.back.length },
          { name: "Belly", color: BELLY, count: muscles.belly.length },
        ].map((s) => (
          <span key={s.name} className="flex items-center gap-1.5">
            <span className="h-2 w-4 rounded-sm" style={{ background: s.color }} />
            {s.name} ({s.count} muscles)
          </span>
        ))}
        <span>{blind ? "This network is too large to show which muscles fire." : "The stronger the color, the harder it pulls. The shape only: it doesn't move along."}</span>
      </div>
    </div>
  );
}

function drawBody(canvas: HTMLCanvasElement, body: Body, width: number, height: number, colors: { outline: string; fill: string }) {
  const ratio = window.devicePixelRatio || 1;
  const [w, h] = [Math.round(width * ratio), Math.round(height * ratio)];
  if (canvas.width !== w || canvas.height !== h) Object.assign(canvas, { width: w, height: h });
  const g = canvas.getContext("2d");
  if (!g) return;
  g.setTransform(ratio, 0, 0, ratio, 0, 0);
  g.clearRect(0, 0, width, height);
  const line = centerLine(body.bend);
  // As large at any bend that fits, so that it doesn't seem to grow and shrink; smaller only where it wouldn't fit.
  const extent = (key: "x" | "y") => 2 * Math.max(...line.map((p) => p[key])) + 0.08;
  const length = Math.min(width * 0.9, height * 1.7, width / extent("x"), height / extent("y"));
  /** The point `side` half-widths off the center line (1: the back's edge). */
  const at = (i: number, side: number): [number, number] => {
    const p = line[i]!;
    const off = side * halfWidth(i / SECTIONS);
    return [width / 2 + (p.x - Math.sin(p.angle) * off) * length, height / 2 - (p.y + Math.cos(p.angle) * off) * length];
  };
  const path = (points: [number, number][]) => {
    g.beginPath();
    points.forEach(([x, y], i) => (i === 0 ? g.moveTo(x, y) : g.lineTo(x, y)));
    g.closePath();
  };
  const places = line.map((_, i) => i);
  const outline = [...places.map((i) => at(i, 1)), ...places.toReversed().map((i) => at(i, -1))];
  path(outline);
  g.fillStyle = colors.fill;
  g.fill();
  for (const [side, color, hz] of [
    [1, BACK, body.backHz],
    [-1, BELLY, body.bellyHz],
  ] as const) {
    g.fillStyle = color;
    for (let s = 0; s < SECTIONS; s++) {
      g.globalAlpha = Math.min(1, hz[s]! / FULL_COLOR_HZ);
      if (g.globalAlpha < 0.01) continue;
      path([at(s, side), at(s + 1, side), at(s + 1, side * 0.25), at(s, side * 0.25)]);
      g.fill();
    }
  }
  g.globalAlpha = 1;
  path(outline);
  g.strokeStyle = colors.outline;
  g.lineWidth = 1.5;
  g.lineJoin = "round";
  g.stroke();
  // For tests: how much it bends, as a mean over its length (above 0 toward the back), and at the most.
  canvas.dataset.bend = (body.bend.reduce((a, b) => a + b, 0) / SECTIONS).toFixed(2);
  canvas.dataset.most = body.bend.reduce((a, b) => Math.max(a, Math.abs(b)), 0).toFixed(2);
}
