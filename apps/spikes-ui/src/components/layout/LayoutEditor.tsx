import { ArrowDown, ArrowUp, ChevronDown, CircleHelp, Plus, Save, Trash2, X } from "lucide-react";
import Editor, { type OnMount } from "@monaco-editor/react";
import { useEffect, useMemo, useRef, useState } from "react";
import { populationsOf } from "@spikes/client";
import { Button } from "@/components/ui/button";
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuLabel, DropdownMenuTrigger } from "@/components/ui/dropdown-menu";
import { Sheet, SheetContent, SheetDescription, SheetTitle } from "@/components/ui/sheet";
import { Input } from "@/components/ui/input";
import { cn } from "@/lib/utils";
import { type ChartSpec, type ChartView, ACTIVITY_DEFAULT, firstOf, LEARNING_DEFAULT, MAX_ROWS, parseView, SYNCHRONY_CHART_DEFAULT, serializeView, ViewError, viewErrorPath } from "../../chartView";
import { setViewNames, VIEW_LANGUAGE_ID } from "../../language/viewLanguage";
import { monaco } from "../../monaco";
import { useProject } from "../../store";
import { useThemeMode } from "../../theme";
import { COMPLETED_NAMES, lineOfError } from "../../viewText";
import { languageHelpPages } from "../../languageHelp";
import { layoutWarnings, type Neurons } from "../../layoutHelpers";
import { includeGroups } from "../../layoutGroups";
import { templates } from "../../layoutTemplates";
import type { InputFile } from "../../inputFile";
import { HelpDrawer } from "../HelpDrawer";
import { useDrawerWidth } from "../useDrawerWidth";
import { CHART_HELP, CHART_TITLES, ChartForm } from "./ChartForm";
import { GroupsForm } from "./GroupFields";
import { NewLayoutForm } from "./NewLayoutForm";
import { GeneralForm, StylesForm } from "./ViewForms";

const STORAGE_KEY = "spikes.layoutEditorWidth";

/** The section shown on the right: the layout's own settings, its color rules, or one chart. */
type Section = { kind: "general" } | { kind: "groups" } | { kind: "styles" } | { kind: "chart"; index: number };

/** Where each section is explained on the Chart layouts page (its heading's anchor). */
const HELP_ANCHOR: Record<string, string> = {
  general: "top-level-keys",
  groups: "groups-group",
  styles: "series-styles-style",
  raster: "raster",
  rate: "rate",
  activity: "activity",
  synchrony: "synchrony",
  learning: "learning",
  membrane: "membrane",
  network3d: "network3d",
  weights: "charts-chart",
  modulators: "charts-chart",
  overview: "overview",
  body: "body",
};

/** A new chart of a type, with its usual settings. */
function newChart(type: ChartSpec["type"]): ChartSpec {
  switch (type) {
    case "raster":
      return { type, neurons: null, maxRows: MAX_ROWS, order: "index" };
    case "rate":
      return { type, groupBy: "all", groups: [], aggregate: "mean", binMs: 50, y: { min: 0, max: 20, auto: true } };
    case "synchrony":
      return { type, groupBy: "population", groups: [], ...SYNCHRONY_CHART_DEFAULT };
    case "learning":
      return { type, show: "mean", groups: [], relative: false, ...LEARNING_DEFAULT };
    case "activity":
      return { type, groups: [], rowsOf: ACTIVITY_DEFAULT.rowsOf, order: "index", binMs: ACTIVITY_DEFAULT.binMs, scaleAuto: true, colormap: "magma" };
    case "membrane":
      return { type, neurons: { names: [] } };
    case "body":
      return { type, back: { names: [] }, belly: { names: [] }, bend: 1 };
    case "network3d":
      return { type, colorBy: "style", shown: true, connections: true, shape: true, neuronSize: 1, bending: true };
    default:
      return { type };
  }
}

/**
 * The chart layout editor: a drawer beside the Run page, which draws from the draft as it changes, so the page is
 * the preview. On the left the layout's sections (its settings, its color rules, its charts in order); on the right
 * the chosen one's form, with what each choice picks in the built network. A Text tab shows the same draft as the
 * view file's TOML, editable (Save then writes the text as typed). It never writes files: Save and Discard are the page's.
 */
