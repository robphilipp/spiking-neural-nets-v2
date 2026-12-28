import type { NodeCheck } from "@spikes/client";
import { useState } from "react";
import { colorOf, pingAxis } from "../machines";

export const ms = (x: number) => `${x < 10 ? x.toFixed(x < 1 ? 2 : 1) : Math.round(x)} ms`;

/** The room above and below the dots, and how high they go (px). */
const EDGE = 5;
const HEIGHT = 36;

/** How long each message to each machine and its answer took: a row per machine, all on one logarithmic time axis, with a
 *  dot per message, the first at the top. The line is the average. */
export function PingChart({ nodes }: { nodes: { name: string; check: NodeCheck }[] }) {
  const [near, setNear] = useState<{ node: number; ping: number } | null>(null);
  const axis = pingAxis(nodes.flatMap((n) => n.check.timesMs));
  const top = (i: number, n: number) => EDGE + (n < 2 ? 0.5 : i / (n - 1)) * (HEIGHT - 2 * EDGE);
  return (
    <div className="grid max-w-3xl grid-cols-[auto_minmax(8rem,1fr)_auto] items-center gap-x-3 gap-y-1 text-sm" data-testid="ping-chart">
      {nodes.map(({ name, check }, node) => {
        const times = check.timesMs;
        const shown = near?.node === node ? times[near.ping] : undefined;
        return (
          <div key={node} className="col-span-3 grid grid-cols-subgrid items-center">
            <span className="flex items-center gap-2">
              <span aria-hidden className="inline-block size-2.5 shrink-0 rounded-[2px]" style={{ background: colorOf(node + 1) }} />
              {name}
            </span>
            <div
              className="relative"
              style={{ height: HEIGHT }}
              onPointerLeave={() => setNear(null)}
              onPointerMove={(e) => {
                const box = e.currentTarget.getBoundingClientRect();
                const away = (t: number, i: number) => Math.hypot(axis.at(t) * box.width - (e.clientX - box.left), top(i, times.length) - (e.clientY - box.top));
                let ping = 0;
                times.forEach((t, i) => away(t, i) < away(times[ping]!, ping) && (ping = i));
                setNear(times.length > 0 ? { node, ping } : null);
              }}
            >
              <svg className="absolute inset-0 size-full overflow-visible" role="img" aria-label={times.length > 0 ? `${name}: ${times.length} messages, ${ms(check.roundTripMs!)} on average, from ${ms(Math.min(...times))} to ${ms(check.slowestMs!)}` : `${name}: not reached`}>
                {axis.ticks.map((t) => (
                  <line key={t} x1={`${100 * axis.at(t)}%`} x2={`${100 * axis.at(t)}%`} y1={0} y2={HEIGHT} className="stroke-border" />
                ))}
                {times.map((t, i) => (
                  <circle key={i} cx={`${100 * axis.at(t)}%`} cy={top(i, times.length)} r={near?.node === node && near.ping === i ? 5 : 3} fill={colorOf(node + 1)} fillOpacity={0.6} data-testid="ping" />
                ))}
                {check.roundTripMs !== null && times.length > 0 && (
                  <line x1={`${100 * axis.at(check.roundTripMs)}%`} x2={`${100 * axis.at(check.roundTripMs)}%`} y1={0} y2={HEIGHT} className="stroke-foreground" strokeWidth={2} />
                )}
              </svg>
              {shown !== undefined && (
                <div
                  className="pointer-events-none absolute bottom-full z-10 -translate-x-1/2 rounded-md border bg-popover px-2 py-1 text-xs whitespace-nowrap text-popover-foreground shadow-sm tabular-nums"
                  style={{ left: `${100 * axis.at(shown)}%` }}
                  data-testid="ping-tooltip"
                >
                  {ms(shown)} · message {near!.ping + 1} of {times.length}
                </div>
              )}
            </div>
            <span className="whitespace-nowrap text-muted-foreground tabular-nums" data-testid="round-trip">
              {check.roundTripMs === null ? "—" : `${ms(check.roundTripMs)} (up to ${ms(check.slowestMs ?? check.roundTripMs)})`}
            </span>
          </div>
        );
      })}
      {axis.ticks.length > 0 && (
        <div className="relative col-start-2 h-4 text-xs text-muted-foreground tabular-nums" aria-hidden>
          {axis.ticks.map((t) => (
            <span key={t} className="absolute -translate-x-1/2" style={{ left: `${100 * axis.at(t)}%` }}>
              {t}
            </span>
          ))}
        </div>
      )}
      {axis.ticks.length > 0 && <span className="pl-2 text-xs text-muted-foreground">ms</span>}
      {axis.ticks.length > 0 && <p className="col-span-3 text-xs text-muted-foreground">A dot per message and its answer, the first at the top. The line is the average.</p>}
    </div>
  );
}
