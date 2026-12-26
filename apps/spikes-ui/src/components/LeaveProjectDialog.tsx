import { useState } from "react";
import { Notice } from "@/components/kit";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { errorText } from "../git";
import { saveProject } from "../saveProject";

/** The open project has unsaved edits, and is about to make way (`onLeave`). */
export function LeaveProjectDialog({ name, onLeave, onClose }: { name: string; onLeave: () => void; onClose: () => void }) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const save = async () => {
    setBusy(true);
    setError(null);
    try {
      if ((await saveProject()) !== null) return onLeave();
    } catch (e) {
      setError(errorText(e));
    }
    setBusy(false);
  };
  return (
    <Dialog open onOpenChange={(o) => !o && !busy && onClose()}>
      <DialogContent data-testid="leave-project">
        <DialogHeader>
          <DialogTitle>Save the changes to {name}?</DialogTitle>
          <DialogDescription>It has edits that aren&apos;t saved. Without saving, they&apos;re lost once it&apos;s closed.</DialogDescription>
        </DialogHeader>
        {error && <Notice tone="error">{error}</Notice>}
        <DialogFooter>
          <Button variant="outline" disabled={busy} onClick={onClose}>
            Cancel
          </Button>
          <Button variant="outline" disabled={busy} onClick={onLeave} data-testid="leave-project-discard">
            Don&apos;t save
          </Button>
          <Button disabled={busy} onClick={() => void save()} data-testid="leave-project-save">
            Save
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
