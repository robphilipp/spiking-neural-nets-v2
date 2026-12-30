// A touch on the network's body with the mouse (see touch3d.ts for where it is): as long as it lasts, the neurons that feel it
// get input at random times, each its own, as their `touch` in the network file says. It goes to the engine as a sensor, so it
// is in the recording, and ends by itself if the app stops sending.

import type { Network, Sensor, SensorSpec } from "@spikes/client";

/** What the sensor is called. (The Run page doesn't show it among the sensors.) */
export const TOUCH_SENSOR = "touch with the mouse";
/** Each sample is this long. */
const SAMPLE_MS = 20;
/** A touch lasts at least this long in the simulation, so that a click is one too; but no longer than this at the mouse. */
export const LEAST_MS = 300;
const LEAST_AT_MOST_MS = 2000;
const CATCH_UP_MS = 1000;

type Client = { connectSensor(session: number, spec: SensorSpec): Promise<Sensor> };

export class TouchInput {
  /** For each different rate and input: its neurons, one channel each, and its sensor once it's connected. */
  private readonly groups: { neurons: number[]; spec: SensorSpec; sensor?: Sensor }[];
  private connecting: Promise<unknown> | null = null;
  private touched = new Set<number>();
  /** While it's touched: when the next sample starts, and when the touch ends (Infinity: while it's held), by {@link now}. */
  private next = 0;
  private start = 0;
  private end = 0;
  private timer: ReturnType<typeof setInterval> | undefined;
  private closed = false;

  constructor(
    private readonly client: Client,
    private readonly session: number,
    network: Pick<Network, "body">,
    private readonly onError: (message: string) => void,
    private readonly now: () => number = () => performance.now(),
  ) {
    this.groups = (network.body?.touch ?? []).map(({ rateHz, inputMv, members }) => {
      const neurons = members.flatMap(([first, end]) => Array.from({ length: end - first }, (_, i) => first + i));
      return { neurons, spec: { name: TOUCH_SENSOR, targets: neurons.map((n) => [n]), encoding: { type: "rate", maxHz: rateHz, mv: inputMv }, bufferWhilePaused: false } };
    });
  }

  /** Touches these neurons until {@link release}; again while it's held, these instead. */
  press(neurons: Iterable<number>) {
    if (this.closed) return;
    this.touched = new Set(neurons);
    if (this.end === Infinity) return;
    this.start = this.now();
    this.end = Infinity;
    this.connecting ??= Promise.all(this.groups.map(async (g) => void (g.sensor = await this.client.connectSensor(this.session, g.spec))));
    void this.connecting.then(
      () => {
        if (this.closed) return this.disconnect();
        if (this.timer) return;
        // (It starts only now, and is as long as it was.)
        this.next = this.now();
        this.end += this.next - this.start;
        this.start = this.next;
        this.send();
        this.timer = setInterval(() => this.send(), SAMPLE_MS);
      },
      (e: unknown) => {
        this.connecting = null;
        this.fail(e);
      },
    );
  }

  /** Lets go. `speed`: simulated seconds in a second. */
  release(speed = 1) {
    if (this.end !== Infinity) return;
    this.end = Math.max(this.now(), this.start + Math.min(LEAST_MS / speed, LEAST_AT_MOST_MS));
  }

  /** Ends the touch and disconnects. */
  close() {
    this.closed = true;
    this.stop();
    this.disconnect();
  }

  private send() {
    const now = this.now();
    // (A page busy with drawing sends late, all that's due by then: the engine takes it one after the other. Only after a long
    // pause of the page there's nothing to catch up on.)
    if (now - this.next > CATCH_UP_MS) this.next = now;
    try {
      for (; this.next <= now; this.next += SAMPLE_MS) {
        if (this.next >= this.end) return this.stop();
        for (const { neurons, sensor } of this.groups) {
          const values = neurons.map((n) => (this.touched.has(n) ? 1 : 0));
          if (values.includes(1)) sensor!.sendSamples(BigInt(Math.round(this.next * 1e6)), SAMPLE_MS * 1e6, neurons.length, values);
        }
      }
    } catch (e) {
      this.fail(e);
    }
  }

  private stop() {
    clearInterval(this.timer);
    this.timer = undefined;
    this.end = 0;
  }

  private fail(e: unknown) {
    this.stop();
    this.onError(`The touch didn't get to the network: ${e instanceof Error ? e.message : String((e as { message?: string })?.message ?? e)}`);
  }

  private disconnect() {
    for (const g of this.groups) {
      void g.sensor?.disconnect().catch(() => {}); // (fine if the engine already forgot it)
      g.sensor = undefined;
    }
  }
}
