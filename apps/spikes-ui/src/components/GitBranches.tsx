import { GitBranch as BranchIcon, GitMerge, Plus, Trash2 } from "lucide-react";
import { type FormEvent, useEffect, useState } from "react";
import { cn } from "@/lib/utils";
import { Field, Heading, Notice, Panel } from "@/components/kit";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { type Branch, errorText, git, type GitStatus } from "../git";
import { gitViewChanged, refreshGit } from "../gitStore";
import type { GitAction } from "./GitAction";
import { RepositoryPlace } from "./RepositoryPlace";

const files = (n: number) => `${n} ${n === 1 ? "file" : "files"}`;
const commits = (n: number) => `${n} ${n === 1 ? "commit" : "commits"}`;

/** Switching to a branch, to confirm: the files on disk become that branch's. */
export function switchTo(topic: string, status: GitStatus, branch: string): GitAction {
  return {
    title: `Switch to ${branch}?`,
    about: `The files become as they are in ${branch}.${status.changes.length ? ` Uncommitted changes (${files(status.changes.length)}) come along; if the branches differ in those files, nothing happens, and you're told which.` : ""}`,
    ...wholeRepository(topic, status),
    button: "Switch",
    paths: null,
    run: async () => {
      await git.switch(topic, branch);
      return `Switched to ${branch}`;
    },
  };
}

/** A repository that holds more than the topic: a branch is all of it. */
const wholeRepository = (topic: string, status: GitStatus): { note?: string } =>
  topic.replace(/[\\/]+$/, "") === status.root ? {} : { note: `The repository holds more than this topic, and all of it changes: ${status.root}` };

/** The repository's branches: making, switching, merging and deleting them. */
export function GitBranches({ topic, status, onAction }: { topic: string; status: GitStatus; onAction: (action: GitAction) => void }) {
  const [read, setRead] = useState<{ branches: Branch[]; error: string | null }>({ branches: [], error: null });
  useEffect(() => {
    let live = true;
    git.branches(topic).then(
      (branches) => live && setRead({ branches, error: null }),
      (e: unknown) => live && setRead({ branches: [], error: errorText(e) }),
    );
    return () => {
      live = false;
    };
  }, [topic, status]);
  const blocked = status.busy !== null;

  const merge = (b: Branch) =>
    onAction({
      title: `Merge ${b.name} into ${status.branch}?`,
      about: `Brings its ${commits(b.ahead)} into ${status.branch}. If both changed the same places, you choose what to keep, or cancel the merge.`,
      ...wholeRepository(topic, status),
      button: "Merge",
      paths: null,
      run: async () => {
        const merged = await git.merge(topic, b.name);
        if (merged.kind === "conflicts") {
          gitViewChanged({ tab: "changes" });
          return { warning: `Both branches changed the same places in ${files(merged.paths.length)}: settle them to finish the merge` };
        }
        return merged.kind === "done" ? `Merged ${b.name}, in commit ${merged.id}` : `${status.branch} has everything in ${b.name} already`;
      },
    });
  const remove = (b: Branch) =>
    onAction({
      title: `Delete the branch ${b.name}?`,
      about: b.ahead > 0 ? "Its files on disk aren't affected." : `Everything in it is in ${status.branch ?? "what's checked out"} too.`,
      ...(b.ahead > 0 ? { loses: `Its ${commits(b.ahead)} that ${status.branch ?? "what's checked out"} doesn't have can't be reached from the app any more.` } : {}),
      button: "Delete",
      paths: [],
      run: async () => {
        await git.deleteBranch(topic, b.name, b.ahead > 0);
        return `Deleted ${b.name}`;
      },
    });
  return (
    <Panel className="max-w-3xl" data-testid="branches">
      <div>
        <Heading>Branches</Heading>
        <RepositoryPlace status={status} />
      </div>
      <p className="text-xs text-muted-foreground">A branch is a line of commits of its own: try something there, and merge it when it works.</p>
      <NewBranch topic={topic} blocked={blocked} from={status.branch} />
      {read.error && <Notice tone="error">{read.error}</Notice>}
      {!status.hasCommits && <p className="text-sm text-muted-foreground">Branches show here after the first commit.</p>}
      <ul className="flex flex-col">
        {read.branches.map((b) => (
          <li key={b.name} className={cn("flex items-center gap-2 rounded-md px-2 py-1.5 hover:bg-muted", b.current && "bg-muted")} data-testid="branch">
            <BranchIcon className="size-4 shrink-0 text-muted-foreground" />
            <div className="min-w-0 flex-1">
              <div className="flex items-center gap-2 text-sm">
                <span className="truncate">{b.name}</span>
                {b.current && <Badge variant="secondary">current</Badge>}
                {b.remote && <Badge variant="outline">on the remote</Badge>}
                {b.ahead > 0 && (
                  <span className="shrink-0 text-xs text-muted-foreground" title={`Commits that ${status.branch ?? "what's checked out"} doesn't have`}>
                    {commits(b.ahead)} ahead
                  </span>
                )}
              </div>
              <div className="truncate text-xs text-muted-foreground">
                {b.subject} · {new Date(b.time * 1000).toLocaleDateString(undefined, { dateStyle: "medium" })}
              </div>
            </div>
            {!b.current && (
              <>
                <Button variant="outline" size="sm" disabled={blocked} onClick={() => onAction(switchTo(topic, status, b.name))} data-testid="branch-switch">
                  Switch…
                </Button>
                <Button variant="outline" size="sm" disabled={blocked || b.remote || b.ahead === 0 || status.branch === null} title={b.remote ? "Switch to it first, to have it here" : b.ahead === 0 ? "It has nothing that isn't here already" : undefined} onClick={() => merge(b)} data-testid="branch-merge">
                  <GitMerge data-icon="inline-start" />
                  Merge…
                </Button>
                <Button variant="ghost" size="icon-sm" className={b.remote ? "invisible" : undefined} title={`Delete ${b.name}`} aria-label={`Delete ${b.name}`} onClick={() => remove(b)} data-testid="branch-delete">
                  <Trash2 />
                </Button>
              </>
            )}
          </li>
        ))}
      </ul>
    </Panel>
  );
}

/** Making a branch switches to it; no file changes, so there's nothing to confirm. */
function NewBranch({ topic, blocked, from }: { topic: string; blocked: boolean; from: string | null }) {
  const [name, setName] = useState("");
  const [error, setError] = useState<string | null>(null);
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    try {
      await git.createBranch(topic, name.trim());
      setName("");
      setError(null);
    } catch (err) {
      setError(errorText(err));
    }
    await refreshGit();
  };
  return (
    <form onSubmit={(e) => void submit(e)} className="flex items-start gap-2">
      <Field
        className="flex-1"
        label={`New branch, from ${from ?? "what's checked out"}`}
        value={name}
        onChange={(e) => {
          setName(e.target.value);
          setError(null);
        }}
        error={error !== null}
        help={error ?? undefined}
        data-testid="branch-name"
      />
      <Button type="submit" className="mt-5" disabled={blocked || !name.trim()} data-testid="branch-create">
        <Plus data-icon="inline-start" />
        Create and switch
      </Button>
    </form>
  );
}