export function LayoutEditor({
  view,
  file = null,
  network,
  onChange,
  onSave,
  onDiscard,
  onClose,
  modified = true,
  saveDisabled,
  focusChart,
  fileError,
}: {
  /** The draft. */
  view: ChartView;
  /** The view file it's saved to (null or absent: a new one, named when saved). */
  file?: string | null;
  /** The built network's neurons, for counts and picks (null before a build). */
  network: Neurons | null;
  /** The selected input file (for starting points from its sources, later). */
  inputFile?: InputFile | null;
  /** A new draft; `text`: the Text tab's text as typed, which Save then writes as it is (keeping comments). */
  onChange: (v: ChartView, text?: string) => void;
  /** Save the draft; `name`, `inputs` and `networks`: a new layout's name, and its input file and network patterns, asked for here when there is no file yet. */
  onSave: (name?: string, inputs?: string, networks?: string) => void;
  onDiscard: () => void;
  onClose: () => void;
  /** Whether the draft differs from the file. */
  modified?: boolean;
  /** Why Save can't be used (no project folder), if it can't. */
  saveDisabled?: string;
  /** Open at this chart (its index in the layout). */
  focusChart?: number;
  /** Why the layout file doesn't load, if it doesn't: the editor then opens its Text tab on the file's own text. */
  fileError?: string | null;
}) {
  const neurons = network;
  // Half the window at most, so the Run page beside it, the preview, stays in view.
  const [width, drag] = useDrawerWidth(STORAGE_KEY, (w) => Math.min(760, w / 2));
  const [section, setSection] = useState<Section>(focusChart !== undefined ? { kind: "chart", index: focusChart } : { kind: "general" });
  // A file that doesn't load is fixed in its text (the form can't show it); once a valid edit is the draft, the
  // Text tab shows the draft as usual.
  const fileText = useProject((s) => (file ? s.viewTexts[file] : undefined));
  const broken = fileError && !modified && fileText !== undefined ? { text: fileText, error: fileError } : null;
  const [tab, setTab] = useState<"form" | "text">(broken ? "text" : "form");
  const [help, setHelp] = useState<string | null>(null);
  // Whether Save is asking for a new layout's name and scope.
  const [naming, setNaming] = useState(false);
  useEffect(() => {
    if (focusChart !== undefined) setSection({ kind: "chart", index: focusChart });
  }, [focusChart]);

  // A section that no longer exists (its chart removed) falls back to the first.
  const current: Section = section.kind === "chart" && !view.charts[section.index] ? { kind: "general" } : section;
  const warnings = useMemo(() => (neurons ? layoutWarnings(view, neurons) : []), [view, neurons]);
  const chartWarnings = (i: number) => warnings.filter((w) => w.chart === i);
  const starts = useMemo(() => templates(neurons ?? []), [neurons]);

  const setCharts = (charts: ChartSpec[]) => onChange({ ...view, charts });
  const moveChart = (i: number, by: number) => {
    const charts = [...view.charts];
    const [c] = charts.splice(i, 1);
    charts.splice(i + by, 0, c!);
    setCharts(charts);
    setSection({ kind: "chart", index: i + by });
  };
  const addChart = (type: ChartSpec["type"]) => {
    const added = { ...view, charts: [...view.charts, newChart(type)] };
    // A chart that puts groups first starts with the layout's.
    onChange(type === "activity" || type === "learning" ? includeGroups(added, view.charts.length, (view.groups ?? []).map((g) => g.name)) : added);
    setSection({ kind: "chart", index: view.charts.length });
  };
  const helpKey = current.kind === "chart" ? view.charts[current.index]!.type : current.kind;

  return (
    <Sheet open modal={false} onOpenChange={(o) => !o && onClose()}>
      <SheetContent
        side="right"
        showCloseButton={false}
        className="gap-0 p-0"
        style={{ width, maxWidth: "none" }}
        data-testid="layout-editor"
        aria-describedby={undefined}
        onPointerDownOutside={(e) => e.preventDefault()}
        onInteractOutside={(e) => e.preventDefault()}
        // Escape in the Text tab's editor is the editor's (closing its suggestions or hover), and in the new
        // layout's form the form's (Cancel), not the drawer's.
        onEscapeKeyDown={(e) => {
          if (document.activeElement?.closest(".monaco-editor, [data-new-layout]")) e.preventDefault();
        }}
      >
        <SheetTitle className="sr-only">Edit the chart layout</SheetTitle>
        <SheetDescription className="sr-only">The Run page shows the draft as you edit it.</SheetDescription>
        <div className="flex items-center gap-2 border-b px-3 py-2">
          <span className="min-w-0 flex-1 truncate text-sm font-medium">
            Layout <span className="font-normal text-muted-foreground">· {file ?? "new, named when saved"}</span>
            {modified && <span className="ml-2 rounded-md bg-secondary px-1.5 py-0.5 text-xs font-normal">modified</span>}
          </span>
          <DropdownMenu modal={false}>
            <DropdownMenuTrigger asChild>
              <Button variant="outline" size="sm" data-testid="layout-start">
                Start from
                <ChevronDown data-icon="inline-end" />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="w-80">
              <DropdownMenuLabel>Replace the layout with</DropdownMenuLabel>
              {starts.map((t) => (
                <DropdownMenuItem key={t.id} className="flex-col items-start gap-0.5" onSelect={() => (onChange({ ...t.build(), name: view.name }), setSection({ kind: "general" }))} data-testid={`layout-start-${t.id}`}>
                  <span>{t.title}</span>
                  <span className="text-xs text-muted-foreground">{t.description}</span>
                </DropdownMenuItem>
              ))}
            </DropdownMenuContent>
          </DropdownMenu>
          <div className="flex overflow-hidden rounded-md border text-xs" role="tablist">
            {(["form", "text"] as const).map((t) => (
              <button
                key={t}
                type="button"
                role="tab"
                aria-selected={tab === t}
                className={cn("px-2.5 py-1", tab === t ? "bg-primary text-primary-foreground" : "hover:bg-muted")}
                onClick={() => setTab(t)}
                data-testid={`layout-tab-${t}`}
              >
                {t === "form" ? "Form" : "Text"}
              </button>
            ))}
          </div>
          <Button variant="outline" size="sm" onClick={onClose} data-testid="layout-close">
            <X data-icon="inline-start" />
            Close
          </Button>
        </div>

        {!neurons && <p className="border-b bg-muted/40 px-4 py-2 text-xs text-muted-foreground">Build the network to see what each choice picks, and to pick from its populations and names.</p>}

        {tab === "form" ? (
          <div className="flex min-h-0 flex-1">
            <nav className="flex w-56 shrink-0 flex-col gap-0.5 overflow-y-auto border-r p-2 text-sm" data-testid="layout-sections">
              <SectionButton current={current.kind === "general"} onClick={() => setSection({ kind: "general" })} testId="layout-section-general">
                General
              </SectionButton>
              <SectionButton current={current.kind === "groups"} onClick={() => setSection({ kind: "groups" })} testId="layout-section-groups">
                Groups <span className="text-xs text-muted-foreground">({view.groups?.length ?? 0})</span>
                {warnings.some((w) => w.groups) && <span className="ml-1 text-warning">⚠</span>}
              </SectionButton>
              <SectionButton current={current.kind === "styles"} onClick={() => setSection({ kind: "styles" })} testId="layout-section-styles">
                Colors <span className="text-xs text-muted-foreground">({view.styles.length})</span>
                {warnings.some((w) => w.chart === null && !w.groups) && <span className="ml-1 text-warning">⚠</span>}
              </SectionButton>
              <div className="mt-2 px-2 text-xs font-medium text-muted-foreground">Charts, top to bottom</div>
              {view.charts.map((c, i) => (
                <div key={i} className={cn("group flex items-center rounded-md", current.kind === "chart" && current.index === i && "bg-muted")}>
                  <button type="button" className="min-w-0 flex-1 truncate px-2 py-1.5 text-left" onClick={() => setSection({ kind: "chart", index: i })} data-testid="layout-section-chart">
                    {c.title || CHART_TITLES[c.type]}
                    {chartWarnings(i).length > 0 && <span className="ml-1 text-warning" title={chartWarnings(i).map((w) => w.message).join("\n")}>⚠</span>}
                  </button>
                  <div className="flex opacity-0 group-hover:opacity-100 focus-within:opacity-100">
                    <Button variant="ghost" size="icon-xs" disabled={i === 0} aria-label="Move up" onClick={() => moveChart(i, -1)}>
                      <ArrowUp />
                    </Button>
                    <Button variant="ghost" size="icon-xs" disabled={i === view.charts.length - 1} aria-label="Move down" onClick={() => moveChart(i, 1)}>
                      <ArrowDown />
                    </Button>
                    <Button variant="ghost" size="icon-xs" aria-label="Remove the chart" onClick={() => setCharts(view.charts.filter((_, j) => j !== i))} data-testid="layout-remove-chart">
                      <Trash2 />
                    </Button>
                  </div>
                </div>
              ))}
              <DropdownMenu modal={false}>
                <DropdownMenuTrigger asChild>
                  <Button variant="ghost" size="sm" className="mt-1 justify-start" data-testid="layout-add-chart">
                    <Plus data-icon="inline-start" />
                    Add a chart
                  </Button>
                </DropdownMenuTrigger>
                <DropdownMenuContent align="start" className="w-72">
                  {(Object.keys(CHART_TITLES) as ChartSpec["type"][]).map((t) => (
                    <DropdownMenuItem key={t} className="flex-col items-start gap-0.5" onSelect={() => addChart(t)} data-testid={`layout-add-${t}`}>
                      <span>{CHART_TITLES[t]}</span>
                      <span className="text-xs text-muted-foreground">{CHART_HELP[t]}</span>
                    </DropdownMenuItem>
                  ))}
                </DropdownMenuContent>
              </DropdownMenu>
            </nav>
            <div className="min-w-0 flex-1 overflow-y-auto p-4">
              <div className="mb-3 flex items-center gap-2">
                <h2 className="text-base font-semibold">
                  {current.kind === "general" ? "General" : current.kind === "groups" ? "Groups" : current.kind === "styles" ? "Colors" : view.charts[current.index]!.title || CHART_TITLES[view.charts[current.index]!.type]}
                </h2>
                <button type="button" className="text-muted-foreground hover:text-foreground" aria-label="Help for this section" title="Help for this section" onClick={() => setHelp(HELP_ANCHOR[helpKey] ?? "charts-chart")} data-testid="layout-help">
                  <CircleHelp className="size-4" />
                </button>
              </div>
              {current.kind === "general" && <GeneralForm view={view} onChange={onChange} neurons={neurons} />}
              {(current.kind === "styles" || current.kind === "groups") &&
                warnings
                  .filter((w) => w.chart === null && !!w.groups === (current.kind === "groups"))
                  .map((w, i) => (
                    <p key={i} className="mb-3 rounded-md border border-warning/50 bg-warning/10 px-3 py-2 text-xs" data-testid="layout-warning">
                      {w.message}
                    </p>
                  ))}
              {current.kind === "groups" && <GroupsForm view={view} onChange={onChange} neurons={neurons} />}
              {current.kind === "styles" && <StylesForm view={view} onChange={onChange} neurons={neurons} />}
              {current.kind === "chart" && <ChartForm view={view} index={current.index} onChange={onChange} neurons={neurons} warnings={chartWarnings(current.index)} />}
            </div>
          </div>
        ) : (
          <TextTab view={view} onChange={onChange} network={network} broken={broken} />
        )}

        <div className="flex items-center gap-2 border-t px-3 py-2">
          <span
            className={cn("min-w-0 flex-1 truncate text-xs text-muted-foreground", naming && "hidden")}
            title={warnings.map((w) => (w.chart === null ? w.message : `${view.charts[w.chart]?.title || CHART_TITLES[view.charts[w.chart]!.type]}: ${w.message}`)).join("\n") || undefined}
            data-testid="layout-notes"
          >
            {warnings.length > 0 ? `${warnings.length} ${warnings.length === 1 ? "note" : "notes"} (⚠ marks where); hover for all` : "The Run page shows the draft as you edit."}
          </span>
          {!naming ? (
            <>
              <Button variant="ghost" size="sm" disabled={!modified} onClick={onDiscard} data-testid="layout-discard">
                Discard changes
              </Button>
              <Button
                size="sm"
                // Nothing to write when the page matches the file (a new layout can always be saved).
                disabled={!!saveDisabled || (!!file && !modified)}
                title={
                  saveDisabled ??
                  (!file ? "Save as a new layout: name it, and choose what it applies to" : modified ? `Write the layout to ${file}` : `No changes to save: the page matches ${file}`)
                }
                onClick={() => (file ? onSave() : setNaming(true))}
                data-testid="layout-save"
              >
                <Save data-icon="inline-start" />
                Save layout
              </Button>
            </>
          ) : (
            <NewLayoutForm
              id="layout-new"
              className="min-w-0 flex-1"
              onSave={(name, inputs, networks) => {
                onSave(name, inputs, networks);
                setNaming(false);
              }}
              onCancel={() => setNaming(false)}
            />
          )}
        </div>
        <div
          role="separator"
          aria-orientation="vertical"
          aria-label="Resize the layout editor"
          onPointerDown={drag}
          className="absolute top-0 left-0 h-full w-2 cursor-col-resize hover:bg-primary/20 active:bg-primary/30"
        />
        {help && <HelpDrawer title="The network language" pages={languageHelpPages} initialPath="chart-layouts.md" initialAnchor={help} onClose={() => setHelp(null)} />}
      </SheetContent>
    </Sheet>
  );
}

