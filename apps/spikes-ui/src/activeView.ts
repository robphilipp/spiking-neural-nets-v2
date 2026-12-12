import { useMemo } from "react";
import { type ChartView, DEFAULT_VIEW, parseView, ViewError } from "./chartView";
import { useChartSettings } from "./chartSettings";
import { viewFor } from "./project";
import { useProject } from "./store";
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
  viewChanged("layout", { applied: key });
}
