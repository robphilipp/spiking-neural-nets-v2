import { BookOpen, FileText } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { useProject } from "../store";
import { DescriptionDrawer } from "./DescriptionDrawer";
import { NotesDrawer } from "./NotesDrawer";

/**
 * The open project's Notes and Description buttons (for the Run page's header, beside the session picker). They open
 * the same drawers as a recent project's buttons on the Project page: the notes (`docs` in project.toml, read from the
 * project folder) and the description (its `@doc` comments). Each is disabled when the project has none; the notes
 * also need a project folder (the desktop app).
 */
export function ProjectDocButtons() {
  const { folder, project } = useProject();
  const [open, setOpen] = useState<"notes" | "description" | null>(null);
  const title = folder?.split(/[\\/]/).pop() || project.name;
  const notes = folder !== null && project.docs ? { folder, entry: project.docs } : null;
  const doc = project.doc?.trim() ? project.doc : null;
  return (
    <>
      <Button
        variant="outline"
        size="sm"
        className="shrink-0"
        disabled={notes === null}
        title={
          notes !== null
            ? `Read ${notes.entry}`
            : folder === null
              ? "The notes are read from the project folder: open the project from its folder"
              : "This project has no notes (no docs entry in its project.toml)"
        }
        onClick={() => notes !== null && setOpen("notes")}
        data-testid="run-notes"
      >
        <BookOpen data-icon="inline-start" />
        Notes
      </Button>
      <Button
        variant="outline"
        size="sm"
        className="shrink-0"
        disabled={doc === null}
        title={doc === null ? "This project has no description (no @doc comments in its project.toml)" : "Read the project's description"}
        onClick={() => doc !== null && setOpen("description")}
        data-testid="run-description"
      >
        <FileText data-icon="inline-start" />
        Description
      </Button>
      {open === "notes" && notes !== null && <NotesDrawer folder={notes.folder} entry={notes.entry} title={title} onClose={() => setOpen(null)} />}
      {open === "description" && doc !== null && <DescriptionDrawer title={title} doc={doc} onClose={() => setOpen(null)} />}
    </>
  );
}
