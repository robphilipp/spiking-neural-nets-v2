import { GitMerge, History, RotateCcw, X } from "lucide-react";
import { useEffect, useState } from "react";
import { cn } from "@/lib/utils";
import { Choice, Heading, Notice, Panel } from "@/components/kit";
import { Button } from "@/components/ui/button";
import { type Change, type Commit, errorText, git, type GitStatus, groupChanges, type Log, touches } from "../git";
import { FileDiff } from "./FileDiff";
import type { GitAction } from "./GitAction";
import { KindMark } from "./KindMark";
import { ListButton, listKeys } from "./ListButton";
import { RepositoryPlace } from "./RepositoryPlace";

const PAGE = 50;
/** The menus' "no filter": not a path or a branch name (they have no spaces at the start), nor empty, which would show as unset. */
const ALL = " all";
const when = (time: number) => new Date(time * 1000).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
const subject = (c: Commit) => c.message.split("\n")[0] || "(no message)";

/** What the list is narrowed to: a project's folder or a file; null: the whole topic. */
export interface HistoryPath {
  path: string | null;
  onPath: (path: string | null) => void;
}

/** The commits that changed the topic, each with its files, and bringing old versions back. */
export function GitHistory({ topic, projects, status, path, onPath, onAction }: { topic: string; projects: string[]; status: GitStatus; onAction: (action: GitAction) => void } & HistoryPath) {
  const [branches, setBranches] = useState<string[]>([]);
  /** Null: what's checked out. */
  const [branch, setBranch] = useState<string | null>(null);
  const [count, setCount] = useState(PAGE);
  const [read, setRead] = useState<{ log: Log | null; error: string | null }>({ log: null, error: null });
  const [chosen, setChosen] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    git.branches(topic).then((b) => live && setBranches(b.filter((x) => !x.remote).map((x) => x.name)), () => live && setBranches([]));
    git.log(topic, { branch, path, skip: 0, limit: count }).then(
      (log) => live && setRead({ log, error: null }),
      (e: unknown) => live && setRead({ log: null, error: errorText(e) }),
    );
    return () => {
      live = false;
    };
  }, [topic, branch, path, count, status]);
  const commits = read.log?.commits ?? [];
  const commit = commits.find((c) => c.id === chosen) ?? commits[0] ?? null;
  const file = path !== null && !projects.includes(path) ? path : null;
  return (
    <div className="grid items-start gap-4 lg:grid-cols-[22rem_minmax(0,1fr)]">
      <Panel data-testid="history-panel">
        <div>
          <Heading>History</Heading>
          <RepositoryPlace status={status} />
        </div>
        <div className="grid grid-cols-[minmax(0,1fr)] gap-2">
          <Choice
            label="Commits that changed"
            value={path ?? ALL}
            options={[{ value: ALL, label: "Anything in the topic" }, ...projects.map((p) => ({ value: p, label: p })), ...(file ? [{ value: file, label: file }] : [])]}
            onChange={(p) => onPath(p === ALL ? null : p)}
            testId="history-path"
          />
          <Choice
            label="On branch"
            value={branch ?? ALL}
            options={[{ value: ALL, label: status.branch ? `${status.branch} (current)` : "What's checked out" }, ...branches.filter((b) => b !== status.branch).map((b) => ({ value: b, label: b }))]}
            onChange={(b) => setBranch(b === ALL ? null : b)}
            testId="history-branch"
          />
        </div>
        {file && (
          <p className="flex items-center gap-1 text-xs break-all text-muted-foreground">
            Only {file}
            <Button variant="ghost" size="icon-xs" aria-label="Show every file's commits" onClick={() => onPath(null)}>
              <X />
            </Button>
          </p>
        )}
        {read.error && <Notice tone="error">{read.error}</Notice>}
        {read.log && commits.length === 0 && (
          <p className="text-sm text-muted-foreground" data-testid="history-empty">
            No commits yet.
          </p>
        )}
        <ul className="flex max-h-[65vh] flex-col gap-0.5 overflow-y-auto" onKeyDown={listKeys} data-testid="history">
          {commits.map((c) => (
            <li key={c.id}>
              <ListButton chosen={c === commit} className={cn("grid w-full px-2 py-1.5 hover:bg-muted", c === commit && "bg-muted")} onClick={() => setChosen(c.id)} data-testid="history-commit">
                <span className="flex min-w-0 items-center gap-1 text-sm">
                  {c.merge && <GitMerge className="size-3.5 shrink-0" aria-label="Merge" />}
                  <span className="truncate">{subject(c)}</span>
                </span>
                <span className="truncate text-xs text-muted-foreground">
                  {when(c.time)} · {c.author}
                </span>
              </ListButton>
            </li>
          ))}
        </ul>
        {read.log?.more && (
          <Button variant="outline" size="sm" onClick={() => setCount(count + PAGE)} data-testid="history-more">
            Show older
          </Button>
        )}
      </Panel>
      {commit && <CommitDetail topic={topic} chosen={commit} projects={projects} status={status} first={file} onPath={onPath} onAction={onAction} />}
    </div>
  );
}

