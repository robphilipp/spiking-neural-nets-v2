import { BookOpen, CloudDownload, Copy, FilePlus, FileText, FolderMinus, FolderOpen, FolderPlus, GitBranch, Pencil, RefreshCw, X } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { cn } from "@/lib/utils";
import { Heading, Notice, Panel, PanelHeader } from "@/components/kit";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { CloneDialog } from "./CloneDialog";
import { docBrief } from "../docComment";
import { pickFolder } from "../files";
import { baseName } from "../topic";
import { copyProjectInto, createProjectIn, isTopic, projectUnlisted, type ReadTopic, readTopic, readTopicName, topicForgotten, topicOpened, topicSelected, updateTopic, useTopics } from "../topicFiles";
import { useVersionControl } from "../gitStore";
import { VersionControlDialog } from "./VersionControl";
import { RemoveProjectDialog } from "./RemoveProjectDialog";
import { NewProjectDialog, TopicDialog } from "./TopicDialogs";
import { ProjectRow } from "./ProjectRow";
import { TopicsHelp } from "./TopicsHelp";

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

type Asking = { kind: "new" | "clone" } | { kind: "convert"; folder: string } | { kind: "edit"; folder: string; name: string; doc: string } | { kind: "project" | "versions"; folder: string } | { kind: "remove"; folder: string; name: string; project: string } | null;

/**
 * The topics (folders of related projects): a list on the left, and the chosen one's description and projects on the
 * right. `onOpen` opens a project; `refresh` changes when a project was saved, so the list is read again.
 */
