import { FolderInput, Trash2 } from "lucide-react";
import { useEffect, useState } from "react";
import { Notice } from "@/components/kit";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { pickFolder } from "../files";
import { errorText } from "../git";
import { refreshGit, usesGit, useVersionControl } from "../gitStore";
import { projectClosed } from "../openProject";
import { useUnsaved } from "../saveProject";
import { useProject } from "../store";
import { moveProjectOut, type ProjectLinks, projectLinks, trashProject } from "../topicFiles";

/** Takes a project out of its topic. It's a folder in the topic's, so its files go somewhere: to another folder, or the
 *  Trash. */
export function RemoveProjectDialog({ topic, name, folder, onRemoved, onClose }: { topic: string; name: string; folder: string; onRemoved: () => Promise<void>; onClose: () => void }) {
  const open = useProject((s) => s.folder) === folder;
  const unsaved = useUnsaved() && open;
  const git = useVersionControl((s) => usesGit(s.choices[topic]));
  const [links, setLinks] = useState<ProjectLinks | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    projectLinks(topic, name).then(
      (l) => live && setLinks(l),
      (e: unknown) => live && setError(errorText(e)),
    );
    return () => {
      live = false;
    };
  }, [topic, name]);
  const perform = async (what: () => Promise<boolean>) => {
    setBusy(true);
    setError(null);
    try {
      if (await what()) {
        if (open) projectClosed();
        await onRemoved();
        await refreshGit();
        return onClose();
      }
    } catch (e) {
      setError(errorText(e));
      await onRemoved(); // (it may have gone part of the way)
    }
    setBusy(false);
  };
  const off = busy || unsaved || links === null;
  return (
    <Dialog open onOpenChange={(o) => !o && !busy && onClose()}>
      <DialogContent data-testid="remove-project">
        <DialogHeader>
          <DialogTitle>Remove {name} from the topic?</DialogTitle>
          <DialogDescription>
            A topic&apos;s projects are the folders in it, so removing one moves its folder: to a place you choose, or to the Trash.
            {git && " Versions you committed stay in the topic's history."}
          </DialogDescription>
        </DialogHeader>
        {unsaved && (
          <Notice tone="warning" data-testid="remove-project-unsaved">
            It&apos;s open and has unsaved edits. Save or close it first.
          </Notice>
        )}
        {open && !unsaved && <Notice>It&apos;s open, and is closed first.</Notice>}
        {links && links.usedBy.length > 0 && (
          <Notice tone="warning" data-testid="remove-project-used">
            {links.usedBy.join(", ")} {links.usedBy.length === 1 ? "uses" : "use"} its files, and won&apos;t find them any more.
          </Notice>
        )}
        {links?.usesOthers && <Notice tone="warning">It uses files of other projects in the topic, and won&apos;t find them in another place.</Notice>}
        {error && (
          <Notice tone="error" data-testid="remove-project-error">
            {error}
          </Notice>
        )}
        <DialogFooter>
          <Button variant="outline" disabled={busy} onClick={onClose}>
            Cancel
          </Button>
          <Button
            variant="outline"
            disabled={off}
            onClick={() =>
              void perform(async () => {
                const to = await pickFolder(`Choose where the folder ${name} goes`);
                if (to === null) return false;
                await moveProjectOut(topic, name, to);
                return true;
              })
            }
            data-testid="remove-project-move"
          >
            <FolderInput data-icon="inline-start" />
            Move to…
          </Button>
          <Button variant="destructive" disabled={off} onClick={() => void perform(() => trashProject(topic, name).then(() => true))} data-testid="remove-project-trash">
            <Trash2 data-icon="inline-start" />
            Move to Trash
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
