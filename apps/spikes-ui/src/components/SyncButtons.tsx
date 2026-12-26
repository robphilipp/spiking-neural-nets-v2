import { ArrowDown, ArrowUp, ExternalLink, RefreshCw, Settings2 } from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { allPushed, errorText, git, type GitStatus, hasWebPage } from "../git";
import { sync, useSync } from "../gitSync";

/** The Git page's buttons for the topic's remote. */
export function SyncButtons({ topic, status, onSettings }: { topic: string; status: GitStatus; onSettings: () => void }) {
  const busy = useSync((s) => s.busy);
  const { remote, upstream } = status;
  if (remote === null) {
    return (
      <Button variant="outline" size="sm" onClick={onSettings} data-testid="remote-settings">
        <Settings2 data-icon="inline-start" />
        Set the remote…
      </Button>
    );
  }
  const off = busy !== null || status.branch === null;
  return (
    <div className="flex flex-wrap items-center gap-2" data-testid="sync">
      <Button variant="outline" size="sm" disabled={busy !== null} title="See what's new on the remote, without changing any file" onClick={() => void sync(topic, "fetch", status)} data-testid="sync-fetch">
        <RefreshCw data-icon="inline-start" className={busy === "fetch" ? "animate-spin" : undefined} />
        Fetch
      </Button>
      <Button variant="outline" size="sm" disabled={off || status.busy !== null} title="Merge the remote's new commits into this branch" onClick={() => void sync(topic, "pull", status)} data-testid="sync-pull">
        <ArrowDown data-icon="inline-start" />
        {busy === "pull" ? "Pulling…" : "Pull"}
        {upstream && upstream.behind > 0 && ` ${upstream.behind}`}
      </Button>
      <Button variant="outline" size="sm" disabled={off || !status.hasCommits || allPushed(status)} title={allPushed(status) ? "The remote has every commit of this branch" : "Send this branch's commits to the remote"} onClick={() => void sync(topic, "push", status)} data-testid="sync-push">
        <ArrowUp data-icon="inline-start" />
        {busy === "push" ? "Pushing…" : "Push"}
        {upstream && upstream.ahead > 0 && ` ${upstream.ahead}`}
      </Button>
      {hasWebPage(remote.url) && (
        <Button variant="ghost" size="sm" title="Open the branch's page in the browser" onClick={() => void git.openRemote(topic).catch((e: unknown) => toast.error(errorText(e)))} data-testid="remote-open">
          <ExternalLink data-icon="inline-start" />
          Open in browser
        </Button>
      )}
      <Button variant="ghost" size="icon-sm" title={`The remote: ${remote.url}`} aria-label="Remote settings" onClick={onSettings} data-testid="remote-settings">
        <Settings2 />
      </Button>
    </div>
  );
}