export function TopicsPanel({
  current,
  refresh,
  onOpen,
  onCloseProject,
  onNotes,
  onDescription,
}: {
  /** The open project's folder. */
  current: string | null;
  refresh: unknown;
  onOpen: (dir: string) => void;
  /** Closes the open project. */
  onCloseProject: () => void;
  onNotes: (folder: string, entry: string) => void;
  onDescription: (folder: string, doc: string) => void;
}) {
  const { folders, selected } = useTopics();
  const versions = useVersionControl((s) => (selected === null ? undefined : s.choices[selected]));
  const [read, setRead] = useState<{ folder: string; topic: ReadTopic | null; error: string | null } | null>(null);
  const [asking, setAsking] = useState<Asking>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  // Only the latest read counts (another topic may be chosen while one is being read).
  const turn = useRef(0);
  const load = useCallback(async (folder: string | null) => {
    const mine = ++turn.current;
    if (folder === null) return setRead(null);
    let next: { folder: string; topic: ReadTopic | null; error: string | null };
    try {
      next = { folder, topic: await readTopic(folder), error: null };
    } catch (e) {
      next = { folder, topic: null, error: message(e) };
    }
    if (mine === turn.current) setRead(next);
  }, []);
  useEffect(() => void load(selected), [load, selected, refresh]);
  // The list's names (the chosen topic's is read again with it, so a new name shows at once).
  const [names, setNames] = useState<Record<string, string>>({});
  useEffect(() => {
    let live = true;
    void Promise.all(folders.map(async (f) => [f, await readTopicName(f)] as const)).then((all) => live && setNames(Object.fromEntries(all)));
    return () => {
      live = false;
    };
  }, [folders, read]);

  const attempt = (f: () => Promise<void>) => async () => {
    setError(null);
    setBusy(true);
    try {
      await f();
    } catch (e) {
      setError(message(e));
    } finally {
      setBusy(false);
    }
  };
  const openFolder = async (folder: string) => {
    if (await isTopic(folder)) topicOpened(folder);
    else setAsking({ kind: "convert", folder });
  };
  const openTopic = attempt(async () => {
    const folder = await pickFolder("Open a topic: a folder of projects");
    if (folder) await openFolder(folder);
  });
  const shown = read?.folder === selected ? read : null;
  const topic = shown?.topic?.topic;
  return (
    <Panel className="gap-0" data-testid="topics">
      <PanelHeader>
        <Heading className="flex-1">Topics</Heading>
        <TopicsHelp page="README.md" label="Help" title="What topics and projects are, and keeping versions of them with git" />
        <Button variant="outline" size="sm" onClick={() => setAsking({ kind: "new" })} data-testid="topic-new">
          <FolderPlus data-icon="inline-start" />
          New topic…
        </Button>
        <Button variant="outline" size="sm" disabled={busy} onClick={openTopic} data-testid="topic-open">
          <FolderOpen data-icon="inline-start" />
          Open topic…
        </Button>
        <Button variant="outline" size="sm" onClick={() => setAsking({ kind: "clone" })} data-testid="topic-clone">
          <CloudDownload data-icon="inline-start" />
          Clone…
        </Button>
      </PanelHeader>
      {error && (
        <Notice tone="error" className="mt-3" onClose={() => setError(null)} data-testid="topic-error">
          {error}
        </Notice>
      )}
      {folders.length === 0 ? (
        <p className="pt-3 text-sm text-muted-foreground">A topic is a folder of related projects, with notes of its own. Make one, or open a folder that has projects in it.</p>
      ) : (
        // The list and the chosen topic look like tabs and their page: the chosen one is as white as its content, and open to it.
        <div className={cn("-mx-4 -mb-3 grid md:grid-cols-[13rem_minmax(0,1fr)]", error && "mt-3 border-t")}>
          <ul className="flex flex-col border-b bg-muted/60 py-2 md:border-r md:border-b-0" data-testid="topic-list">
            {folders.map((f) => (
              <li key={f} className={cn(
                  "group flex items-center border-y border-l-4 border-y-transparent border-l-transparent pr-1",
                  f === selected ? "border-y-border border-l-primary bg-card font-medium first:border-t-border md:-mr-px" : "text-muted-foreground hover:bg-muted hover:text-foreground",
                )}>
                <button type="button" className="min-w-0 flex-1 truncate px-2 py-1.5 text-left text-sm" aria-current={f === selected || undefined} title={f} onClick={() => topicSelected(f)} data-testid="topic-entry">
                  {names[f] ?? baseName(f)}
                </button>
                <Button
                  variant="ghost"
                  size="icon-xs"
                  className="opacity-0 group-hover:opacity-100 focus-visible:opacity-100"
                  title="Remove from the list (its files stay)"
                  aria-label={`Remove ${baseName(f)} from the list`}
                  onClick={() => topicForgotten(f)}
                >
                  <X />
                </Button>
              </li>
            ))}
          </ul>
          <div className="flex min-w-0 flex-col gap-3 px-4 py-3" data-testid="topic-detail">
            {shown?.error && (
              <Notice
                tone="error"
                action={
                  <Button size="sm" variant="outline" onClick={openTopic}>
                    Find it…
                  </Button>
                }
              >
                {shown.error}
              </Notice>
            )}
            {shown?.topic && topic && selected && (
              <>
                <div className="min-w-0">
                  <h2 className="text-lg font-semibold" data-testid="topic-name">
                    {topic.name}
                  </h2>
                  {topic.doc && (
                    <p className="text-sm text-muted-foreground" data-testid="topic-summary">
                      {docBrief(topic.doc).summary}
                    </p>
                  )}
                  <p className="truncate text-xs text-muted-foreground" title={selected}>
                    {selected}
                  </p>
                </div>
                <div className="flex flex-wrap items-center gap-2" data-testid="topic-buttons">
                  <Button variant="outline" size="sm" disabled={!topic.docs} title={topic.docs ? `Read ${topic.docs}` : "This topic has no notes (no docs entry in its topic.toml)"} onClick={() => topic.docs && onNotes(selected, topic.docs)} data-testid="topic-own-notes">
                    <BookOpen data-icon="inline-start" />
                    Notes
                  </Button>
                  <Button variant="outline" size="sm" disabled={!topic.doc} title={topic.doc ? "Read the topic's description" : "This topic has no description"} onClick={() => topic.doc && onDescription(selected, topic.doc)} data-testid="topic-own-description">
                    <FileText data-icon="inline-start" />
                    Description
                  </Button>
                  <Button variant="outline" size="sm" title="Whether versions of the topic's files are kept" onClick={() => setAsking({ kind: "versions", folder: selected })} data-testid="topic-versions">
                    <GitBranch data-icon="inline-start" />
                    {versions === "remote" ? "Git, with a remote" : versions === "local" ? "Local git" : "No git"}
                  </Button>
                  <Button variant="ghost" size="icon-sm" title="Change the topic's name and description" aria-label="Edit the topic" onClick={() => setAsking({ kind: "edit", folder: selected, name: topic.name, doc: topic.doc ?? "" })} data-testid="topic-edit">
                    <Pencil />
                  </Button>
                  <Button variant="ghost" size="icon-sm" title="Read the folder again" aria-label="Refresh" onClick={() => void load(selected)}>
                    <RefreshCw />
                  </Button>
                </div>
                <Heading className="border-t pt-3">Projects in {topic.name}</Heading>
                <ul className="flex flex-col" data-testid="topic-projects">
                  {shown.topic.projects.map((p) => (
                    <li key={p.name} className={cn("flex items-center gap-2 rounded-md hover:bg-muted", p.folder === current && "bg-muted")}>
                      <ProjectRow
                        dir={p.folder}
                        info={p}
                        testId="topic"
                        disabled={p.missing}
                        below={p.missing ? "topic.toml lists it, but the folder isn't there" : p.doc ? docBrief(p.doc).summary : "No description"}
                        onOpen={() => onOpen(p.folder)}
                        onNotes={(entry) => onNotes(p.folder, entry)}
                        onDescription={(doc) => onDescription(p.folder, doc)}
                      />
                      {p.folder === current && (
                        <>
                          <Badge variant="outline" className="bg-card" data-testid="topic-project-open">
                            open
                          </Badge>
                          <Button variant="outline" size="sm" title="Close the project; it stays in the topic" onClick={onCloseProject} data-testid="topic-project-close">
                            Close
                          </Button>
                        </>
                      )}
                      <Button
                        variant="ghost"
                        size="icon-sm"
                        className="mr-1 text-muted-foreground"
                        title={p.missing ? "Take it off the topic's list" : "Remove it from the topic…"}
                        aria-label={`Remove ${p.name} from the topic`}
                        onClick={
                          p.missing
                            ? attempt(async () => {
                                await projectUnlisted(selected, p.name);
                                await load(selected);
                              })
                            : () => setAsking({ kind: "remove", folder: selected, name: p.name, project: p.folder })
                        }
                        data-testid="topic-project-remove"
                      >
                        {p.missing ? <X /> : <FolderMinus />}
                      </Button>
                    </li>
                  ))}
                  {shown.topic.projects.length === 0 && <li className="text-sm text-muted-foreground">No projects yet.</li>}
                </ul>
                <div className="flex flex-wrap gap-2">
                  <Button variant="outline" size="sm" onClick={() => setAsking({ kind: "project", folder: selected })} data-testid="topic-new-project">
                    <FilePlus data-icon="inline-start" />
                    New project…
                  </Button>
                  <Button
                    variant="outline"
                    size="sm"
                    disabled={busy}
                    title="Copies a project's folder into the topic; the original stays as it is"
                    onClick={attempt(async () => {
                      const source = await pickFolder("Choose a project to copy into the topic");
                      if (!source) return;
                      await copyProjectInto(selected, source);
                      await load(selected);
                    })}
                    data-testid="topic-copy-project"
                  >
                    <Copy data-icon="inline-start" />
                    Copy a project here…
                  </Button>
                </div>
              </>
            )}
          </div>
        </div>
      )}
      {(asking?.kind === "new" || asking?.kind === "convert") && (
        <TopicDialog folder={asking.kind === "convert" ? asking.folder : null} onClose={() => setAsking(null)} onCreated={topicOpened} />
      )}
      {asking?.kind === "clone" && <CloneDialog onClose={() => setAsking(null)} onCloned={(folder) => void attempt(() => openFolder(folder))()} />}
      {asking?.kind === "edit" && (
        <TopicDialog
          folder={asking.folder}
          editing={{ name: asking.name, doc: asking.doc }}
          onSave={async (name, doc) => {
            await updateTopic(asking.folder, name, doc);
            await load(asking.folder);
          }}
          onClose={() => setAsking(null)}
        />
      )}
      {asking?.kind === "versions" && <VersionControlDialog topic={asking.folder} name={topic?.name ?? baseName(asking.folder)} current={versions === "none" ? undefined : versions} onClose={() => setAsking(null)} />}
      {asking?.kind === "remove" && <RemoveProjectDialog topic={asking.folder} name={asking.name} folder={asking.project} onRemoved={() => load(asking.folder)} onClose={() => setAsking(null)} />}
      {asking?.kind === "project" && (
        <NewProjectDialog
          topic={topic?.name ?? baseName(asking.folder)}
          onCreate={async (name, folderName) => onOpen(await createProjectIn(asking.folder, name, folderName))}
          onClose={() => setAsking(null)}
        />
      )}
    </Panel>
  );
}
