import { type Network, unlocated } from "@spikes/client";
import { useEffect, useState } from "react";
import { useConnection } from "./connection";
import type { InputFile } from "./inputFile";
import { locateNeurons, positionTargets } from "./positions";
import { useSession } from "./store";

/** The session's network, as a new object once it has the positions that the file's layouts go by. */
export function useLocated(network: Network | null, file: InputFile | null): Network | null {
  const { client } = useConnection();
  const id = useSession((s) => s.id);
  const [located, setLocated] = useState<{ of: Network; network: Network } | null>(null);
  useEffect(() => {
    if (!client || id === null || !network || !file) return;
    const missing = unlocated(network, positionTargets(file, network));
    if (!missing.length) return;
    locateNeurons(client, id, network, missing)
      .then(() => setLocated({ of: network, network: { ...network } }))
      .catch(() => {});
  }, [client, id, network, file]);
  return located?.of === network ? located.network : network;
}
