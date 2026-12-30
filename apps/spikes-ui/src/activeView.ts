import { useMemo } from "react";
import { create } from "zustand";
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
  /** The layout as its file has it (`view` is the editor's draft while there is one). */
  base: ChartView;
  /** Whether `view` is the editor's unsaved draft. */
  drafted: boolean;
}

// ----- the layout editor's draft -----

/** The layout editor: open or not, and its unsaved draft of the active layout (which the page shows meanwhile). */
export interface LayoutDraft {
  open: boolean;
  /** The chart to show first, by its place in the layout. */
  focus: number | null;
  draft: ChartView | null;
  /** The Text tab's text as typed: Save writes it as it is (comments and all) while it's set. */
  text: string | null;
  /** The layout the draft was made from (its `key`): a draft of another layout is dropped. */
  of: string | null;
}

export const useLayoutDraft = create<LayoutDraft>()(() => ({ open: false, focus: null, draft: null, text: null, of: null }));

/** Opens the layout editor (at chart `focus`). */
export function openLayoutEditor(focus?: number) {
  useLayoutDraft.setState({ open: true, focus: focus ?? null });
}

/** Closes the editor; its draft stays (the page keeps showing it, and "modified") until saved or discarded. */
export function closeLayoutEditor() {
  useLayoutDraft.setState({ open: false, focus: null });
}

/**
 * The editor's new draft of `active`'s layout (`text`: the Text tab's text, as typed). The page shows it at once; its
 * window, filter, 3D view and [stream] settings, where they changed, go into the page's settings (they're the page's,
 * as when a layout applies).
 */
export function setLayoutDraft(active: Pick<ActiveView, "key" | "base">, view: ChartView, text?: string) {
  const { draft, of } = useLayoutDraft.getState();
  const before = draft && of === active.key ? draft : active.base;
  pushSettings(before, view);
  useLayoutDraft.setState({ draft: view, text: text ?? null, of: active.key });
}

/** Drops the draft, and puts the page's settings back as the layout set them. */
export function discardLayoutDraft() {
  useLayoutDraft.setState({ draft: null, text: null, of: null });
  revertView();
}

/** The settings that changed from `before` to `after` into the page's stores. */
function pushSettings(before: ChartView, after: ChartView) {
  const settings = useChartSettings.getState();
  const s0 = before.stream;
  const s1 = after.stream;
  if (s1.bufferMs !== undefined && s1.bufferMs !== s0.bufferMs) settings.setBufferMs(s1.bufferMs);
  if (s1.updateMs !== undefined && s1.updateMs !== s0.updateMs) settings.setUpdateMs(s1.updateMs);
  if (s1.keepMs !== undefined && s1.keepMs !== s0.keepMs) settings.setKeepMs(s1.keepMs);
  if (s1.cadence !== undefined && s1.cadence !== s0.cadence) settings.setCadence(s1.cadence);
  const shown = (v: ChartView) => {
    const c = v.charts.find((x) => x.type === "network3d");
    return c?.type === "network3d" ? c.shown : undefined;
  };
  const colorBy = (v: ChartView) => {
    const c = v.charts.find((x) => x.type === "network3d");
    return c?.type === "network3d" ? c.colorBy : undefined;
  };
  const connections = (v: ChartView) => {
    const c = v.charts.find((x) => x.type === "network3d");
    return c?.type === "network3d" ? c.connections : undefined;
  };
  const shape = (v: ChartView) => {
    const c = v.charts.find((x) => x.type === "network3d");
    return c?.type === "network3d" ? c.shape : undefined;
  };
  const neuronSize = (v: ChartView) => {
    const c = v.charts.find((x) => x.type === "network3d");
    return c?.type === "network3d" ? c.neuronSize : undefined;
  };
  const muscles = (v: ChartView) => {
    const c = v.charts.find((c) => c.type === "network3d");
    return c?.type === "network3d" ? c.muscles : undefined;
  };
  const bending = (v: ChartView) => {
    const c = v.charts.find((x) => x.type === "network3d");
    return c?.type === "network3d" ? c.bending : undefined;
  };
  const sameFilter = before.filter?.mode === after.filter?.mode && before.filter?.pattern === after.filter?.pattern;
  viewChanged("run", {
    ...(after.windowMs !== undefined && after.windowMs !== before.windowMs ? { windowMs: after.windowMs } : {}),
    ...(after.filter && !sameFilter ? { filter: after.filter } : {}),
    ...(shown(after) !== undefined && shown(after) !== shown(before) ? { show3d: shown(after)! } : {}),
    ...(colorBy(after) !== undefined && colorBy(after) !== colorBy(before) ? { colorBy: colorBy(after)! } : {}),
    ...(connections(after) !== undefined && connections(after) !== connections(before) ? { connections: connections(after)! } : {}),
    ...(shape(after) !== undefined && shape(after) !== shape(before) ? { shape: shape(after)! } : {}),
    ...(neuronSize(after) !== undefined && neuronSize(after) !== neuronSize(before) ? { neuronSize: neuronSize(after)! } : {}),
    ...(bending(after) !== undefined && bending(after) !== bending(before) ? { bending: bending(after)! } : {}),
    ...(muscles(after) !== undefined && muscles(after) !== muscles(before) ? { muscles: muscles(after)! } : {}),
  });
}

