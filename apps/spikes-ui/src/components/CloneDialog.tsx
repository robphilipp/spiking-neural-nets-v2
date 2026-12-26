import { type FormEvent, useState } from "react";
import { Field, Notice } from "@/components/kit";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { inFolderPath, pickFolder } from "../files";
import { errorText, git, repositoryName } from "../git";
import { versionControlChosen } from "../gitStore";
import { RemoteFields, useRemoteForm } from "./RemoteFields";

/** Copies a repository from a remote into a new folder, to open as a topic (`onCloned`). */
export function CloneDialog({ onCloned, onClose }: { onCloned: (folder: string) => void; onClose: () => void }) {
  const form = useRemoteForm(null);
  const [parent, setParent] = useState<string | null>(null);
  const [named, setNamed] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const name = named ?? repositoryName(form.url);
  const usable = name !== "" && !name.startsWith(".") && !/[\\/:]/.test(name);
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      const folder = await inFolderPath(parent!, name);
      await git.clone(form.url, folder, form.typed);
      versionControlChosen(folder, "remote");
      onClose();
      onCloned(folder);
    } catch (err) {
      setError(errorText(err));
      setBusy(false);
    }
  };
  return (
    <Dialog open onOpenChange={(o) => !o && !busy && onClose()}>
      <DialogContent data-testid="clone-dialog">
        <form onSubmit={(e) => void submit(e)} className="grid gap-4">
          <DialogHeader>
            <DialogTitle>Clone a topic</DialogTitle>
            <DialogDescription>Copies a repository, with its history, from a remote to this computer.</DialogDescription>
          </DialogHeader>
          <div className="flex items-center gap-2">
            <Button type="button" variant="outline" size="sm" onClick={() => void pickFolder("Choose where the topic's folder goes").then((p) => p && setParent(p))} data-testid="clone-location">
              Choose a location…
            </Button>
            <p className="min-w-0 flex-1 text-xs break-all text-muted-foreground">{parent ?? "Its folder is made there."}</p>
          </div>
          <RemoteFields form={form} folder={parent} />
          <Field label="Folder" value={name} onChange={(e) => setNamed(e.target.value)} data-testid="clone-name" />
          {error && (
            <Notice tone="error" data-testid="clone-error">
              <span className="break-words whitespace-pre-wrap">{error}</span>
            </Notice>
          )}
          <DialogFooter>
            <Button type="button" variant="outline" disabled={busy} onClick={onClose}>
              Cancel
            </Button>
            <Button type="submit" disabled={busy || parent === null || !form.url || !usable} data-testid="clone-ok">
              {busy ? "Cloning…" : "Clone"}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
