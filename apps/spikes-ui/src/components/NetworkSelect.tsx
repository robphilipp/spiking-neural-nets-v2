import type { ProtocolClient } from "@spikes/client";
import { Info } from "lucide-react";
import { useState } from "react";
import { Choice } from "@/components/kit";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { networkDoc } from "../docComment";
import { switchNetwork } from "../launch";
import { networkLabel, viewFor } from "../project";
import { useProject, useSession } from "../store";
import { DocTip } from "./DocTip";

/**
 * The Run page's choice of network, for a project with several: another one is built at once, with the same input file
 * and run settings (stopping the run). It asks first when that would lose changes to the chart layout: when they
 * aren't saved (`layoutModified`), and the other network has another layout.
 */
export function NetworkSelect({
  client,
  busy,
  layoutModified,
  onBusy,
  onError,
}: {
  client: ProtocolClient | null;
  busy: boolean;
  layoutModified: boolean;
  onBusy: (busy: boolean) => void;
  onError: (error: string | null) => void;
}) {
  const project = useProject((s) => s.project);
  const errors = useProject((s) => s.networkErrors);
  const description = useSession((s) => s.description);
  /** The network waiting for an answer about the layout's changes. */
  const [asking, setAsking] = useState<string | null>(null);
  if (!project.networks) return null;

  const go = async (name: string) => {
    setAsking(null);
    if (!client) return;
    onError(null);
    onBusy(true);
    try {
      await switchNetwork(client, name);
    } catch (e) {
      onError(e instanceof Error ? e.message : String(e));
    } finally {
      onBusy(false);
    }
  };
  const choose = (name: string) => {
    if (name === project.network || busy) return;
    if (name in errors) return onError(`${name} can't be used: ${errors[name]}`);
    const layout = (network: string) => viewFor(project, network, project.selectedInputs);
    if (layoutModified && layout(name) !== layout(project.network)) setAsking(name);
    else void go(name);
  };
  const doc = networkDoc(description);
  return (
    <>
      <Choice
        label="Network"
        width={210}
        value={project.network}
        onChange={choose}
        options={project.networks.map((n) => ({ value: n, label: networkLabel(n) }))}
        testId="network-file"
      />
      {doc && (
        <DocTip doc={doc} testId="network-description">
          <button type="button" className="flex w-fit items-center gap-1 pb-2 text-xs text-muted-foreground hover:text-foreground" data-testid="network-info">
            <Info className="size-3.5" />
            About this network
          </button>
        </DocTip>
      )}
      <Dialog open={asking !== null} onOpenChange={(o) => !o && setAsking(null)}>
        <DialogContent data-testid="switch-network-dialog">
          <DialogHeader>
            <DialogTitle>Lose the changes to the layout?</DialogTitle>
            <DialogDescription>
              {asking && networkLabel(asking)} has another chart layout, and the changes to this one aren't saved. To keep them, cancel and use Save layout first.
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="outline" onClick={() => setAsking(null)} data-testid="switch-network-cancel">
              Cancel
            </Button>
            <Button onClick={() => asking && void go(asking)} data-testid="switch-network-confirm">
              Switch and lose them
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  );
}
