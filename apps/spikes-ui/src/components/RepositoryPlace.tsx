import type { GitStatus } from "../git";

/** The branch that's checked out, and where the repository is on this computer. */
export function RepositoryPlace({ status }: { status: GitStatus }) {
  return (
    <p className="text-xs break-all text-muted-foreground" data-testid="git-where">
      {status.branch ? `On ${status.branch}` : "Not on a branch"} · {status.root}
    </p>
  );
}
