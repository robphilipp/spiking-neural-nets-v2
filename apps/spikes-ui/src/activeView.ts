import { useMemo } from "react";
import { type ChartView, DEFAULT_VIEW, type PageSettings, parseView, serializeView, ViewError, withPageSettings } from "./chartView";
import { useChartSettings } from "./chartSettings";
import { inFolderPath, makeFolder, writeProjectFile, writeTextAt } from "./files";
import { type Project, viewFor } from "./project";
import { useProject, writableProject } from "./store";
import { useViews, viewChanged } from "./views";

/** The chart layout the Run page uses: the project's view for its network and selected input file, or the default. */
export interface ActiveView {
  /** The view file (as project.toml names it); null: no [[views]] entry matches, so the default layout. */
  file: string | null;
  view: ChartView;
  /** Why the matching view file couldn't be used (missing, or not a valid view): the default layout is used. */
  error: string | null;
  /** Changes whenever what the page should apply changes: another file, or the file's text. */
  key: string;
}

export function useActiveView(): ActiveView {
  const network = useProject((s) => s.project.network);
  const inputs = useProject((s) => s.project.selectedInputs);
  const views = useProject((s) => s.project.views);
  const texts = useProject((s) => s.viewTexts);
  const file = viewFor({ views }, network, inputs);
  const text = file === null ? undefined : texts[file];
  return useMemo(() => {
    if (file === null) return { file, view: DEFAULT_VIEW, error: null, key: "default" };
    if (text === undefined) return { file, view: DEFAULT_VIEW, error: `${file} isn't in the project folder`, key: `missing:${file}` };
    try {
      return { file, view: parseView(text, file), error: null, key: `${file}\u0000${text}` };
    } catch (e) {
      return { file, view: DEFAULT_VIEW, error: e instanceof ViewError ? e.message : String(e), key: `bad:${file}\u0000${text}` };
    }
  }, [file, text]);
}

/**
 * Puts a view's settings into the page's stores, once for each view (`key`): the stream settings into the chart
 * settings, the time window, filter and 3D view's visibility into the Run page's view. What the view leaves out keeps
 * the page's current value. After that, changes on the page are the page's own (and kept across pages), until another
 * view applies.
 */
export function applyView({ view, key }: Pick<ActiveView, "view" | "key">) {
  if (useViews.getState().layout.applied === key) return;
  const settings = useChartSettings.getState();
  const { bufferMs, updateMs, keepMs, cadence } = view.stream;
  if (bufferMs !== undefined) settings.setBufferMs(bufferMs);
  if (updateMs !== undefined) settings.setUpdateMs(updateMs);
  if (keepMs !== undefined) settings.setKeepMs(keepMs);
  if (cadence !== undefined) settings.setCadence(cadence);
  const network3d = view.charts.find((c) => c.type === "network3d");
  viewChanged("run", {
    ...(view.windowMs !== undefined ? { windowMs: view.windowMs } : {}),
    ...(view.filter ? { filter: view.filter } : {}),
    ...(network3d && network3d.type === "network3d" ? { show3d: network3d.shown } : {}),
  });
  viewChanged("layout", { applied: key, snapshot: pageSettings() });
}

/** The Run page's settings now. */
export function pageSettings(): PageSettings {
  const { windowMs, filter, show3d } = useViews.getState().run;
  const { bufferMs, updateMs, keepMs, cadence } = useChartSettings.getState();
  return { windowMs, filter, show3d, stream: { bufferMs, updateMs, keepMs, cadence } };
}

const same = (a: PageSettings, b: PageSettings) =>
  a.windowMs === b.windowMs &&
  a.filter.mode === b.filter.mode &&
  a.filter.pattern === b.filter.pattern &&
  a.show3d === b.show3d &&
  a.stream.bufferMs === b.stream.bufferMs &&
  a.stream.updateMs === b.stream.updateMs &&
  a.stream.keepMs === b.stream.keepMs &&
  a.stream.cadence === b.stream.cadence;

/** Whether the page's settings differ from the layout's (as applied, or last saved). */
export function useLayoutModified(): boolean {
  const snapshot = useViews((s) => s.layout.snapshot);
  const run = useViews((s) => s.run);
  const chart = useChartSettings();
  if (!snapshot) return false;
  const now: PageSettings = {
    windowMs: run.windowMs,
    filter: run.filter,
    show3d: run.show3d,
    stream: { bufferMs: chart.bufferMs, updateMs: chart.updateMs, keepMs: chart.keepMs, cadence: chart.cadence },
  };
  return !same(now, snapshot);
}

/** Puts the page's settings back as the layout set them. */
export function revertView() {
  const snapshot = useViews.getState().layout.snapshot;
  if (!snapshot) return;
  const settings = useChartSettings.getState();
  settings.setBufferMs(snapshot.stream.bufferMs);
  settings.setUpdateMs(snapshot.stream.updateMs);
  settings.setKeepMs(snapshot.stream.keepMs);
  settings.setCadence(snapshot.stream.cadence);
  viewChanged("run", { windowMs: snapshot.windowMs, filter: snapshot.filter, show3d: snapshot.show3d });
}

/** A new view file's path for a name: `views/<name>.view.toml` (the name made safe for a file name). */
export function newViewFile(name: string): string {
  const safe = name.trim().replace(/\.view\.toml$/i, "").replace(/[^\w.-]+/g, "-").replace(/^-+|-+$/g, "") || "layout";
  return `views/${safe}.view.toml`;
}

/**
 * Save layout: the layout with the page's settings, written to its view file in the project folder. With no view
 * file for this network and input file (`active.file` null), `name` makes one, `views/<name>.view.toml`, and a
 * [[views]] entry for them is added to project.toml (written as last saved, plus the entry: other unsaved changes to
 * the project stay unsaved). Returns the file written.
 */
export async function saveView(active: ActiveView, name?: string): Promise<string> {
  const state = useProject.getState();
  if (state.folder === null) throw new Error("Save the project to a folder first: a layout is a file in the project folder");
  const folder = state.folder;
  const file = active.file ?? newViewFile(name ?? "layout");
  const base = active.file === null && name ? { ...active.view, name: name.trim() } : active.view;
  const text = serializeView(withPageSettings(base, pageSettings()));
  if (active.file === null) await makeFolder(await inFolderPath(folder, file.replace(/\/[^/]*$/, "")));
  await writeTextAt(await inFolderPath(folder, file), text);
  if (active.file === null) {
    const entry = { network: state.project.network, inputs: state.project.selectedInputs ?? "*", file };
    const saved: Project = state.savedProject ? (JSON.parse(state.savedProject) as Project) : writableProject(state);
    const written: Project = { ...saved, views: [...(saved.views ?? []), entry] };
    await writeProjectFile(folder, written);
    useProject.setState((s) => ({
      project: { ...s.project, views: [...(s.project.views ?? []), entry] },
      savedProject: s.savedProject === null ? null : JSON.stringify(written),
      viewTexts: { ...s.viewTexts, [file]: text },
    }));
  } else {
    useProject.setState((s) => ({ viewTexts: { ...s.viewTexts, [file]: text } }));
  }
  // The page is the file now (the layout's key changes, so it applies again: the same settings).
  viewChanged("layout", { snapshot: pageSettings() });
  return file;
}
