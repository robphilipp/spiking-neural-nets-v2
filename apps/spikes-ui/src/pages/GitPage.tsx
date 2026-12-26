import { History, RefreshCw, Undo2 } from "lucide-react";
import { type FormEvent, useEffect, useId, useState } from "react";
import { toast } from "sonner";
import { cn } from "@/lib/utils";
import { Field, Heading, Notice, Panel } from "@/components/kit";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { FileDiff } from "../components/FileDiff";
import type { GitAction } from "../components/GitAction";
import { GitBranches } from "../components/GitBranches";
import { GitConflict } from "../components/GitConflict";
import { GitHistory } from "../components/GitHistory";
import { KindMark } from "../components/KindMark";
import { ListButton, listKeys } from "../components/ListButton";
import { RepositoryPlace } from "../components/RepositoryPlace";
import { SyncButtons } from "../components/SyncButtons";
import { TopicsHelp } from "../components/TopicsHelp";
import { VersionControlDialog } from "../components/VersionControl";
import { type Change, committable, errorText, git, type GitStatus, groupChanges } from "../git";
import { gitViewChanged, refreshGit, useGit, useGitView, usesGit, useVersionControl } from "../gitStore";
import { saveProject, useUnsaved } from "../saveProject";
import { useProject } from "../store";
import { baseName, topicOf } from "../topic";
import { type ReadTopic, readTopic, useTopics } from "../topicFiles";

/** The chosen topic's version control: its changes since the last commit, its history, and its branches. */
export function GitPage() {
  const selected = useTopics((s) => s.selected);
  const choice = useVersionControl((s) => (selected === null ? undefined : s.choices[selected]));
  const { topic, status, error } = useGit();
  const [read, setRead] = useState<{ folder: string; topic: ReadTopic } | null>(null);
  const [settingUp, setSettingUp] = useState(false);
  const { tab, path } = useGitView();
  const setAction = (action: GitAction) => gitViewChanged({ action });
  useEffect(() => void refreshGit(), []);
  useEffect(() => {
    if (selected === null) return;
    let live = true;
    readTopic(selected).then(
      (t) => live && setRead({ folder: selected, topic: t }),
      () => live && setRead(null),
    );
    return () => {
      live = false;
    };
  }, [selected, status]);
  const help = <TopicsHelp page="git.md" label="Help" title="Commits, history, branches and sharing: how they work here" />;
  if (selected === null) return <Notice action={help}>Open a topic first (on the Topics page): each has its own version control.</Notice>;
  const about = read?.folder === selected ? read.topic : null;
  const name = about?.topic.name ?? baseName(selected);
  const projects = about?.projects.map((p) => p.name) ?? [];
  return (
    <div className="flex flex-col gap-4">
      {!usesGit(choice) ? (
        <Panel className="max-w-2xl" data-testid="git-off">
          <Heading>{name}</Heading>
          <p className="text-sm text-muted-foreground">
            {choice === "none" ? "This topic has no version control." : "Version control isn't set up for this topic."} With it, you can commit versions of its files, and see what changed since.
          </p>
          <div className="flex flex-wrap gap-2">
            <Button onClick={() => setSettingUp(true)} data-testid="git-set-up">
              Set up version control…
            </Button>
            {help}
          </div>
        </Panel>
      ) : (
        <>
          {error && (
            <Notice
              tone="error"
              data-testid="git-error"
              action={
                <Button size="sm" variant="outline" onClick={() => setSettingUp(true)}>
                  Set up…
                </Button>
              }
            >
              {error}
            </Notice>
          )}
          {topic === selected && status && (
            <>
              <div className="flex flex-wrap items-center justify-between gap-2">
                <ToggleGroup type="single" variant="outline" value={tab} onValueChange={(v) => v && gitViewChanged({ tab: v as typeof tab })} aria-label="What to show">
                  <ToggleGroupItem value="changes" data-testid="git-tab-changes">
                    Changes{status.changes.length > 0 && ` (${status.changes.length})`}
                  </ToggleGroupItem>
                  <ToggleGroupItem value="history" data-testid="git-tab-history">
                    History
                  </ToggleGroupItem>
                  <ToggleGroupItem value="branches" data-testid="git-tab-branches">
                    Branches
                  </ToggleGroupItem>
                </ToggleGroup>
                <div className="flex flex-wrap items-center gap-2">
                  {choice === "remote" && <SyncButtons topic={topic} status={status} onSettings={() => setSettingUp(true)} />}
                  {help}
                </div>
              </div>
              {/* (Hidden rather than gone, to keep the message being written.) */}
              <div hidden={tab !== "changes"}>
                <Changes
                  key={topic}
                  topic={topic}
                  name={name}
                  projects={projects}
                  status={status}
                  onHistory={(p) => gitViewChanged({ path: p, tab: "history" })}
                  onAction={setAction}
                />
              </div>
              {tab === "history" && <GitHistory key={topic} topic={topic} projects={projects} status={status} path={path} onPath={(p) => gitViewChanged({ path: p })} onAction={setAction} />}
              {tab === "branches" && <GitBranches key={topic} topic={topic} status={status} onAction={setAction} />}
            </>
          )}
        </>
      )}
      {settingUp && <VersionControlDialog topic={selected} name={name} current={choice === "none" ? undefined : choice} onClose={() => setSettingUp(false)} />}
    </div>
  );
}