function SectionButton({ current, onClick, testId, children }: { current: boolean; onClick: () => void; testId: string; children: React.ReactNode }) {
  return (
    <button type="button" className={cn("rounded-md px-2 py-1.5 text-left", current ? "bg-muted font-medium" : "hover:bg-muted/60")} onClick={onClick} data-testid={testId}>
      {children}
    </button>
  );
}

/**
 * The draft as the view file's TOML. Typing applies the text as soon as it reads as a valid layout; until then the
 * error shows and the page keeps the last valid draft. Changes made in the form show here when you come back.
 */
function TextTab({
  view,
  onChange,
  network,
  broken,
}: {
  view: ChartView;
  onChange: (v: ChartView, text?: string) => void;
  network: Neurons | null;
  /** The file's own text and why it doesn't load, when it doesn't. */
  broken: { text: string; error: string } | null;
}) {
  const [text] = useState(() => broken?.text ?? serializeView(view));
  const [error, setError] = useState<string | null>(() => broken?.error ?? null);
  const editorRef = useRef<Parameters<OnMount>[0] | null>(null);
  const dark = useThemeMode() === "dark";

  // The network's names, for completions in selectors.
  useEffect(() => {
    setViewNames({ neurons: firstOf(network ?? [], () => true, COMPLETED_NAMES).map((n) => n.name), populations: populationsOf(network ?? []).map((p) => p.name) });
  }, [network]);

  // The error as a marker at the key it names (parseView names keys, not lines).
  const mark = (value: string, err: string | null) => {
    const model = editorRef.current?.getModel();
    if (!model) return;
    if (!err) return monaco.editor.setModelMarkers(model, "layout", []);
    const { path, message } = viewErrorPath(err, "the layout");
    const line = lineOfError(value, path, message) + 1;
    monaco.editor.setModelMarkers(model, "layout", [
      {
        severity: monaco.MarkerSeverity.Error,
        message: path ? `${path}: ${message}` : message,
        startLineNumber: line,
        startColumn: model.getLineFirstNonWhitespaceColumn(line) || 1,
        endLineNumber: line,
        endColumn: model.getLineMaxColumn(line),
      },
    ]);
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-2 p-4">
      <p className="text-xs text-muted-foreground">
        The layout as its file reads. Edits apply as soon as the text is a valid layout, and Save writes this text as it is, comments and all, until
        you change something in the form (which writes the layout afresh). Ctrl+Space suggests what fits where the cursor is; hovering a key
        explains it.
      </p>
      <div className="min-h-0 flex-1 overflow-hidden rounded-md border" data-testid="layout-text">
        <Editor
          language={VIEW_LANGUAGE_ID}
          theme={dark ? "vs-dark" : "vs"}
          defaultValue={text}
          onMount={(editor) => {
            editorRef.current = editor;
            if (error) mark(text, error);
          }}
          onChange={(value = "") => {
            try {
              onChange(parseView(value, "the layout"), value);
              setError(null);
              mark(value, null);
            } catch (err) {
              const message = err instanceof ViewError ? err.message : String(err);
              setError(message);
              mark(value, message);
            }
          }}
          options={{
            minimap: { enabled: false },
            fontSize: 12,
            wordWrap: "on",
            scrollBeyondLastLine: false,
            lineNumbers: "on",
            folding: true,
            fixedOverflowWidgets: true,
            quickSuggestions: { other: true, strings: true, comments: false },
          }}
        />
      </div>
      {error && (
        <p className="text-xs text-destructive" data-testid="layout-text-error">
          {error}
        </p>
      )}
    </div>
  );
}
