import { BookOpen } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { topicsHelpPages } from "../topicsHelp";
import { HelpDrawer } from "./HelpDrawer";

/** A button that opens the help about topics, projects and git, at one of its pages. */
export function TopicsHelp({ page, label, title }: { page: "README.md" | "git.md"; label: string; title: string }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <Button variant="ghost" size="sm" title={title} onClick={() => setOpen(true)} data-testid="topics-help">
        <BookOpen data-icon="inline-start" />
        {label}
      </Button>
      {open && <HelpDrawer title="Topics, projects and git" pages={topicsHelpPages} initialPath={page} onClose={() => setOpen(false)} />}
    </>
  );
}