/** The files that changed since the last commit, each old against new, and committing (or discarding) them. */
function Changes({
  topic,
  name,
  projects,
  status,
  onHistory,
  onAction,
}: {
  topic: string;
  name: string;
  projects: string[];
  status: GitStatus;
  onHistory: (path: string) => void;
  onAction: (action: GitAction) => void;
}) {
  /** The files left out of the next commit (every other one is in it, also one that changes later). */
  const [left, setLeft] = useState<Set<string>>(new Set());
  const [chosen, setChosen] = useState<string | null>(null);
  const groups = groupChanges(status.changes, projects);
  const ordered = groups.flatMap((g) => g.changes);
  const shown = ordered.find((c) => c.path === chosen) ?? ordered.find((c) => c.kind === "conflicted") ?? ordered.find((c) => c.kind !== "repository") ?? null;
  const taken = status.changes.filter((c) => committable(c) && !left.has(c.path)).map((c) => c.path);
  const take = (changes: Change[], on: boolean) =>
    setLeft((before) => {
      const next = new Set(before);
      for (const c of changes) if (on) next.delete(c.path);
      else next.add(c.path);
      return next;
    });
  const discard = (paths: string[]) => {
    const added = status.changes.filter((c) => c.kind === "added" && paths.includes(c.path)).length;
    onAction({
      title: paths.length === 1 ? `Discard the changes to ${paths[0]}?` : `Discard the changes to ${paths.length} files?`,
      about: added === paths.length ? "New files are deleted." : `They go back to the last commit.${added ? ` New ones (${added}) are deleted.` : ""}`,
      loses: "Changes that were never committed can't be brought back.",
      button: "Discard",
      paths,
      run: async () => {
        await git.discard(topic, paths);
        return paths.length === 1 ? `Discarded the changes to ${paths[0]}` : `Discarded the changes to ${paths.length} files`;
      },
    });
  };
  return (
    <div className="grid items-start gap-4 lg:grid-cols-[22rem_minmax(0,1fr)]">
      <Panel>
        <div className="flex items-center gap-2">
          <div className="min-w-0 flex-1">
            <Heading>Changes in {name}</Heading>
            <RepositoryPlace status={status} />
          </div>
          <Button variant="ghost" size="icon-sm" title="Look again" aria-label="Refresh" onClick={() => void refreshGit()}>
            <RefreshCw />
          </Button>
        </div>
        <UnsavedNotice topic={topic} />
        {status.busy === "merge" && <MergeNotice topic={topic} status={status} onAction={onAction} />}
        {status.busy && status.busy !== "merge" && (
          <Notice tone="warning" data-testid="git-busy">
            A {status.busy} is under way in the repository. Finish or cancel it before committing.
          </Notice>
        )}
        {groups.length === 0 ? (
          <p className="text-sm text-muted-foreground" data-testid="git-clean">
            Nothing has changed since the last commit.
          </p>
        ) : (
          <div className="flex max-h-[45vh] flex-col gap-2 overflow-y-auto" onKeyDown={listKeys} data-testid="git-changes">
            {groups.map((g) => {
              const can = g.changes.filter(committable);
              const on = can.filter((c) => !left.has(c.path)).length;
              const title = g.project ?? "The topic itself";
              return (
                <section key={g.project ?? ""} data-testid="git-group">
                  <label className="flex items-center gap-2 py-1 text-sm font-medium">
                    {status.busy !== "merge" && <Checkbox checked={on === 0 ? false : on === can.length ? true : "indeterminate"} disabled={can.length === 0} onCheckedChange={(v) => take(can, v === true)} aria-label={`Every file of ${title}`} />}
                    {title}
                  </label>
                  <ul>
                    {g.changes.map((c) => {
                      const file = g.project === null || c.path === g.project ? c.path : c.path.slice(g.project.length + 1);
                      return (
                        <li key={c.path} className={cn("flex items-center gap-2 rounded-md pl-4 hover:bg-muted", c === shown && "bg-muted")}>
                          {status.busy !== "merge" && <Checkbox checked={committable(c) && !left.has(c.path)} disabled={!committable(c)} onCheckedChange={(v) => take([c], v === true)} aria-label={`Commit ${c.path}`} />}
                          <ListButton chosen={c === shown} className="flex min-w-0 flex-1 items-center gap-2 px-1 py-1 text-sm" title={c.path} disabled={c.kind === "repository"} onClick={() => setChosen(c.path)} data-testid="git-file">
                            <span className="min-w-0 flex-1 truncate">{file}</span>
                            <KindMark kind={c.kind} />
                          </ListButton>
                        </li>
                      );
                    })}
                  </ul>
                </section>
              );
            })}
          </div>
        )}
        {status.busy === "merge" ? null : status.identity === null ? <WhoForm topic={topic} /> : <CommitForm topic={topic} paths={taken} status={status} />}
        {status.changes.length > 0 && status.busy === null && (
          <Button variant="ghost" size="sm" className="justify-self-start text-destructive" disabled={taken.length === 0} onClick={() => discard(taken)} data-testid="git-discard-ticked">
            <Undo2 data-icon="inline-start" />
            Discard the ticked changes…
          </Button>
        )}
      </Panel>
      {shown && (
        <Panel className="min-w-0">
          <div className="flex flex-wrap items-center gap-2">
            <div className="min-w-0 flex-1">
              <Heading className="break-all">{shown.path}</Heading>
              <p className="text-xs text-muted-foreground">{shown.kind === "conflicted" ? "Both branches changed the same places in this file." : "Last commit on the left, the file as it is now on the right."}</p>
            </div>
            <Button variant="outline" size="sm" disabled={shown.kind === "added"} onClick={() => onHistory(shown.path)} data-testid="git-file-history">
              <History data-icon="inline-start" />
              History
            </Button>
            <Button variant="outline" size="sm" disabled={!committable(shown) || status.busy !== null} onClick={() => discard([shown.path])} data-testid="git-discard">
              <Undo2 data-icon="inline-start" />
              Discard…
            </Button>
          </div>
          {shown.kind === "conflicted" ? <GitConflict key={shown.path} topic={topic} path={shown.path} branch={status.branch} /> : <FileDiff topic={topic} path={shown.path} version={status} />}
        </Panel>
      )}
    </div>
  );
}