function CommitDetail({
  topic,
  chosen: wanted,
  projects,
  status,
  first,
  onPath,
  onAction,
}: {
  topic: string;
  /** The commit chosen in the list. */
  chosen: Commit;
  projects: string[];
  status: GitStatus;
  /** The file to show first, if the commit changed it. */
  first: string | null;
  onPath: (path: string) => void;
  onAction: (action: GitAction) => void;
}) {
  const [read, setRead] = useState<{ commit: Commit; changes: Change[]; error: string | null } | null>(null);
  const [chosen, setChosen] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    git.commitChanges(topic, wanted.id).then(
      (changes) => live && setRead({ commit: wanted, changes, error: null }),
      (e: unknown) => live && setRead({ commit: wanted, changes: [], error: errorText(e) }),
    );
    return () => {
      live = false;
    };
  }, [topic, wanted.id]); // eslint-disable-line react-hooks/exhaustive-deps -- a commit never changes
  if (read === null) return null;
  // The commit whose files are read: until the next one's are, the one before stays, rather than a blank.
  const { commit } = read;
  const groups = groupChanges(read.changes, projects);
  const ordered = groups.flatMap((g) => g.changes);
  const shown = ordered.find((c) => c.path === chosen) ?? ordered.find((c) => c.path === first) ?? ordered[0] ?? null;
  const body = commit.message.split("\n").slice(1).join("\n").trim();

  const restore = (path: string, before: boolean) => {
    const changed = status.changes.filter((c) => touches([c.path], path)).map((c) => c.path);
    onAction({
      title: `Restore ${path}?`,
      about: `It becomes as it was ${before ? "before" : "in"} "${subject(commit)}" (${when(commit.time)}). That's a change like any other: nothing is committed until you do.`,
      button: "Restore",
      ...(changed.length ? { loses: `Changes that aren't committed are overwritten: ${changed.join(", ")}` } : {}),
      paths: [path],
      run: async () => {
        await git.restore(topic, path, commit.id, before, changed.length > 0);
        return `Restored ${path}`;
      },
    });
  };
  const revert = () =>
    onAction({
      title: "Revert this commit?",
      about: `A new commit undoes what "${subject(commit)}" changed. The old one stays in the history.`,
      button: "Revert",
      paths: read.changes.map((c) => c.path),
      run: async () => `Reverted, in commit ${await git.revert(topic, commit.id)}`,
    });
  return (
    <Panel className="min-w-0" data-testid="commit">
      <div className="flex items-start gap-2">
        <div className="min-w-0 flex-1">
          <Heading className="break-words">{subject(commit)}</Heading>
          <p className="text-xs text-muted-foreground">
            {commit.short} · {when(commit.time)} · {commit.author}
          </p>
        </div>
        <Button variant="outline" size="sm" disabled={commit.merge || read.changes.length === 0 || status.busy !== null} title={commit.merge ? "A merge can't be reverted: revert the commits it brought in" : "Make a new commit that undoes this one"} onClick={revert} data-testid="commit-revert">
          <RotateCcw data-icon="inline-start" />
          Revert commit…
        </Button>
      </div>
      {body && <p className="text-sm whitespace-pre-wrap">{body}</p>}
      {read.error && <Notice tone="error">{read.error}</Notice>}
      <div className="flex max-h-48 flex-col gap-1 overflow-y-auto" onKeyDown={listKeys} data-testid="commit-files">
        {groups.map((g) => (
          <section key={g.project ?? ""}>
            <div className="flex items-center gap-2 text-sm font-medium">
              {g.project ?? "The topic itself"}
              {g.project !== null && (
                <Button variant="ghost" size="xs" title="Every file of the project as it was in this commit" onClick={() => restore(g.project!, false)} data-testid="restore-project">
                  Restore project…
                </Button>
              )}
            </div>
            <ul>
              {g.changes.map((c) => (
                <li key={c.path}>
                  <ListButton chosen={c === shown} className={cn("flex w-full items-center gap-2 px-3 py-0.5 text-sm hover:bg-muted", c === shown && "bg-muted")} onClick={() => setChosen(c.path)} data-testid="commit-file">
                    <span className="min-w-0 flex-1 truncate">{g.project === null ? c.path : c.path.slice(g.project.length + 1)}</span>
                    <KindMark kind={c.kind} />
                  </ListButton>
                </li>
              ))}
            </ul>
          </section>
        ))}
      </div>
      {shown && (
        <>
          <div className="flex flex-wrap items-center gap-2 border-t pt-3">
            <div className="min-w-0 flex-1">
              <Heading className="break-all">{shown.path}</Heading>
              <p className="text-xs text-muted-foreground">Before the commit on the left, after it on the right.</p>
            </div>
            <Button variant="outline" size="sm" onClick={() => onPath(shown.path)} data-testid="commit-file-history">
              <History data-icon="inline-start" />
              History
            </Button>
            <Button variant="outline" size="sm" onClick={() => restore(shown.path, shown.kind === "deleted")} data-testid="restore-file">
              {shown.kind === "deleted" ? "Restore the version before…" : "Restore this version…"}
            </Button>
          </div>
          <FileDiff topic={topic} path={shown.path} commit={commit.id} version={commit.id} />
        </>
      )}
    </Panel>
  );
}
