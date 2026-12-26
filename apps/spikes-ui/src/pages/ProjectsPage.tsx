import { Download, FilePlus, FolderOpen, FolderPlus, Save, Upload, X } from "lucide-react";
import { useRef, useState } from "react";
import { Field, Heading, Notice, Panel, PanelHeader } from "@/components/kit";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { toast } from "sonner";
import { OpenProjectDialog } from "../components/OpenProjectDialog";
import { useConnection } from "../connection";
import { NotesDrawer } from "../components/NotesDrawer";
import { DescriptionDrawer } from "../components/DescriptionDrawer";
import { RecentProject } from "../components/ProjectRow";
import { TopicsPanel } from "../components/TopicsPanel";
import { LeaveProjectDialog } from "../components/LeaveProjectDialog";
import { pickFolder, pickInputFile, readProject, type ReadProject } from "../files";
import { applyAndBuild, NetworkErrors } from "../launch";
import { projectClosed, projectLoaded } from "../openProject";
import { edited, saveProjectTo, useUnsaved } from "../saveProject";
import { emptyInputFile, parseInputFile, serializeInputFile } from "../inputFile";
import { serializeProject } from "../project";
import {
  forget,
  forgetRecent,
  inputFileChanged,
  inputFileSaved,
  inputsSelected,
  lastNetworkIn,
  lastNetworkSelected,
  networkSelected,
  projectRenamed,
  setDescription,
  useProject,
  useSession,
  writableProject,
} from "../store";
import { inTauri } from "../tauriClient";
import { baseName, topicOf } from "../topic";
import { useTopics } from "../topicFiles";

function download(name: string, content: string | Uint8Array) {
  const url = URL.createObjectURL(new Blob([content as BlobPart], { type: typeof content === "string" ? "text/plain" : "application/octet-stream" }));
  const a = Object.assign(document.createElement("a"), { href: url, download: name });
  a.click();
  URL.revokeObjectURL(url);
}

/** The open project (a folder with project.toml and the network on the desktop, files in and out in the browser), the
 *  topics with their projects, and recent projects outside them. Choosing a project asks whether to run it (`onRun`, once
 *  it's built) or edit its network (`onEdit`), and only then opens it. */