/** A layout's charts, styles, name and legend: what the editor changes beyond the page's settings. */
function structure(v: ChartView): string {
  const { windowMs: _w, filter: _f, stream: _s, ...rest } = v;
  return serializeView({ ...rest, stream: {}, charts: v.charts.map((c) => (c.type === "network3d" ? { ...c, shown: true, colorBy: "none", connections: true, shape: true, neuronSize: 1, bending: true, muscles: true } : c)) });
}

export function useActiveView(): ActiveView {
  const network = useProject((s) => s.project.network);
  const inputs = useProject((s) => s.project.selectedInputs);
  const views = useProject((s) => s.project.views);
  const texts = useProject((s) => s.viewTexts);
  const file = viewFor({ views }, network, inputs);
  const text = file === null ? undefined : texts[file];
  const base = useMemo((): Omit<ActiveView, "base" | "drafted"> => {
    if (file === null) return { file, view: DEFAULT_VIEW, error: null, key: "default" };
    if (text === undefined) return { file, view: DEFAULT_VIEW, error: `${file} isn't in the project folder`, key: `missing:${file}` };
    try {
      return { file, view: parseView(text, file), error: null, key: `${file}\u0000${text}` };
    } catch (e) {
      return { file, view: DEFAULT_VIEW, error: e instanceof ViewError ? e.message : String(e), key: `bad:${file}\u0000${text}` };
    }
  }, [file, text]);
  const draft = useLayoutDraft((s) => (s.of === base.key ? s.draft : null));
  return useMemo(() => ({ ...base, base: base.view, view: draft ?? base.view, drafted: draft !== null }), [base, draft]);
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
    ...(network3d && network3d.type === "network3d" ? { show3d: network3d.shown, colorBy: network3d.colorBy, connections: network3d.connections, shape: network3d.shape, neuronSize: network3d.neuronSize, bending: network3d.bending, muscles: network3d.muscles } : {}),
  });
  viewChanged("layout", { applied: key, snapshot: pageSettings() });
}

/** The Run page's settings now. */
export function pageSettings(): PageSettings {
  const { windowMs, filter, show3d, colorBy, connections, shape, neuronSize, bending, muscles } = useViews.getState().run;
  const { bufferMs, updateMs, keepMs, cadence } = useChartSettings.getState();
  return { windowMs, filter, show3d, colorBy, connections, shape, neuronSize, bending, muscles, stream: { bufferMs, updateMs, keepMs, cadence } };
}

const same = (a: PageSettings, b: PageSettings) =>
  a.windowMs === b.windowMs &&
  a.filter.mode === b.filter.mode &&
  a.filter.pattern === b.filter.pattern &&
  a.show3d === b.show3d &&
  a.colorBy === b.colorBy &&
  a.connections === b.connections &&
  a.shape === b.shape &&
  a.neuronSize === b.neuronSize &&
  a.bending === b.bending &&
  a.muscles === b.muscles &&
  a.stream.bufferMs === b.stream.bufferMs &&
  a.stream.updateMs === b.stream.updateMs &&
  a.stream.keepMs === b.stream.keepMs &&
  a.stream.cadence === b.stream.cadence;

/** Whether the page's settings differ from the layout's (as applied, or last saved). */
export function useLayoutModified(active?: Pick<ActiveView, "base" | "view" | "drafted">): boolean {
  const snapshot = useViews((s) => s.layout.snapshot);
  const text = useLayoutDraft((s) => s.text);
  const drafted = useMemo(
    () => !!active?.drafted && (text !== null || structure(active.view) !== structure(active.base)),
    [active?.drafted, active?.view, active?.base, text],
  );
  const run = useViews((s) => s.run);
  const chart = useChartSettings();
  if (drafted) return true;
  if (!snapshot) return false;
  const now: PageSettings = {
    windowMs: run.windowMs,
    filter: run.filter,
    show3d: run.show3d,
    colorBy: run.colorBy,
    connections: run.connections,
    shape: run.shape,
    neuronSize: run.neuronSize,
    bending: run.bending,
    muscles: run.muscles,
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
  viewChanged("run", { windowMs: snapshot.windowMs, filter: snapshot.filter, show3d: snapshot.show3d, colorBy: snapshot.colorBy, connections: snapshot.connections, shape: snapshot.shape, neuronSize: snapshot.neuronSize, bending: snapshot.bending, muscles: snapshot.muscles });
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
 * the project stay unsaved). `inputs` and `networks`: the entry's patterns (default: the selected input file, and the
 * network in use). Returns the
 * file written.
 */
export async function saveView(active: ActiveView, name?: string, inputs?: string, networks?: string): Promise<string> {
  const state = useProject.getState();
  if (state.folder === null) throw new Error("Save the project to a folder first: a layout is a file in the project folder");
  const folder = state.folder;
  const file = active.file ?? newViewFile(name ?? "layout");
  // The draft (or the layout) with the page's settings; or, from the editor's Text tab, its text as typed.
  const typed = active.drafted ? useLayoutDraft.getState().text : null;
  const base = active.file === null && name ? { ...active.view, name: name.trim() } : active.view;
  const text = typed ?? serializeView(withPageSettings(base, pageSettings()));
  if (active.file === null) await makeFolder(await inFolderPath(folder, file.replace(/\/[^/]*$/, "")));
  await writeTextAt(await inFolderPath(folder, file), text);
  if (active.file === null) {
    const entry = { network: networks ?? state.project.network, inputs: inputs ?? state.project.selectedInputs ?? "*", file };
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
  // The page is the file now (the layout's key changes, so it applies again: the same settings); no draft.
  useLayoutDraft.setState({ draft: null, text: null, of: null });
  viewChanged("layout", { snapshot: pageSettings() });
  return file;
}
