import type { Network } from "@spikes/client";
import { beforeEach, describe, expect, it } from "vitest";
import { forget, opened, runFailed, stateChanged, useSession, wentOn } from "../src/store";

const network = { listed: [] } as unknown as Network;
const failure = { message: "the machine lab (h:1) is lost: it said nothing for 30 s", goOnFromMs: 12_400 };

describe("a run that failed", () => {
  beforeEach(() => forget());

  it("says why, and where it can go on from, until it does", () => {
    opened({ id: 1, name: "n", description: "", state: "running", simMs: 15_000, network });
    useSession.setState({ builtNodes: ["lab=h:1", "h:2"] });
    runFailed(failure);
    stateChanged("failed");
    expect(useSession.getState()).toMatchObject({ state: "failed", failure });

    // (The engine tells of the new state before it answers.)
    stateChanged("ready");
    stateChanged("running");
    const { build } = useSession.getState();
    wentOn(network, ["h:2"]);
    expect(useSession.getState()).toMatchObject({ state: "running", failure: null, builtNodes: ["h:2"], build: build + 1 });
  });

  it("is known in a session opened afterwards", () => {
    opened({ id: 1, name: "n", description: "", state: "failed", simMs: 0, network, failure });
    expect(useSession.getState().failure).toEqual(failure);
    opened({ id: 2, name: "m", description: "", state: "ready", simMs: 0, network });
    expect(useSession.getState().failure).toBeNull();
  });
});