export function ProjectsPage({ onRun, onEdit }: { onRun: () => void; onEdit: () => void }) {
  const { folder, project, inputFiles, dataFiles, networkTexts, networkErrors, recent, savedProject } = useProject();
  const description = useSession((s) => s.description);
  const [message, setMessage] = useState<{ ok: boolean; text: string } | null>(null);
  const fileInput = useRef<HTMLInputElement>(null);
  const inputUpload = useRef<HTMLInputElement>(null);
  const desktop = inTauri();
  /** The project whose notes are open in the drawer. */
  const [notes, setNotes] = useState<{ folder: string; entry: string } | null>(null);
  /** The project whose description is open in its drawer. */
  const [openDescription, setOpenDescription] = useState<{ folder: string; doc: string } | null>(null);
  const unsaved = useUnsaved();
  const topics = useTopics((s) => s.folders);
  const topic = topicOf(folder, topics);
  const others = recent.filter((dir) => topicOf(dir, topics) === null);
  const { client } = useConnection();
  const loose = useProject((s) => s.loose);
  /** A project that was read, to open once it's chosen what to do with it (until then, the one before stays). */
  const [pending, setPending] = useState<{ folder: string; read: Extract<ReadProject, { kind: "project" }> } | null>(null);
  /** What to do once the open project's unsaved edits are saved, or given up. */
  const [leaving, setLeaving] = useState<{ then: () => void } | null>(null);
  const leave = (then: () => void) => (edited() ? setLeaving({ then }) : then());
  // Run the project, or edit it?
  const [asking, setAsking] = useState(false);
  const [launching, setLaunching] = useState(false);
  const [launchError, setLaunchError] = useState<string | null>(null);
  const ask = () => {
    setLaunchError(null);
    setAsking(true);
  };
  /** Makes the project that was read the open one. */
  const opened = async (folder: string, read: Extract<ReadProject, { kind: "project" }>) => {
    forget(); // a new engine session is created when the network is applied
    await projectLoaded(folder, read);
    lastNetworkSelected();
    setPending(null);
  };
  const run = async (inputs: string | null, network: string) => {
    if (!client) return setLaunchError("Not connected to the engine: check the connection (Settings), then try again.");
    if (pending) await opened(pending.folder, pending.read);
    if (inputs !== null) inputsSelected(inputs);
    networkSelected(network);
    setLaunchError(null);
    setLaunching(true);
    try {
      await applyAndBuild(client);
      setAsking(false);
      onRun();
    } catch (e) {
      const text = e instanceof Error ? e.message : String(e);
      if (e instanceof NetworkErrors) {
        // The errors are marked in the editor.
        setAsking(false);
        toast.error("Not run", { description: text, duration: 10_000 });
        onEdit();
      } else if (useSession.getState().network !== null) {
        // Built, but the input file couldn't be given to it: the Run page says what's wrong with it.
        setAsking(false);
        toast.error("Built, but the inputs weren't given to the run", { description: text, duration: 10_000 });
        onRun();
      } else {
        setLaunchError(text);
      }
    } finally {
      setLaunching(false);
    }
  };

  const attempt = (f: () => Promise<void>) => async () => {
    setMessage(null);
    try {
      await f();
    } catch (e) {
      setMessage({ ok: false, text: e instanceof Error ? e.message : String(e) });
    }
  };

  /** A folder without project.toml and with several networks: which to open. */
  const [choose, setChoose] = useState<{ folder: string; networks: string[] } | null>(null);

  const open = async (dir: string, network?: string) => {
    setChoose(null);
    const read = await readProject(dir, network);
    if (read.kind === "choose") return setChoose({ folder: dir, networks: read.networks });
    const { description: text, looseFiles, skipped, saved } = read;
    const unlisted = Object.keys(looseFiles);
    if (unlisted.length > 0 || skipped.length > 0) {
      setMessage({
        ok: skipped.length === 0,
        text:
          (unlisted.length > 0 ? `${unlisted.join(", ")} ${unlisted.length === 1 ? "is" : "are"} in the folder but not in the project: ${unlisted.length === 1 ? "it's" : "they're"} on the Inputs page, where Add to project lists ${unlisted.length === 1 ? "it" : "them"}. ` : "") +
          (skipped.length > 0 ? `Couldn't read: ${skipped.join("; ")}` : ""),
      });
    }
    if (!text) {
      // No network to run: straight to the editor (Save writes the files).
      await opened(dir, read);
      if (!saved) toast.info(`${dir} has no project.toml or .boo file`, { description: "A new project there, with an empty network: Save writes them." });
      onEdit();
      return;
    }
    setPending({ folder: dir, read });
    ask();
  };
  /** Chooses a project: the open one is left first. */
  const chooseProject = (dir: string) => {
    if (dir === folder && unsaved) return ask(); // (it's here, with its edits: not read again)
    leave(() => void attempt(() => open(dir))());
  };

  const save = async (dir: string) => {
    await saveProjectTo(dir);
    setMessage({ ok: true, text: `Saved to ${dir}` });
  };

  // What's asked about: the project that was read, or the open one.
  const askedFolder = pending?.folder ?? folder;
  const from = pending?.read;
  const asked = from
    ? {
        project: from.project.name,
        names: [...from.project.inputs, ...Object.keys(from.looseFiles)],
        loose: Object.keys(from.looseFiles),
        selected: from.project.selectedInputs,
        networks: from.project.networks,
        network: lastNetworkIn(pending.folder, from.networkTexts) ?? from.project.network,
        networkTexts: from.networkTexts,
        networkErrors: from.networkErrors,
        docs: from.project.docs ?? null,
      }
    : { project: project.name, names: project.inputs, loose, selected: project.selectedInputs, networks: project.networks, network: project.network, networkTexts, networkErrors, docs: project.docs ?? null };

  return (
    <div className="mx-auto flex w-[90%] flex-col gap-3">
      <Panel>
        <div className="flex items-end gap-3">
          <Field
            className="flex-1"
            label="Project name"
            value={project.name}
            onChange={(e) => {
              projectRenamed(e.target.value);
              setDescription({ name: e.target.value, description });
            }}
          />
          {unsaved && (
            <Badge className="mb-1.5 border-0 bg-warning text-black" data-testid="unsaved">
              unsaved changes
            </Badge>
          )}
        </div>
        <p className="text-sm text-muted-foreground">
          {topic !== null && <span data-testid="project-topic">In the topic {baseName(topic)}: </span>}
          {folder ?? (desktop ? "Not saved to a folder yet." : "In this browser only; download the files to keep them.")}
        </p>
        {desktop ? (
          <div className="flex flex-wrap gap-2">
            <Button
              variant="outline"
              onClick={() =>
                leave(() => {
                  projectClosed();
                  onEdit(); // a new project starts with writing its network
                })
              }
            >
              <FilePlus data-icon="inline-start" />
              New
            </Button>
            <Button
              variant="outline"
              onClick={attempt(async () => {
                const dir = await pickFolder("Open a project folder");
                if (dir) chooseProject(dir);
              })}
            >
              <FolderOpen data-icon="inline-start" />
              Open project…
            </Button>
            <Button
              disabled={!unsaved && folder !== null}
              onClick={attempt(async () => {
                const dir = folder ?? (await pickFolder("Choose a folder for the project"));
                if (dir) await save(dir);
              })}
            >
              <Save data-icon="inline-start" />
              Save
            </Button>
            <Button
              variant="outline"
              onClick={attempt(async () => {
                const dir = await pickFolder("Save the project into a folder");
                if (dir) await save(dir);
              })}
            >
              <FolderPlus data-icon="inline-start" />
              Save as…
            </Button>
            {folder !== null && (
              <Button variant="outline" title="Close the project; its files stay where they are" onClick={() => leave(projectClosed)} data-testid="project-close">
                <X data-icon="inline-start" />
                Close
              </Button>
            )}
          </div>
        ) : (
          <div className="flex flex-wrap gap-2">
            <Button variant="outline" onClick={() => fileInput.current?.click()} data-testid="open-file">
              <Upload data-icon="inline-start" />
              Open a .boo file…
            </Button>
            <input
              ref={fileInput}
              type="file"
              accept=".boo,text/plain"
              hidden
              data-testid="file-input"
              onChange={(e) => {
                const file = e.target.files?.[0];
                if (!file) return;
                void file.text().then((text) => {
                  const name = file.name.replace(/\.boo$/, "");
                  forget();
                  projectRenamed(name);
                  setDescription({ name, description: text });
                  ask();
                });
                e.target.value = "";
              }}
            />
            <Button
              variant="outline"
              onClick={
                desktop
                  ? attempt(async () => {
                      const picked = await pickInputFile();
                      if (!picked) return;
                      const name = picked.path.split(/[\\/]/).pop()!;
                      inputFileChanged(name, parseInputFile(picked.text, name));
                      inputFileSaved(name, picked.path);
                      inputsSelected(name);
                      setMessage({ ok: true, text: `Opened ${picked.path}: runs use it (Run page › Input file).` });
                    })
                  : () => inputUpload.current?.click()
              }
              data-testid="open-inputs"
            >
              <Upload data-icon="inline-start" />
              Open an input file…
            </Button>
            <input
              ref={inputUpload}
              type="file"
              accept=".toml,text/plain"
              hidden
              data-testid="inputs-file-input"
              onChange={(e) => {
                const file = e.target.files?.[0];
                if (!file) return;
                void file.text().then((text) => {
                  try {
                    inputFileChanged(file.name, parseInputFile(text, file.name));
                    inputsSelected(file.name);
                    setMessage({ ok: true, text: `Opened ${file.name}: runs use it (Run page › Input file).` });
                  } catch (err) {
                    setMessage({ ok: false, text: err instanceof Error ? err.message : String(err) });
                  }
                });
                e.target.value = "";
              }}
            />
            <Button variant="outline" onClick={() => download(project.network, description)} data-testid="download-network">
              <Download data-icon="inline-start" />
              Download {project.network}
            </Button>
            <Button variant="outline" onClick={() => download("project.toml", serializeProject(writableProject(useProject.getState())))}>
              <Download data-icon="inline-start" />
              Download project.toml
            </Button>
            {project.inputs.map((name) => (
              <Button key={name} variant="outline" onClick={() => download(name, serializeInputFile(inputFiles[name] ?? emptyInputFile()))}>
                <Download data-icon="inline-start" />
                Download {name}
              </Button>
            ))}
            {Object.entries(dataFiles).map(([name, bytes]) => (
              <Button key={name} variant="outline" onClick={() => download(name.split("/").pop() ?? name, bytes)} data-testid={`download-data-${name}`}>
                <Download data-icon="inline-start" />
                Download {name}
              </Button>
            ))}
          </div>
        )}
        {choose && (
          <div className="flex flex-col gap-2 rounded-md border p-3" data-testid="choose-network">
            <p className="text-sm">
              {choose.folder} has no project.toml, and {choose.networks.length} networks. Which is the project's? (Save then writes its
              project.toml.)
            </p>
            <div className="flex flex-wrap gap-2">
              {choose.networks.map((n) => (
                <Button key={n} size="sm" variant="outline" onClick={attempt(() => open(choose.folder, n))}>
                  {n}
                </Button>
              ))}
              <Button size="sm" variant="ghost" onClick={() => setChoose(null)}>
                Cancel
              </Button>
            </div>
          </div>
        )}
        {message && (
          <Notice tone={message.ok ? "success" : "error"} onClose={() => setMessage(null)}>
            {message.text}
          </Notice>
        )}
      </Panel>
      {desktop && (
        <TopicsPanel
          current={folder}
          refresh={savedProject}
          onOpen={chooseProject}
          onCloseProject={() => leave(projectClosed)}
          onNotes={(dir, entry) => setNotes({ folder: dir, entry })}
          onDescription={(dir, doc) => setOpenDescription({ folder: dir, doc })}
        />
      )}
      {desktop && others.length > 0 && (
        <Panel className="gap-1">
          <PanelHeader className="mb-1">
            <Heading>Other projects</Heading>
          </PanelHeader>
          <ul className="flex flex-col">
            {others.map((dir) => (
              <li key={dir} className="flex items-center gap-2 rounded-md hover:bg-muted">
                <RecentProject
                  dir={dir}
                  onOpen={() => chooseProject(dir)}
                  onNotes={(entry) => setNotes({ folder: dir, entry })}
                  onDescription={(doc) => setOpenDescription({ folder: dir, doc })}
                />
                <Button variant="ghost" size="icon-xs" title="Remove from the list" aria-label="Remove from the list" onClick={() => forgetRecent(dir)}>
                  <X />
                </Button>
              </li>
            ))}
          </ul>
        </Panel>
      )}
      {notes && <NotesDrawer folder={notes.folder} entry={notes.entry} title={notes.folder.split(/[\\/]/).pop() ?? "Notes"} onClose={() => setNotes(null)} />}
      {openDescription && (
        <DescriptionDrawer
          title={openDescription.folder.split(/[\\/]/).pop() ?? "Project"}
          doc={openDescription.doc}
          onClose={() => setOpenDescription(null)}
        />
      )}
      {leaving && (
        <LeaveProjectDialog
          name={project.name}
          onClose={() => setLeaving(null)}
          onLeave={() => {
            setLeaving(null);
            leaving.then();
          }}
        />
      )}
      <OpenProjectDialog
        open={asking}
        {...asked}
        busy={launching}
        error={launchError}
        hidden={notes !== null}
        onDocs={() => askedFolder !== null && asked.docs && setNotes({ folder: askedFolder, entry: asked.docs })}
        onRun={(inputs, network) => void run(inputs, network)}
        onEdit={(network) =>
          void attempt(async () => {
            if (pending) await opened(pending.folder, pending.read);
            networkSelected(network);
            setAsking(false);
            onEdit();
          })()
        }
        onClose={() => {
          setAsking(false);
          if (pending) setMessage(null); // (what it said was about the project that's not opened)
          setPending(null);
        }}
      />
    </div>
  );
}
