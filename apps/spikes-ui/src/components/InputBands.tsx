import type { Band } from "../inputBands";

export interface BandRect {
  band: Band;
  x: number;
  width: number;
}

/** Pixel rects (x from the plot area's left, width) for the bands within `domain` (ms); outside ones dropped, partial ones clipped. */
export function bandRects(bands: Band[], domain: [number, number], width: number): BandRect[] {
  const [d0, d1] = domain;
  if (!(d1 > d0) || width <= 0) return [];
  const px = (ms: number) => ((ms - d0) / (d1 - d0)) * width;
  return bands
    .filter((b) => b.toMs > d0 && b.fromMs < d1)
    .map((band) => {
      const x = px(Math.max(band.fromMs, d0));
      return { band, x, width: Math.max(1, px(Math.min(band.toMs, d1)) - x) };
    });
}

/** The input bands behind a time chart: an SVG over the plot area (inside `margin`), `timeDomain` in ms. */
export function InputBands({
  bands,
  timeDomain,
  width,
  height,
  margin,
}: {
  bands: Band[];
  timeDomain: [number, number];
  width: number;
  height: number;
  margin: { left: number; right: number; top: number; bottom: number };
}) {
  const w = Math.max(0, width - margin.left - margin.right);
  const h = Math.max(0, height - margin.top - margin.bottom);
  return (
    <svg
      data-testid="view-bands"
      className="absolute"
      style={{ left: margin.left, top: margin.top, width: w, height: h, pointerEvents: "none" }}
      width={w}
      height={h}
    >
      {bandRects(bands, timeDomain, w).map(({ band, x, width: bw }, i) => (
        <rect
          key={i}
          data-testid="view-band"
          data-from-ms={Math.round(band.fromMs)}
          data-to-ms={Math.round(band.toMs)}
          x={x}
          y={0}
          width={bw}
          height={h}
          fill={band.color ?? "var(--muted-foreground)"}
          fillOpacity={0.15}
        >
          <title>{band.label}</title>
        </rect>
      ))}
    </svg>
  );
}
