import { BookOpen, FileText } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { readProjectInfo } from "../files";
import { baseName } from "../topic";

export interface ProjectDocs {
  doc: string | null;
  docs: string | null;
}

interface RowProps {
  dir: string;
  onOpen: () => void;
  onNotes: (entry: string) => void;
  onDescription: (doc: string) => void;
}

/** A project in a list: a Notes button (enabled when its project.toml names a notes page, `docs`), a Description button
 *  (enabled when its project.toml has `@doc` comments, which it opens in a drawer), and the project, which opens it.
 *  `below`: what's under its name. `testId`: "recent" or "topic" (…-project, …-notes, …-description). */
export function ProjectRow({ dir, info, below, testId, disabled, onOpen, onNotes, onDescription }: RowProps & { info: ProjectDocs; below: ReactNode; testId: string; disabled?: boolean }) {
  return (
    <>
      <Button
        variant="outline"
        size="sm"
        className="ml-1 shrink-0"
        disabled={info.docs === null}
        title={info.docs === null ? "This project has no notes (no docs entry in its project.toml)" : `Read ${info.docs}`}
        onClick={() => info.docs !== null && onNotes(info.docs)}
        data-testid={`${testId}-notes`}
      >
        <BookOpen data-icon="inline-start" />
        Notes
      </Button>
      <Button
        variant="outline"
        size="sm"
        className="shrink-0"
        disabled={info.doc === null}
        title={info.doc === null ? "This project has no description (no @doc comments in its project.toml)" : "Read the project's description"}
        onClick={() => info.doc !== null && onDescription(info.doc)}
        data-testid={`${testId}-description`}
      >
        <FileText data-icon="inline-start" />
        Description
      </Button>
      <button type="button" className="min-w-0 flex-1 px-2 py-1.5 text-left disabled:opacity-60" disabled={disabled} title={disabled ? undefined : "Open the project"} onClick={onOpen} data-testid={`${testId}-project`}>
        <div className="text-sm">{baseName(dir)}</div>
        <div className="truncate text-xs text-muted-foreground">{below}</div>
      </button>
    </>
  );
}

/** A recent project's entry: its row, with the documentation read from its folder. */
export function RecentProject(props: RowProps) {
  const { dir } = props;
  const [info, setInfo] = useState<ProjectDocs>({ doc: null, docs: null });
  useEffect(() => {
    let live = true;
    void readProjectInfo(dir).then((i) => live && setInfo(i));
    return () => {
      live = false;
    };
  }, [dir]);
  return <ProjectRow {...props} info={info} below={dir} testId="recent" />;
}
