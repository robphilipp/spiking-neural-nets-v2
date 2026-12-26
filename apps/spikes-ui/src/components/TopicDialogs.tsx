import { type FormEvent, useEffect, useId, useState } from "react";
import { Field, Notice } from "@/components/kit";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import { inFolderPath, pathExists, pickFolder } from "../files";
import { baseName, folderNameFor } from "../topic";
import { usesGit, useVersionControl } from "../gitStore";
import { useVersionControlForm, VersionControlFields } from "./VersionControl";
import { createTopic, isTopic } from "../topicFiles";

/** Runs a dialog's action: busy while it does, closed after, or open with what went wrong. */
function useSubmit(action: () => Promise<void>, onClose: () => void) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      await action();
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
      setBusy(false);
    }
  };
  return { busy, error, submit };
}

/**
 * A new topic (its name, description, and where its folder goes), a topic made of a folder that has none (`folder`), or
 * a topic's name and description to change (`editing`).
 */
export function TopicDialog({
  folder,
  editing,
  onCreated,
  onSave,
  onClose,
}: {
  folder: string | null;
  editing?: { name: string; doc: string };
  onCreated?: (folder: string) => void;
  onSave?: (name: string, doc: string) => Promise<void>;
  onClose: () => void;
}) {
  const [name, setName] = useState(editing?.name ?? (folder ? baseName(folder) : ""));
  const [doc, setDoc] = useState(editing?.doc ?? "");
  const [parent, setParent] = useState<string | null>(null);
  const [target, setTarget] = useState<{ path: string; there: boolean; topic: boolean } | null>(null);
  const docId = useId();
  const folderName = folderNameFor(name);
  // Where a new topic would go, and what's there now.
  useEffect(() => {
    let live = true;
    void (async () => {
      if (parent === null || !folderName) return live && setTarget(null);
      const path = await inFolderPath(parent, folderName);
      const there = await pathExists(path);
      const topic = there && (await isTopic(path));
      if (live) setTarget({ path, there, topic });
    })();
    return () => {
      live = false;
    };
  }, [parent, folderName]);
  // (A cloned folder has its choice already.)
  const chosen = useVersionControl((s) => (folder === null ? undefined : s.choices[folder]));
  const versions = useVersionControlForm(editing ? null : (folder ?? target?.path ?? null), usesGit(chosen) ? chosen : "local");
  const { busy, error, submit } = useSubmit(async () => {
    if (editing) return onSave?.(name.trim(), doc);
    const at = folder ?? target!.path;
    if (!(await isTopic(at))) await createTopic(at, name.trim(), doc); // (there already if only git failed before)
    await versions.apply(at);
    onCreated?.(at);
  }, onClose);
  const ready = name.trim() !== "" && (editing !== undefined || versions.ready) && (folder !== null || (target !== null && !target.topic));
  return (
    <Dialog open onOpenChange={(o) => !o && !busy && onClose()}>
      <DialogContent data-testid="topic-dialog">
        <form onSubmit={(e) => void submit(e)} className="grid gap-4">
          <DialogHeader>
            <DialogTitle>{editing ? "Edit topic" : folder ? "Make this folder a topic?" : "New topic"}</DialogTitle>
            <DialogDescription>
              {editing
                ? "Its name and description, kept in topic.toml."
                : folder
                  ? `${folder} has no topic.toml. Making it a topic adds one, and a notes page; the projects in it become the topic's, and their files stay as they are.`
                  : "A folder for related projects, with notes of its own."}
            </DialogDescription>
          </DialogHeader>
          <Field label="Name" value={name} autoFocus onChange={(e) => setName(e.target.value)} data-testid="topic-dialog-name" />
          <div className="grid gap-1">
            <Label htmlFor={docId} className="text-xs font-normal text-muted-foreground">
              Description (Markdown, optional)
            </Label>
            <Textarea id={docId} rows={4} value={doc} onChange={(e) => setDoc(e.target.value)} placeholder="What question do its projects ask?" data-testid="topic-dialog-doc" />
          </div>
          {!folder && (
            <div className="flex items-center gap-2">
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() => void pickFolder("Choose where the topic's folder goes").then((p) => p && setParent(p))}
                data-testid="topic-dialog-location"
              >
                Choose a location…
              </Button>
              <p className="min-w-0 flex-1 text-xs break-all text-muted-foreground" data-testid="topic-dialog-target">
                {target ? target.path : parent !== null ? "Give the topic a name with letters or digits." : "Its folder is made there."}
                {target?.topic && <span className="text-destructive"> is a topic already: open it instead.</span>}
                {target?.there && !target.topic && " is there already: it becomes the topic, and its files stay as they are."}
              </p>
            </div>
          )}
          {!editing && <VersionControlFields form={versions} />}
          {error && <Notice tone="error">{error}</Notice>}
          <DialogFooter>
            <Button type="button" variant="outline" disabled={busy} onClick={onClose}>
              Cancel
            </Button>
            <Button type="submit" disabled={!ready || busy} data-testid="topic-dialog-ok">
              {editing ? "Save" : folder ? "Make it a topic" : "Create topic"}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}

/** A new project of a topic: its name (which names its folder too). */
export function NewProjectDialog({ topic, onCreate, onClose }: { topic: string; onCreate: (name: string, folderName: string) => Promise<void>; onClose: () => void }) {
  const [name, setName] = useState("");
  const folderName = folderNameFor(name);
  const { busy, error, submit } = useSubmit(() => onCreate(name.trim(), folderName), onClose);
  return (
    <Dialog open onOpenChange={(o) => !o && !busy && onClose()}>
      <DialogContent data-testid="topic-project-dialog">
        <form onSubmit={(e) => void submit(e)} className="grid gap-4">
          <DialogHeader>
            <DialogTitle>New project in {topic}</DialogTitle>
            <DialogDescription>It starts with an empty network, opened in the editor.</DialogDescription>
          </DialogHeader>
          <Field label="Name" value={name} autoFocus onChange={(e) => setName(e.target.value)} help={folderName ? `Folder: ${folderName}` : undefined} data-testid="topic-project-name" />
          {error && <Notice tone="error">{error}</Notice>}
          <DialogFooter>
            <Button type="button" variant="outline" disabled={busy} onClick={onClose}>
              Cancel
            </Button>
            <Button type="submit" disabled={!folderName || busy} data-testid="topic-project-ok">
              Create project
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
