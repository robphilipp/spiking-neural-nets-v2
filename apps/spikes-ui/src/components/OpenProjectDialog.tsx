import { BookOpen, Code2, PlayCircle } from "lucide-react";
import { useId, useMemo, useRef, useState } from "react";
import { cn } from "cn";
import { Notice } from "@/components/kit";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Label } from "@/components/ui/label";
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group";
import { docBrief, networkDoc } from "../docComment";
import { inputLabel } from "../inputEdit";
import { networkLabel } from "../project";
import { Markdown } from "./Markdown";

/**
 * What to do with a project just opened (with several networks, which of them: listed with their descriptions; read its notes first, if it has any): run it (applied, built with the chosen input file, ready on the Run page) or
 * edit its network. The input files are listed only when there's a choice; files found in the folder but not in the
 * project are marked so.
 */
export function OpenProjectDialog({
  open,
  project,
  names,
  loose,
  selected,
  networks,
  network,
  networkTexts,
  networkErrors,
  busy,
  error,
  docs,
  hidden = false,
  onRun,
  onEdit,
  onDocs,
  onClose,
}: {
  open: boolean;
  project: string;
  names: string[];
  loose: string[];
  selected: string | null;
  /** The project's networks, when it has several, and the one to start from. */
  networks?: string[];
  network: string;
  /** Their texts (for their descriptions), and why any couldn't be read, by file name. */
  networkTexts: Record<string, string>;
  networkErrors: Record<string, string>;
  busy: boolean;
  error: string | null;
  /** The project's notes page, if it has one: a Notes button opens them. */
  docs?: string | null;
  /** Out of sight (the notes are open over it) but not closed, so it comes back as it was. */
  hidden?: boolean;
  onRun: (inputs: string | null, network: string) => void;
  onEdit: (network: string) => void;
  onDocs?: () => void;
  onClose: () => void;
}) {
  const [choice, setChoice] = useState<string | null>(selected ?? names[0] ?? null);
  const [chosen, setChosen] = useState(network);
  const runButton = useRef<HTMLButtonElement>(null);
  const descriptions = useMemo(() => Object.fromEntries(Object.entries(networkTexts).map(([n, text]) => [n, networkDoc(text)])), [networkTexts]);
  const chosenDoc = descriptions[chosen] ?? null;
  const [shownFor, setShownFor] = useState<boolean>(false);
  // Each time the dialog opens, start from the project's selection.
  if (open !== shownFor) {
    setShownFor(open);
    if (open) {
      setChoice(selected ?? names[0] ?? null);
      setChosen(network);
    }
  }
  const groupId = useId();
  const networksId = useId();
  return (
    <Dialog open={open && !hidden} onOpenChange={(o) => !o && !busy && onClose()}>
      <DialogContent
        className={networks && "sm:max-w-3xl"}
        // With the last network used already chosen, Enter runs it.
        onOpenAutoFocus={(e) => {
          if (!networks) return;
          e.preventDefault();
          runButton.current?.focus();
        }}
        data-testid="open-project-dialog"
      >
        <DialogHeader>
          <DialogTitle>Opened {project}</DialogTitle>
          <DialogDescription>{networks ? "Choose a network, then run it or edit it." : "Run it now, or edit its network first."}</DialogDescription>
        </DialogHeader>
        {networks && (
          <div className="flex min-w-0 flex-col gap-2">
            <Label id={networksId} className="text-xs font-normal text-muted-foreground">
              Network
            </Label>
            <div className="grid min-w-0 gap-2 sm:grid-cols-2">
              <RadioGroup
                aria-labelledby={networksId}
                value={chosen}
                onValueChange={setChosen}
                disabled={busy}
                className="max-h-72 content-start gap-0 overflow-y-auto rounded-md border p-1"
                data-testid="open-project-networks"
              >
                {networks.map((n) => {
                  const error = networkErrors[n];
                  const doc = descriptions[n];
                  const brief = doc ? docBrief(doc) : null;
                  return (
                    <Label
                      key={n}
                      className={cn(
                        "flex items-start gap-2 rounded-sm px-2 py-1.5 font-normal",
                        error ? "opacity-70" : "cursor-pointer hover:bg-muted/60",
                        chosen === n && "bg-accent",
                      )}
                    >
                      <RadioGroupItem value={n} disabled={error !== undefined} className="mt-0.5" data-testid={`open-project-network-${networkLabel(n)}`} />
                      <span className="flex min-w-0 flex-col gap-0.5">
                        <span className="truncate">{networkLabel(n)}</span>
                        {error !== undefined ? (
                          <span className="text-xs text-destructive">Can't be used: {error}</span>
                        ) : (
                          brief && <span className="line-clamp-2 text-xs text-muted-foreground">{brief.title ?? brief.summary}</span>
                        )}
                      </span>
                    </Label>
                  );
                })}
              </RadioGroup>
              <div className="max-h-72 min-w-0 overflow-y-auto rounded-md border px-3 py-2 break-words" data-testid="open-project-network-description">
                {chosenDoc ? <Markdown>{chosenDoc}</Markdown> : <p className="text-sm text-muted-foreground">{networkLabel(chosen)} has no description.</p>}
              </div>
            </div>
          </div>
        )}
        {names.length > 1 && (
          <div className="flex flex-col gap-2">
            <Label id={groupId} className="text-xs font-normal text-muted-foreground">
              Input file for the run
            </Label>
            {/* A list that scrolls: a project can have many input files. */}
            <RadioGroup
              aria-labelledby={groupId}
              value={choice ?? ""}
              onValueChange={setChoice}
              disabled={busy}
              className="max-h-60 gap-0 overflow-y-auto rounded-md border p-1"
              data-testid="open-project-inputs"
            >
              {names.map((n) => (
                <Label
                  key={n}
                  className={cn(
                    "flex cursor-pointer items-center gap-2 rounded-sm px-2 py-1.5 font-normal hover:bg-muted/60",
                    choice === n && "bg-accent",
                  )}
                >
                  <RadioGroupItem value={n} data-testid={`open-project-input-${inputLabel(n)}`} />
                  <span className="min-w-0 truncate">{inputLabel(n)}</span>
                  {loose.includes(n) && <span className="shrink-0 text-xs text-muted-foreground">(not in the project)</span>}
                </Label>
              ))}
            </RadioGroup>
          </div>
        )}
        {names.length === 1 && <p className="text-sm text-muted-foreground">Input file: {inputLabel(names[0]!)}</p>}
        {names.length === 0 && <p className="text-sm text-muted-foreground">The project has no input file: the network runs without input.</p>}
        {error && (
          <Notice tone="error" data-testid="open-project-error">
            {error}
          </Notice>
        )}
        <DialogFooter>
          {docs && onDocs && (
            <Button variant="outline" onClick={onDocs} disabled={busy} className="sm:mr-auto" title={`Read ${docs}`} data-testid="open-project-docs">
              <BookOpen data-icon="inline-start" />
              Notes
            </Button>
          )}
          <Button variant="outline" onClick={() => onEdit(chosen)} disabled={busy} data-testid="open-project-edit">
            <Code2 data-icon="inline-start" />
            Edit network
          </Button>
          <Button ref={runButton} onClick={() => onRun(names.length === 0 ? null : choice, chosen)} disabled={busy} data-testid="open-project-run">
            <PlayCircle data-icon="inline-start" />
            {busy ? "Building…" : "Run"}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
