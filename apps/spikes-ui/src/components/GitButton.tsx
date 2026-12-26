import { ChevronDown, GitBranch, Plus } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuLabel, DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuSeparator, DropdownMenuTrigger } from "@/components/ui/dropdown-menu";
import { type Branch, git, statusLabel } from "../git";
import { type GitView, gitViewChanged, useGit } from "../gitStore";
import { switchTo } from "./GitBranches";

/** The top bar's git button: the branch and how much changed, and a menu to switch branches or go to the Git page. */
export function GitButton({ onOpen }: { onOpen: () => void }) {
  const { topic, status } = useGit();
  const [branches, setBranches] = useState<Branch[]>([]);
  if (topic === null || status === null) return null;
  const go = (tab: GitView["tab"]) => {
    gitViewChanged({ tab });
    onOpen();
  };
  return (
    <DropdownMenu onOpenChange={(open) => open && void git.branches(topic).then(setBranches, () => setBranches([]))}>
      <DropdownMenuTrigger asChild>
        <Button variant="ghost" size="sm" title="The topic's version control" data-testid="git-button">
          <GitBranch data-icon="inline-start" />
          {statusLabel(status)}
          <ChevronDown data-icon="inline-end" />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="w-60" data-testid="git-menu">
        <DropdownMenuItem onSelect={() => go("changes")} data-testid="git-menu-changes">
          Changes
        </DropdownMenuItem>
        <DropdownMenuItem onSelect={() => go("history")}>History</DropdownMenuItem>
        {branches.length > 0 && (
          <>
            <DropdownMenuSeparator />
            <DropdownMenuLabel>Switch to</DropdownMenuLabel>
            <DropdownMenuRadioGroup value={status.branch ?? ""} onValueChange={(b) => gitViewChanged({ action: switchTo(topic, status, b) })}>
              {branches.map((b) => (
                <DropdownMenuRadioItem key={b.name} value={b.name} disabled={status.busy !== null}>
                  <span className="truncate">{b.name}</span>
                </DropdownMenuRadioItem>
              ))}
            </DropdownMenuRadioGroup>
          </>
        )}
        <DropdownMenuSeparator />
        <DropdownMenuItem onSelect={() => go("branches")}>
          <Plus />
          New branch…
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