/** A merge that waits for its conflicts to be settled. */
function MergeNotice({ topic, status, onAction }: { topic: string; status: GitStatus; onAction: (action: GitAction) => void }) {
  const left = status.changes.filter((c) => c.kind === "conflicted").length;
  const [error, setError] = useState<string | null>(null);
  const finish = async () => {
    try {
      toast.success(`Merged, in commit ${await git.finishMerge(topic)}`);
      setError(null);
    } catch (e) {
      setError(errorText(e));
    }
    await refreshGit();
  };
  const cancel = () =>
    onAction({
      title: "Cancel the merge?",
      about: `${status.branch ?? "Everything"} goes back to how it was before it. The other branch stays as it is.`,
      loses: "What you chose for the files in conflict is lost.",
      button: "Cancel the merge",
      paths: null,
      run: async () => {
        await git.cancelMerge(topic);
        return "Canceled the merge";
      },
    });
  return (
    <div className="grid gap-2" data-testid="git-merge">
      <Notice tone={left > 0 ? "warning" : "success"}>
        {left > 0 ? `A merge is under way: ${left} ${left === 1 ? "file is" : "files are"} in conflict (marked !). Choose what to keep in each.` : "Every conflict is settled: finish the merge to commit it."}
      </Notice>
      {error && <Notice tone="error">{error}</Notice>}
      <div className="flex gap-2">
        <Button size="sm" disabled={left > 0} onClick={() => void finish()} data-testid="merge-finish">
          Finish the merge
        </Button>
        <Button size="sm" variant="outline" onClick={cancel} data-testid="merge-cancel">
          Cancel the merge…
        </Button>
      </div>
    </div>
  );
}

