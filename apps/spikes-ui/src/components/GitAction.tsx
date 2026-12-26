import { type FormEvent, type ReactNode, useState } from "react";
import { toast } from "sonner";
import { Notice } from "@/components/kit";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { useLayoutDraft } from "../activeView";
import { errorText, touches } from "../git";
import { refreshGit } from "../gitStore";
import { reloadProject } from "../openProject";
import { saveProject, useUnsaved } from "../saveProject";
import { useProject } from "../store";
import { baseName, topicOf } from "../topic";

/** Something that changes a topic's files on disk, to confirm first. */
export interface GitAction {
  title: string;
  about: ReactNode;
  /** The button's words. */
  button: string;
  /** What would be lost for good, if anything. */
  loses?: string;
  /** The files or folders it changes, from the topic's folder. */
  paths: string[];
  /** Does it; what to say after. */
  run: () => Promise<string>;
}

/**
 * Asks before changing files on disk. When they're the open project's, its unsaved edits are saved first (or nothing
 * happens), and the project is read again after.
 */
export function GitActionDialog({ topic, action, onClose }: { topic: string; action: GitAction; onClose: () => void }) {
  const folder = useProject((s) => s.folder);
  const unsaved = useUnsaved();
  const draft = useLayoutDraft((s) => s.draft !== null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const open = topicOf(folder, [topic]) === null ? null : baseName(folder!);
  const affected = open !== null && touches(action.paths, open);
  const saveFirst = affected && unsaved;
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      if (saveFirst) await saveProject();
      toast.success(await action.run());
    } catch (err) {
      setError(errorText(err));
      setBusy(false);
      await refreshGit(); // (saved, perhaps)
      return;
    }
    if (affected) {
      try {
        await reloadProject();
      } catch (err) {
        toast.error(`${open} couldn't be read again, so the app still has it as it was`, { description: errorText(err), duration: 10_000 });
      }
    }
    await refreshGit();
    onClose();
  };
  return (
    <Dialog open onOpenChange={(o) => !o && !busy && onClose()}>
      <DialogContent data-testid="git-action">
        <form onSubmit={(e) => void submit(e)} className="grid gap-4">
          <DialogHeader>
            <DialogTitle>{action.title}</DialogTitle>
            <DialogDescription>{action.about}</DialogDescription>
          </DialogHeader>
          {action.loses && (
            <Notice tone="warning" data-testid="git-action-loses">
              {action.loses}
            </Notice>
          )}
          {saveFirst && (
            <Notice tone="warning" data-testid="git-action-unsaved">
              {open} is open, and has unsaved edits. They&apos;re saved first.
            </Notice>
          )}
          {affected && draft && <Notice tone="warning">The chart layout has unsaved edits: they&apos;re dropped if its file changes.</Notice>}
          {error && (
            <Notice tone="error" data-testid="git-action-error">
              <span className="whitespace-pre-wrap">{error}</span>
            </Notice>
          )}
          <DialogFooter>
            <Button type="button" variant="outline" disabled={busy} onClick={onClose}>
              Cancel
            </Button>
            <Button type="submit" variant={action.loses ? "destructive" : "default"} disabled={busy} data-testid="git-action-ok">
              {saveFirst ? `Save, then ${action.button.toLowerCase()}` : action.button}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
