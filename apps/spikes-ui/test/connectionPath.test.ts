import type { Network } from "@spikes/client";
import { describe, expect, it } from "vitest";
import { lengthOf, nearestPath, pathOf, pushPieces } from "../src/connectionPath";

const network = { neurons: [{ position: [0, 0, 0] }, { position: [30, 40, 0] }, {}] } as unknown as Network;
/** Seen from straight above. */
const above = ([x, y]: readonly [number, number, number]) => ({ x, y });

describe("a connection's way", () => {
  it("is straight, or goes by its corners, from the sender to the receiver", () => {
    expect(pathOf(network, { pre: 1, post: 0 })).toEqual([[30, 40, 0], [0, 0, 0]]);
    const bent = pathOf(network, { pre: 0, post: 1, corners: [[30, 0, 0]] })!;
    expect(bent).toEqual([[0, 0, 0], [30, 0, 0], [30, 40, 0]]);
    expect([lengthOf(pathOf(network, { pre: 0, post: 1 })!), lengthOf(bent)]).toEqual([50, 70]);
    const points: number[] = [];
    expect(pushPieces(points, bent)).toBe(2);
    expect(points).toEqual([0, 0, 0, 30, 0, 0, 30, 0, 0, 30, 40, 0]);
  });

  it("isn't known if an end's position isn't", () => {
    expect(pathOf(network, { pre: 0, post: 2 })).toBe(null);
  });
});

describe("the way nearest to the pointer", () => {
  const paths = [
    [[0, 0, 0], [100, 0, 0]],
    null,
    [[0, 20, 0], [50, 10, 0], [100, 20, 0]],
  ] as Array<Array<[number, number, number]> | null>;

  it("goes by all pieces of a bent one", () => {
    expect(nearestPath(paths, above, { x: 50, y: 8 }, 5)).toBe(2);
    expect(nearestPath(paths, above, { x: 50, y: 2 }, 5)).toBe(0);
    expect(nearestPath(paths, above, { x: 50, y: 30 }, 5)).toBe(undefined); // too far
    expect(nearestPath(paths, above, { x: 120, y: 0 }, 5)).toBe(undefined); // past its end
  });

  it("leaves out what is behind the viewer", () => {
    expect(nearestPath(paths, () => null, { x: 50, y: 2 }, 5)).toBe(undefined);
  });
});