/** A commit takes the files on disk, so the open project's unsaved edits wouldn't be in it. */
function UnsavedNotice({ topic }: { topic: string }) {
  const folder = useProject((s) => s.folder);
  const unsaved = useUnsaved();
  const [error, setError] = useState<string | null>(null);
  if (!unsaved || topicOf(folder, [topic]) === null) return null;
  return (
    <Notice
      tone={error ? "error" : "warning"}
      data-testid="git-unsaved"
      action={
        <Button size="sm" variant="outline" onClick={() => void saveProject().then(() => setError(null), (e: unknown) => setError(errorText(e)))}>
          Save
        </Button>
      }
    >
      {error ?? `${baseName(folder!)} has unsaved edits, which a commit leaves out.`}
    </Notice>
  );
}

function CommitForm({ topic, paths, status }: { topic: string; paths: string[]; status: GitStatus }) {
  const [message, setMessage] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const id = useId();
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      const commit = await git.commit(topic, paths, message);
      setMessage("");
      toast.success(`Committed ${paths.length} ${paths.length === 1 ? "file" : "files"} (${commit})`);
    } catch (err) {
      setError(errorText(err));
    }
    await refreshGit();
    setBusy(false);
  };
  if (status.changes.length === 0) return null;
  return (
    <form onSubmit={(e) => void submit(e)} className="grid gap-2">
      <Label htmlFor={id} className="text-xs font-normal text-muted-foreground">
        What changed, and why
      </Label>
      <Textarea id={id} rows={3} value={message} onChange={(e) => setMessage(e.target.value)} data-testid="git-message" />
      {error && (
        <Notice tone="error" onClose={() => setError(null)} data-testid="git-commit-error">
          <span className="whitespace-pre-wrap">{error}</span>
        </Notice>
      )}
      <Button type="submit" disabled={busy || status.busy !== null || paths.length === 0 || !message.trim()} data-testid="git-commit">
        Commit {paths.length} {paths.length === 1 ? "file" : "files"}
      </Button>
      <p className="text-xs text-muted-foreground">
        By {status.identity?.name} ({status.identity?.email})
      </p>
    </form>
  );
}

/** Git needs a name for its commits before the first one. */
function WhoForm({ topic }: { topic: string }) {
  const [name, setName] = useState("");
  const [email, setEmail] = useState("");
  const [error, setError] = useState<string | null>(null);
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    try {
      await git.setIdentity(topic, name, email);
      await refreshGit();
    } catch (err) {
      setError(errorText(err));
    }
  };
  return (
    <form onSubmit={(e) => void submit(e)} className="grid gap-2" data-testid="git-who">
      <p className="text-sm">Git puts a name and an email address on each commit. They&apos;re kept in this repository&apos;s settings.</p>
      <Field label="Name" value={name} onChange={(e) => setName(e.target.value)} />
      <Field label="Email" type="email" value={email} onChange={(e) => setEmail(e.target.value)} />
      {error && <Notice tone="error">{error}</Notice>}
      <Button type="submit" disabled={!name.trim() || !email.trim()}>
        Use these
      </Button>
    </form>
  );
}
