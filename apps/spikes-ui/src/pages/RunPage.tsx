import { Lod, type Neuron, type SensorInfo, type Trial } from "@spikes/client";
import { ChevronDown, ChevronUp, CircleHelp, Hammer, Info, Pencil, Maximize2, Pause, Play, RotateCcw, Save, SkipForward, SlidersHorizontal, Square, X } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { toast } from "sonner";
import {
  AxisLocation,
  Chart,
  ContinuousAxis,
  OrdinalAxis,
  RasterPlot,
  RasterPlotTooltipContent,
  ScatterPlot,
  ScatterPlotTooltipContent,
  Tooltip,
} from "stream-charts";
import { cn } from "@/lib/utils";
import { countText, fixedText, framesText, lagText, simTimeText, spikesText } from "../statFormat";
import { TimeStepChoice } from "@/components/TimeStepChoice";
import { Choice, Field, Heading, Notice, NumberField, Panel, Row, Stat, StateBadge, Toggle } from "@/components/kit";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Slider } from "@/components/ui/slider";
import { DocTip } from "../components/DocTip";
import { bytes, ClusterPanel } from "../components/ClusterPanel";
import { FireButton, useCanFire } from "../components/FireButton";
import { Inspector } from "../components/Inspector";
import { Modulators } from "../components/Modulators";
import { MomentsRow } from "../components/MomentsRow";
import { AutoSave } from "../components/AutoSave";
import { FailedRun } from "../components/FailedRun";
import { BodyView } from "../components/BodyView";
import { Network3D } from "../components/Network3D";
import { BENDS_UP_TO } from "../body";
import { ViewLegend } from "../components/ViewLegend";
import { ChartLegend } from "../components/ChartLegend";
import { NeuronMatchField } from "../components/NeuronMatchField";
import { FullWindowView, type StripItem } from "../components/FullWindowView";
import { WeightsPanel } from "../components/WeightsPanel";
import { NetworkSelect } from "../components/NetworkSelect";
import { ShardsField } from "../components/TextField";
import { buildNetwork, inputsChanged, inputsKey } from "../buildNetwork";
import { useConnection } from "../connection";
import { useWidth } from "../hooks/useWidth";
import { useRealtime } from "../realtime";
import { liveDetail } from "../components/inputs/SourceList";
import { ChartControls } from "../components/ChartControls";
import { setColors } from "../setColors";
import { simClock } from "../simClock";
import { useCadence, useChartSettings, useChartKey, useTimeDomain, ZOOM } from "../chartSettings";
import { connectLive, useLive } from "../live";
import { useBehavior } from "../useBehavior";
import { built, inputsSelected, runSettingsChanged, simTime, updateSettings, useProject, useSession, useSettings, useShards, wentOn } from "../store";
import { runNetworkShown, useViews, viewChanged, viewSetter } from "../views";
import { describeInputFile, firable, trialAt } from "../inputEdit";
import { emptyInputFile, isRealtime } from "../inputFile";
import { calledMachine, clusterSettings } from "../machines";
import { DEFAULT_MOMENTS, type MomentSettings, savedText, triggerFrom } from "../moments";
import { SAVE_EVERY_MIN } from "../project";
import { useChartColors, useThemeMode } from "../theme";
import {
  applyView,
  closeLayoutEditor,
  discardLayoutDraft,
  openLayoutEditor,
  saveView,
  setLayoutDraft,
  useActiveView,
  useLayoutDraft,
  useLayoutModified,
} from "../activeView";
import { LayoutEditor } from "../components/layout/LayoutEditor";
import { drawnStyles } from "../layoutGroups";
import { NewLayoutForm } from "../components/layout/NewLayoutForm";
import { activityRows, ALL_SERIES, type ChartSpec, COLOR_BY_CHOICES, type ColorBy, describeSelector, legendOf, MAX_NEURON_SIZE, MIN_NEURON_SIZE, selectorTest, rasterRows, rateGroups, selectNeurons, seriesStyles, styleOf } from "../chartView";
import { InputBands } from "../components/InputBands";
import { MembraneChart } from "../components/MembraneChart";
import { OverviewChart } from "../components/OverviewChart";
import type { Range } from "../overview";
import { COLORMAPS, DIVERGING, HeatmapChart } from "../components/HeatmapChart";
import { connectLearning, learningClasses, learningSeries, useLearning } from "../learning";
import { inputBands } from "../inputBands";
import { TOUCH_SENSOR, TouchInput } from "../touch";
import { ChartEditButton, ChartStack, type StackItem } from "../components/ChartStack";
import { HelpDrawer } from "../components/HelpDrawer";
import { languageHelpPages } from "../languageHelp";
import { PALETTE } from "../components/inputs/RateChart";

/** Simulated time without a spike before the page warns, ms. */
const QUIET_WARNING_MS = 1000;
const QUIET_TOAST = "no-spikes";

/** Speed on a log scale: slider value v means 2^v simulated seconds per wall second. */
const speedOf = (v: number) => 2 ** v;
/** Simulated time in a chart tooltip: spikes are sub-millisecond, so two decimals. */
const ms = (v: number) => `${v.toLocaleString(undefined, { minimumFractionDigits: 2, maximumFractionDigits: 2 })} ms`;
const speedLabel = (v: number) => (v >= 0 ? `×${speedOf(v)}` : `×1/${2 ** -v}`);

/** How many raster rows at most. */
const MAX_ROWS = 300;

/** About how much room the 3D view's color key takes under the full-window view, `width` px wide: its entries wrap. */
function keyHeight(entries: { name: string }[], width: number): number {
  let rows = 1;
  let x = 0;
  for (const { name } of entries) {
    // (A mark, the name in small text, and the gaps.)
    const w = 34 + 6.5 * name.length;
    if (x > 0 && x + w > width) [rows, x] = [rows + 1, 0];
    x += w;
  }
  return 8 + 20 * rows;
}

/** Room a legend on a chart's right takes (its host's width and the gap: see ChartStack). */
const RIGHT_LEGEND = 176 + 12;
type LegendShown = ReturnType<typeof legendOf>;

/** A rate chart the whole network's mean rate is (today's population rate). */
const wholeRate = (c: Extract<ChartSpec, { type: "rate" }>) => c.groupBy === "all" && !c.neurons && c.aggregate === "mean" && c.binMs === 0;

/** The raster's time windows, s. */
const WINDOWS = [1000, 5000, 20_000, 60_000, 100_000];

/** A rate chart's y axis label. */
const RATE_UNIT = { mean: "Hz per neuron", sum: "spikes/s", count: "cells" } as const;

/** A regular expression matching exactly these names. */
const exactly = (names: string[]) => new RegExp(`^(?:${names.map((n) => n.replace(/[.*+?^$|()[\]{}\\]/g, "\\$&")).join("|")})$`);

/** The 3D view's color modes, as the page names and explains them. */
const COLOR_LABELS: Record<ColorBy, string> = { none: "Type", style: "Layout", population: "Population", set: "Sets" };
const COLOR_TIPS: Record<ColorBy, string> = {
  none: "Excitatory and inhibitory neurons in their own colors",
  style: "The layout's color rules (the first that matches; others gray), with inhibitory neurons as rings",
  population: "A color per population, with inhibitory neurons as rings",
  set: "A color per set in the network file (a neuron in several has its smallest one's; those in none are gray), with inhibitory neurons as rings",
};
/** An entry of the 3D view's color key: a color (a ring for inhibitory neurons), and the neurons it stands for. */
interface KeyGroup {
  name: string;
  color: string;
  ring?: boolean;
  members: Set<number>;
}

/** Neurons no color rule matches: a gray that lets the colored groups stand out. */
const NEUTRAL_LIGHT = "#b4b8bd";
const NEUTRAL_DARK = "#5c6166";

/** A color per population, in the order populations first appear. */
function populationColors(neurons: Array<{ population: string; name: string }>): string[] {
  const order = new Map<string, number>();
  return neurons.map((n) => {
    const key = n.population || n.name;
    if (!order.has(key)) order.set(key, order.size);
    return PALETTE[order.get(key)! % PALETTE.length]!;
  });
}

/** The input file selector's "none". */
const NO_INPUTS = "\u0000none";

export function RunPage({ onInputs }: { onInputs: () => void }) {
  const colors = useChartColors();
  const { client } = useConnection();
  const session = useSession();
  const { id, network, state, collecting } = session;

  // Run settings belong to the project (saved in project.toml).
  const run = useProject((s) => s.project.run);
  // Inputs: the project's selected input file (edited on the Inputs page).
  const inputNames = useProject((s) => s.project.inputs);
  const inputsName = useProject((s) => s.project.selectedInputs);
  const inputs = useProject((s) => (s.project.selectedInputs === null ? null : (s.inputFiles[s.project.selectedInputs] ?? emptyInputFile())));
  const { seed } = run;
  const shards = useShards();
  const asFastAsPossible = run.speed === null;
  const [lastSpeedLog, setLastSpeedLog] = useState(0);
  const speedLog = run.speed ? Math.round(Math.log2(run.speed)) : lastSpeedLog;
  const setSpeedLog = (v: number) => {
    setLastSpeedLog(v);
    runSettingsChanged({ speed: speedOf(v) });
  };
  const setAsFastAsPossible = (on: boolean) => runSettingsChanged({ speed: on ? null : speedOf(speedLog) });
  const setAutoSlowdown = (on: boolean) => runSettingsChanged({ autoSlowdown: on });
  const [lastSaveEvery, setLastSaveEvery] = useState(SAVE_EVERY_MIN);
  const [durationText, setDurationText] = useState(run.durationS === null ? "" : String(run.durationS));
  useEffect(() => setDurationText(run.durationS === null ? "" : String(run.durationS)), [run.durationS]);
  /** Which neurons the raster shows (when no region is selected): names starting with some text, or matching a
   *  regular expression. */
  // What the page shows, kept in the store (see `useViews`), so it's as it was after leaving the page and coming back.
  const { filter, region, picked, show3d, colorBy, connections, shape, neuronSize, bending, muscles, windowMs, wholeRun, lockstep, record, panelCollapsed } = useViews((s) => s.run);
  // The chart layout: the project's view for this network and input file (or the default), its settings applied once.
  const active = useActiveView();
  useEffect(() => applyView(active), [active]);
  const { view } = active;
  const layoutModified = useLayoutModified(active);
  const editor = useLayoutDraft();
  // A draft made from another layout (the input file changed, say) is dropped.
  useEffect(() => {
    if (editor.draft && editor.of !== active.key) useLayoutDraft.setState({ draft: null, text: null, of: null });
  }, [editor.draft, editor.of, active.key]);
  const folder = useProject((s) => s.folder);
  const dark = useThemeMode() === "dark";
  /** Neurons selected in the 3D view: the raster's rows, instead of the name filter. */
  const setRegion = viewSetter("run", "region");
  const setPicked = viewSetter("run", "picked");
  const setShow3d = viewSetter("run", "show3d");
  const setColorBy = viewSetter("run", "colorBy");
  const setConnections = viewSetter("run", "connections");
  const setShape = viewSetter("run", "shape");
  const setBending = viewSetter("run", "bending");
  const setMuscles = viewSetter("run", "muscles");
  const setNeuronSize = viewSetter("run", "neuronSize");
  /** The 3D view filling the whole window, with the run's main numbers at its top. */
  const [full3d, setFull3d] = useState(false);
  const tooltips = useSettings((s) => s.tooltips);
  const setWindowMs = viewSetter("run", "windowMs");
  const timeDomain = useTimeDomain(windowMs);
  const chartKey = useChartKey(windowMs);
  const [error, setError] = useState<string | null>(null);
  /** The last save (see the Recordings page's saved runs). */
  const [savedNote, setSavedNote] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  /** The help drawer, at the Chart layouts page. */
  const [layoutHelp, setLayoutHelp] = useState(false);
  /** Save layout with no view file yet: the new layout's name, being typed (null: not asking). */
  const [layoutName, setLayoutName] = useState<string | null>(null);
  /** Building (and giving the run its inputs): nothing else may start meanwhile. */
  const [building, setBuilding] = useState(false);
  /** The node agents the network was last built on (empty: the engine alone). */
  const builtNodes = useSession((s) => s.builtNodes);
  const setLockstep = viewSetter("run", "lockstep");
  /** Record the next run (to the engine's recordings folder; see the Recordings page). */
  const setRecord = viewSetter("run", "record");
  const replay = session.replayEndMs !== null;
  const realtime = useRealtime((s) => s.statuses);
  const [seekMs, setSeekMs] = useState(0);
  const [seeking, setSeeking] = useState(false);
  // The seek slider shows where the replay is, except while it's being dragged.
  useEffect(() => {
    if (!seeking) setSeekMs(session.simMs);
  }, [session.simMs, seeking]);
  /** The input file the current network was built with (it's given to the run at Build). */
  const builtInputs = useSession((s) => s.builtInputs);
  const newInputs = network !== null && inputsChanged(builtInputs, inputsName, inputs);
  const builtTimeStepMs = useSession((s) => s.builtTimeStepMs);
  const newTimeStep = network !== null && builtTimeStepMs !== undefined && builtTimeStepMs !== run.timeStepMs;
  const needsRebuild = newInputs || newTimeStep;
  const canFire = useCanFire(inputsName, inputs);
  const [rasterRef, width] = useWidth();
  // Connected sensors (from this page, the Inputs page or any other client), refreshed every second.
  const [allSensors, setSensors] = useState<SensorInfo[]>([]);
  // (The one for touches is the page's own.)
  const sensors = useMemo(() => allSensors.filter((x) => x.name !== TOUCH_SENSOR), [allSensors]);
  useEffect(() => {
    if (!client || id === null || !network) return setSensors([]);
    let live = true;
    const poll = () =>
      client
        .listSensors(id)
        .then((list) => live && setSensors(list))
        .catch(() => {});
    void poll();
    const timer = setInterval(poll, 1000);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [client, id, network]);
  // Which sensors sent data since the last refresh.
  const lastSamples = useRef(new Map<number, number>());
  const sensorActive = useMemo(() => {
    const active = new Set<number>();
    for (const x of sensors) {
      const before = lastSamples.current.get(x.id);
      if (before !== undefined && x.samples > before) active.add(x.id);
      lastSamples.current.set(x.id, x.samples);
    }
    return active;
  }, [sensors]);

  // Each raster chart's rows: its own neurons, or (without) the region picked in the 3D view, else the filter's. An
  // invalid regular expression matches nothing (the field says why). The raster's stream carries all of them.
  const rasterCharts = useMemo(
    () => view.charts.flatMap((chart, index) => (chart.type === "raster" ? [{ chart, index }] : [])),
    [view],
  );
  const rasterRowsOf = useMemo(() => {
    if (!network) return rasterCharts.map((): Neuron[] => []);
    const { neurons } = network;
    return rasterCharts.map(({ chart }) =>
      region && !chart.neurons
        ? region
            .slice(0, chart.maxRows)
            .map((i) => neurons.at(i))
            .filter((n) => n !== undefined)
        : rasterRows(neurons, chart, filter),
    );
  }, [network, filter, region, rasterCharts]);
  const selection = useMemo(() => {
    const seen = new Set<number>();
    return rasterRowsOf.flat().filter((n) => !seen.has(n.index) && (seen.add(n.index), true));
  }, [rasterRowsOf]);
  // A new network (rebuild, or connections changed): forget selections that may not fit it.
  // (Coming back to the page with the same network keeps them.)
  useEffect(() => runNetworkShown(network), [network]);

  // The session's live view (it lives in a store, so its data outlives this page): one per session and build.
  const build = useSession((s) => s.build);
  // The run's trials (from its input file's [trials]; as recorded, for a replay).
  const [trials, setTrials] = useState<Trial[]>([]);
  useEffect(() => {
    if (!client || id === null || !network) return setTrials([]);
    let live = true;
    client
      .getTrials(id)
      .then((t) => live && setTrials(t))
      .catch(() => live && setTrials([]));
    return () => {
      live = false;
    };
  }, [client, id, build, network === null]); // eslint-disable-line react-hooks/exhaustive-deps
  const built_ = network !== null;
  useEffect(() => {
    if (client && id !== null && built_) connectLive(client, id, build, useSession.getState().network!.neurons.length);
    else useLive.getState().disconnect();
  }, [client, id, build, built_]);
  const live = useLive((s) => s.view);
  const liveError = useLive((s) => s.error);
  useEffect(() => void (liveError && setError(liveError)), [liveError]);
  // The raster shows the selection; what it showed of neurons still selected stays.
  useEffect(() => {
    live?.select(selection).catch((e: Error) => setError(e.message));
  }, [live, selection]);
  const raster = useBehavior(live?.raster);
  // The layout's rate charts: groups binned from the whole-network stream; a whole-network mean (the default chart)
  // uses the stream's own rate, which works at every level of detail.
  const rateSpecs = useMemo(
    () =>
      network
        ? view.charts.flatMap((chart, index) =>
            chart.type === "rate" && !wholeRate(chart) ? [{ key: `rate-${index}`, groups: rateGroups(network.neurons, chart), aggregate: chart.aggregate, binMs: chart.binMs }] : [],
          )
        : [],
    [network, view],
  );
  // The layout's activity heatmaps: a row per few cells, the spikes themselves, which the plot bins.
  const activitySpecs = useMemo(
    () =>
      network
        ? view.charts.flatMap((chart, index) =>
            chart.type === "activity" ? [{ key: `activity-${index}`, groups: activityRows(network.neurons, chart), aggregate: "mean" as const, binMs: chart.binMs, raw: true }] : [],
          )
        : [],
    [network, view],
  );
  // The layout's synchrony charts: each group's χ, from the same stream.
  const synchronySpecs = useMemo(
    () =>
      network
        ? view.charts.flatMap((chart, index) =>
            chart.type === "synchrony"
              ? [
                  {
                    key: `synchrony-${index}`,
                    groups: rateGroups(network.neurons, chart),
                    aggregate: "mean" as const,
                    binMs: chart.binMs,
                    synchrony: { binMs: chart.binMs, windowMs: chart.windowMs, stepMs: chart.stepMs, sample: chart.sample },
                  },
                ]
              : [],
          )
        : [],
    [network, view],
  );
  useEffect(() => live?.setRates([...rateSpecs, ...activitySpecs, ...synchronySpecs]), [live, rateSpecs, activitySpecs, synchronySpecs]);
  // The layout's learning charts: their own stream of the weights that change (only when there are any, and the network
  // lists its synapses, so each one's cells are known).
  const learningSpecs = useMemo(
    () =>
      network && network.synapses.length === network.synapseCount && network.synapseCount > 0
        ? view.charts.flatMap((chart, index) =>
            chart.type === "learning"
              ? [{ key: `learning-${index}`, classes: learningClasses(network.neurons, network.synapses, chart), show: chart.show, binMs: chart.binMs, relative: chart.relative }]
              : [],
          )
        : [],
    [network, view],
  );
  const wantsLearning = learningSpecs.length > 0;
  useEffect(() => {
    if (client && id !== null && built_ && wantsLearning) connectLearning(client, id, build, useSession.getState().network!);
  }, [client, id, build, built_, wantsLearning]);
  const learning = useLearning((s) => s.view);
  useEffect(() => learning?.setCharts(learningSpecs), [learning, learningSpecs]);
  const learningSources = useBehavior(learning?.sources);
  const rateSources = useBehavior(live?.rates);
  // The layout's membrane charts: their neurons' traces.
  const membraneSpecs = useMemo(
    () => (network ? view.charts.flatMap((chart, index) => (chart.type === "membrane" ? [{ key: `membrane-${index}`, neurons: selectNeurons(network.neurons, chart.neurons) }] : [])) : []),
    [network, view],
  );
  useEffect(() => {
    live?.setMembranes(membraneSpecs).catch((e: Error) => setError(e.message));
  }, [live, membraneSpecs]);
  const membraneSources = useBehavior(live?.membranes);
  // The 3D view's colors: by type (excitatory or inhibitory), or by the layout's color rules (the first matching
  // rule; neurons no rule matches in a neutral gray), population or the network's sets (see setColors.ts). Then inhibitory neurons are rings, so the type
  // still shows. The key under the view names each color's neurons; hovering an entry picks them out.
  const styles = useMemo(() => drawnStyles({ styles: view.styles, groups: view.groups }), [view.styles, view.groups]);
  /** Whether there's something to color by. */
  const canColorBy = (by: ColorBy) => (by === "style" ? styles.length > 0 : by === "set" ? !!network?.sets.length : true);
  const colorMode: ColorBy = canColorBy(colorBy) ? colorBy : "none";
  const colorKey = useMemo(() => {
    const none = { neuronColors: null as string[] | null, groups: [] as KeyGroup[] };
    if (!network || colorMode === "none") return none;
    // (Those that the 3D view shows: of a big network, some of each population.)
    const neurons = network.listed;
    const neutral = dark ? NEUTRAL_DARK : NEUTRAL_LIGHT;
    const groups: KeyGroup[] = [];
    let neuronColors: string[];
    if (colorMode === "style") {
      // Each neuron's rule: the first that matches it.
      const tests = styles.map((r) => selectorTest(r.select));
      const ruleOf = neurons.map((n) => tests.findIndex((t) => t(n.name)));
      neuronColors = neurons.map((_, i) => {
        const rule = styles[ruleOf[i]!];
        return (rule && ((dark && rule.darkColor) || rule.color)) || neutral;
      });
      // A rule is named by the series it colors (e.g. a rate group "A"), else by its selector.
      const series = rateSpecs.flatMap((r) => r.groups.names);
      const layoutGroups = (view.groups ?? []).filter((g) => g.color);
      styles.forEach((rule, k) => {
        const first = ruleOf.indexOf(k);
        if (first < 0) return;
        const members = new Set(neurons.flatMap((n, i) => (ruleOf[i] === k ? [n.index] : [])));
        // (The groups' rules follow the color rules, in order: see drawnStyles.)
        const group = layoutGroups[k - view.styles.length];
        const named = group ? [group.name] : series.filter((n) => tests[k]!(n));
        const name = named.length ? [...new Set(named)].join(", ") : describeSelector(rule.select);
        groups.push({ name: groups.some((g) => g.name === name) ? `${name} (${k + 1})` : name, color: neuronColors[first]!, members });
      });
      const unmatched = new Set(neurons.flatMap((n, i) => (ruleOf[i]! < 0 ? [n.index] : [])));
      if (unmatched.size) groups.push({ name: "no color rule", color: neutral, members: unmatched });
    } else if (colorMode === "set") {
      const by = setColors(network, neutral);
      neuronColors = by.colors;
      groups.push(...by.sets);
      if (by.rest.size) groups.push({ name: "in no set", color: neutral, members: by.rest });
    } else {
      neuronColors = populationColors(neurons);
      const byPopulation = new Map<string, KeyGroup>();
      neurons.forEach((n, i) => {
        const key = n.population || n.name;
        let g = byPopulation.get(key);
        if (!g) byPopulation.set(key, (g = { name: key, color: neuronColors[i]!, members: new Set() }));
        g.members.add(n.index);
      });
      groups.push(...[...byPopulation.values()].slice(0, 24));
    }
    const kind = (inhibitory: boolean) => new Set(neurons.flatMap((n) => (n.inhibitory === inhibitory ? [n.index] : [])));
    // (A set or population may have the same name.)
    const kindName = (name: string) => (groups.some((g) => g.name === name) ? `${name} neurons` : name);
    groups.push({ name: kindName("excitatory"), color: "var(--muted-foreground)", members: kind(false) });
    groups.push({ name: kindName("inhibitory"), color: "var(--muted-foreground)", ring: true, members: kind(true) });
    return { neuronColors, groups };
  }, [network, colorMode, styles, view.styles.length, view.groups, dark, rateSpecs]);
  const neuronColors = colorKey.neuronColors;
  const [keyHover, setKeyHover] = useState<string | null>(null);
  // The charts' legends are drawn (by stream-charts, inside each chart) into elements under the charts: these, by
  // chart. Their setters are kept, one per chart, so React doesn't detach and reattach them on every render.
  const [legendHosts, setLegendHosts] = useState<Record<string, HTMLElement | null>>({});
  const legendSetters = useRef(new Map<string, (element: HTMLElement | null) => void>());
  const legendHostFor = (key: string) => {
    let set = legendSetters.current.get(key);
    if (!set) {
      set = (element) => setLegendHosts((h) => (h[key] === element ? h : { ...h, [key]: element }));
      legendSetters.current.set(key, set);
    }
    return set;
  };
  const emphasis = useMemo(() => colorKey.groups.find((g) => g.name === keyHover)?.members ?? null, [colorKey, keyHover]);
  // The inputs' on-times, for the charts that shade them (sampling signal formulas takes a while: once per file).
  const wantsBands = view.charts.some((c) => c.bands);
  const rawBands = useMemo(
    () => (wantsBands && inputs ? inputBands(inputs, trials.length ? trials : null, run.durationS === null ? 3_600_000 : run.durationS * 1000, seed) : []),
    [wantsBands, inputs, trials, run.durationS, seed],
  );
  // A band takes the color of the first color rule matching its source's name (e.g. `prefix = "cue-"`), else gray.
  const bands = useMemo(
    () => rawBands.map((b) => ({ ...b, ...(b.color ? {} : { color: styleOf(styles, b.label, dark).color }) })),
    [rawBands, styles, dark],
  );
  const stats = useBehavior(live?.stats);
  /** The timing panel's figures: five times a second, so they can be read. */
  const shown = useBehavior(live?.stats, 200);
  useEffect(() => {
    if (stats) simTime(stats.simMs);
  }, [stats]);
  const { bufferMs, updateMs } = useChartSettings();
  const { cadence } = useCadence();
  // The 3D view's tooltip asks for a neuron's state (a replay's neurons have none).
  const queryState = useMemo(
    () => (client && id !== null && !replay ? (neuron: number) => client.queryNeuron(id, neuron) : undefined),
    [client, id, replay],
  );

  const act = (f: () => Promise<unknown>) => async () => {
    setError(null);
    try {
      await f();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };
  const speed = asFastAsPossible ? null : speedOf(speedLog);

  // After a failure: from the run's last save, on the machines that still answer.
  const goOn = act(async () => {
    setBuilding(true);
    try {
      const { nodes, ...divided } = clusterSettings(useSettings.getState(), shards);
      const { fromMs, without, newRecording } = await client!.goOn(id!, { shards, nodes, ...divided });
      const gone = new Set(without.map((x) => x.node));
      wentOn(await client!.getNetwork(id!), nodes.filter((node) => !gone.has(node)));
      const notes = [
        ...without.map((x) => `Without ${calledMachine(x.node)}: ${x.why}.`),
        ...(newRecording === null ? [] : [`With a new recording: ${newRecording}.`]),
      ];
      toast.info(`The run goes on from ${(fromMs / 1000).toFixed(1)} s`, { description: notes.join(" ") || undefined, duration: notes.length ? 15_000 : 5_000 });
    } finally {
      setBuilding(false);
    }
  });

  const running = state === "running" || state === "paused";
  const moments = run.moments ?? DEFAULT_MOMENTS;
  // During a run a change applies at once, or rather when a number has been typed.
  const applying = useRef<ReturnType<typeof setTimeout>>(undefined);
  const setMoments = (settings: MomentSettings) => {
    runSettingsChanged({ moments: settings });
    clearTimeout(applying.current);
    if (running) applying.current = setTimeout(act(() => client!.setTrigger(id!, triggerFrom(settings))), settings.on === moments.on ? 700 : 0);
  };
  const applyingSaves = useRef<ReturnType<typeof setTimeout>>(undefined);
  const setSaveEvery = (minutes: number | null) => {
    setLastSaveEvery(minutes ?? run.saveEveryMin ?? lastSaveEvery);
    runSettingsChanged({ saveEveryMin: minutes });
    clearTimeout(applyingSaves.current);
    const typing = (minutes === null) === (run.saveEveryMin === null);
    if (running) applyingSaves.current = setTimeout(act(() => client!.setAutoSave(id!, minutes)), typing ? 700 : 0);
  };
  // No spikes for a (simulated) second: a toast, once per silent stretch, gone when spikes return, the run stops or
  // the page is left. Measured in simulated time, so a slow run waits proportionally longer in wall time.
  const silent = running && stats !== null && stats.quietMs >= QUIET_WARNING_MS;
  useEffect(() => {
    if (!silent) return;
    toast.warning("No spikes in the last second", {
      id: QUIET_TOAST,
      description:
        "Most networks need input: fire a pulse source, or add a Poisson source on the Inputs page (e.g. for neurons starting with input-) and build again.",
      duration: Infinity,
    });
    return () => void toast.dismiss(QUIET_TOAST);
  }, [silent]);

  /** The body that the 3D view bends with, if there is one: with the layout's muscles, or the network's own. */
  const body3d = (() => {
    const c = view.charts.find((x) => x.type === "network3d");
    if (c?.type !== "network3d" || !network || network.listed.length > BENDS_UP_TO) return null;
    return c.body?.back || network.body ? (c.body ?? { bend: 1 }) : null;
  })();
  // Touching the body with the mouse, if any neurons feel it: on until it's switched off (not kept in the layout).
  const [touchOn, setTouchOn] = useState(false);
  const canTouch = !replay && !!body3d && !!network?.body?.touch.length;
  const touchable = canTouch && touchOn && !asFastAsPossible;
  const touchInput = useRef<TouchInput | null>(null);
  useEffect(() => {
    if (!touchable || !client || id === null || !network) return;
    const input = new TouchInput(client, id, network, setError);
    touchInput.current = input;
    return () => {
      touchInput.current = null;
      input.close();
    };
  }, [touchable, client, id, network]);

  // (Every hook is above this: the page renders without a session first when one is picked from the Run page.)
  if (id === null) {
    return <Notice>Open or write a network on the Network page and apply it first.</Notice>;
  }
  // The raster's rows: its data source's series (the selection, once the source follows it); each raster chart shows
  // its own of them.
  const rows = raster?.seriesList().map((s) => s.name) ?? [];
  const streamed = new Set(rows);
  const chartRows = rasterRowsOf.map((list) => list.map((n) => n.name).filter((name) => streamed.has(name)));
  // Room for the longest row name (≈ 7 px a character at the axis font), so the charts line up; none when the names
  // are hidden (over 100 rows: filter the rows, or use the tooltip).
  // (An activity chart's row names show up to 60 rows.)
  const named = [...chartRows.flatMap((list) => (list.length <= 100 ? list : [])), ...activitySpecs.flatMap((a) => (a.groups.names.length <= 60 ? a.groups.names : []))];
  const labelWidth = named.length ? 24 + 7 * Math.max(4, ...named.map((n) => n.length)) : 48;
  // The series' styles: the layout's rules, else the page's color.
  const rateNames = (index: number, chart: Extract<ChartSpec, { type: "rate" }>) =>
    wholeRate(chart) ? [ALL_SERIES] : (rateSpecs.find((r) => r.key === `rate-${index}`)?.groups.names ?? []);
  const learningNames = (index: number) => {
    const spec = learningSpecs.find((r) => r.key === `learning-${index}`);
    return spec ? learningSeries(spec.classes, spec.show) : [];
  };
  const synchronyNames = (index: number) => synchronySpecs.find((r) => r.key === `synchrony-${index}`)?.groups.names ?? [];
  const allNames = [...rows, ALL_SERIES, ...view.charts.flatMap((c, i) => (c.type === "rate" ? rateNames(i, c) : c.type === "synchrony" ? synchronyNames(i) : c.type === "learning" && c.show !== "matrix" ? learningNames(i) : [])), ...membraneSpecs.flatMap((m) => m.neurons.map((n) => n.name))];
  const lineStyles = seriesStyles(allNames, styles, dark, { color: colors.series, highlight: colors.highlight });
  /** The styles with a chart's own groups' colors in, which only its lines have. */
  const stylesIn = (chart: ChartSpec): typeof lineStyles => {
    const own = chart.type === "rate" || chart.type === "synchrony" ? chart.groups.filter((g) => !g.shared && g.color) : [];
    if (own.length === 0) return lineStyles;
    const out = new Map(lineStyles);
    for (const g of own) {
      const color = (dark && g.darkColor) || g.color!;
      const base = out.get(g.name);
      if (base) out.set(g.name, { ...base, color, highlightColor: color });
    }
    return out;
  };
  const seriesOf = (names: string[], styled = lineStyles) => names.map((name) => ({ name, color: styled.get(name)?.color ?? colors.series, width: styled.get(name)?.lineWidth }));

  const pulses = firable(inputs);
  // Realtime sources on in the file: what the run will try to stream.
  const wantsRealtime = (inputs?.sources ?? []).filter((x) => x.enabled && isRealtime(x));
  const streaming = realtime.filter((x) => x.state === "streaming").length;

  // The run's numbers, for the stats panel and the full-window view's strip.
  const simMs = shown?.simMs ?? session.simMs;
  const speedNow = (run.autoSlowdown ? shown?.meanSpeed : shown?.speed) ?? 0;
  const speedText = speedNow === 0 ? "—" : Number.isFinite(speedNow) ? `×${speedNow.toPrecision(3)}` : "max";
  // Auto slowdown has slowed the run below its setting (some slack for rounding).
  const slowed = run.autoSlowdown && running && speed !== null && speedNow > 0 && speedNow < speed * 0.98;
  const lagMs = shown?.lagMs ?? 0;
  const detailText = shown ? (["exact", "counts", "cells"][shown.lod] ?? "?") : "—";
  /** The input file the run uses: the one the network was built with, else (a session opened as it was) the one selected. */
  const runInputs: string | null = (() => {
    if (builtInputs === null) return inputsName;
    try {
      return (JSON.parse(builtInputs) as [string | null, unknown])[0];
    } catch {
      return inputsName;
    }
  })();
  const stripItems: StripItem[] = [
    { label: "Input", value: runInputs === null ? "none" : runInputs.replace(/\.inputs\.toml$/, ""), warn: newInputs, testId: "strip-input" },
    // The figures as the timing panel has them: fixed widths (statFormat.ts), so the strip doesn't move.
    { label: "Simulated", value: simTimeText(simMs), testId: "strip-sim-time" },
    ...(trials.length > 0 ? [{ label: "Trial", value: trialAt(trials, simMs) }] : []),
    { label: "Speed", value: fixedText(speedText, 8), warn: slowed },
    { label: "Behind", value: lagText(lagMs), warn: lagMs > 20 },
    { label: "Frames", value: framesText(shown?.framesPerS ?? 0) },
    { label: "Spikes", value: spikesText(shown?.spikesPerS ?? 0) },
    { label: "Detail", value: fixedText(detailText, 6), warn: !!shown && shown.lod !== Lod.Exact },
    { label: "Dropped frames", value: countText(shown?.droppedFrames ?? 0), warn: (shown?.droppedFrames ?? 0) > 0 },
    { label: "Dropped events", value: countText(shown?.droppedEvents ?? 0), warn: (shown?.droppedEvents ?? 0) > 0 },
  ];
  const tooltipsToggle = (label: string) => (
    <Toggle
      label={label}
      checked={tooltips}
      onChange={(on) => updateSettings({ tooltips: on })}
      testId="show-tooltips"
      title="Show the name, position and state of the neuron under the pointer"
    />
  );
  /** How large the 3D view draws the neurons: by half powers of 2. */
  const sizeSlider = (testId: string) => (
    <div className="flex items-center gap-1.5 text-sm" title={`Neurons ${Number(neuronSize.toFixed(2))} times their usual size`} data-testid={testId}>
      <span className="text-muted-foreground">Size</span>
      <Slider
        className="w-20"
        min={Math.log2(MIN_NEURON_SIZE)}
        max={Math.log2(MAX_NEURON_SIZE)}
        step={0.5}
        value={[Math.log2(neuronSize)]}
        aria-label="Size of the neurons"
        onValueChange={([v]) => setNeuronSize(Number((2 ** v!).toFixed(2)))}
      />
    </div>
  );
  const connectionsToggle = (testId: string) => (
    <Toggle label="Connections" checked={connections} onChange={setConnections} testId={testId} title="Draw a line for each connection (a hovered neuron's are drawn either way)" />
  );
  const shapeToggle = (testId: string) =>
    network?.shape && <Toggle label="Shape" checked={shape} onChange={setShape} testId={testId} title="Draw the shape that the network is inside of" />;
  const touch = touchable
    ? {
        press: (neurons: number[]) => touchInput.current?.press(neurons),
        release: () => touchInput.current?.release(speed ?? 1),
        ...(state === "running" ? {} : { note: state === "paused" ? "Resume the run to touch the body" : "Start a run to touch the body" }),
      }
    : null;
  const bodyToggles = (testId: string) =>
    body3d && (
      <>
        <Toggle label="Bend" checked={bending} onChange={setBending} testId={testId} title="Bend the network with its body, as the muscles pull" />
        <Toggle label="Muscles" checked={muscles} onChange={setMuscles} testId={testId.replace("bending", "muscles")} title="Draw the body's muscles: blue along the back, red along the belly, stronger the harder they pull" />
        {canTouch && (
          <Toggle
            label="Touch"
            checked={touchOn && !asFastAsPossible}
            onChange={setTouchOn}
            disabled={asFastAsPossible}
            testId={testId.replace("bending", "touch")}
            title={asFastAsPossible ? "A run as fast as possible can't be touched: set a speed" : "Touch the body with the mouse: the neurons that feel the place get input for as long as you hold it. Drag beside the body to turn the view"}
          />
        )}
      </>
    );
  /** The 3D view's Color choice (in its panel's header, and in the full-window view's strip). */
  const colorChoice = (testId: string) => (
    <div className="flex items-center gap-1.5 text-sm" title={COLOR_TIPS[colorMode]}>
      <span className="text-muted-foreground">Color</span>
      <Select value={colorMode} onValueChange={(v) => setColorBy(v as ColorBy)}>
        <SelectTrigger size="sm" className="w-32" aria-label="Color the neurons by" data-testid={testId}>
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {COLOR_BY_CHOICES.map((c) => (
            <SelectItem key={c} value={c} disabled={!canColorBy(c)} title={COLOR_TIPS[c]}>
              {COLOR_LABELS[c]}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </div>
  );
  /** The key to the 3D view's colors (when they aren't by type): hovering an entry picks out its neurons. */
  const colorKeyLegend = (testId: string) =>
    colorMode !== "none" && (
      <div data-testid={testId}>
        <ViewLegend items={colorKey.groups} hovered={keyHover} onHover={setKeyHover} />
      </div>
    );
  /** The 3D view at a size: in the Network panel, or filling the window (one or the other, never both at once; they
   *  share the camera, through `viewKey`). */
  const view3d = (w: number, h: number) =>
    network &&
    live && (
      <Network3D
        network={network}
        frames={live.frames}
        width={w}
        height={h}
        selected={picked.map((n) => n.index)}
        sensors={sensors}
        onPick={(i) => {
          const neuron = network.neurons.at(i);
          if (neuron) setPicked([neuron]);
        }}
        onRegion={setRegion}
        queryState={queryState}
        tooltips={tooltips}
        colors={neuronColors}
        inhibitoryRings={colorMode !== "none"}
        emphasis={emphasis}
        connections={connections}
        shape={shape}
        neuronSize={neuronSize}
        body={body3d}
        bending={bending}
        showMuscles={muscles}
        touch={touch}
        viewKey="run"
      />
    );

  /** A raster chart: its rows (those streamed), and the chart. */
  const rasterChart = (chart: Extract<ChartSpec, { type: "raster" }>, index: number, names: string[], first: boolean) => {
    // Row names are readable up to ~40 rows; beyond that they're hidden (filter the rows, or use the tooltip).
    const showNames = names.length <= 100;
    const rowHeight = names.length <= 40 ? 14 : showNames ? 12 : 3;
    const height = chart.height ?? Math.max(200, 60 + names.length * rowHeight);
    return (
      <div className="relative" data-testid={first ? "raster" : undefined} data-time-domain={timeDomain.join(",")}>
        {chart.bands && raster && names.length > 0 && <InputBands bands={bands} timeDomain={timeDomain} width={width} height={height} margin={{ left: labelWidth, right: 20, top: 30, bottom: 48 }} />}
        {raster && names.length > 0 && (
          <Chart
            key={chartKey}
            chartId={100 + index}
            width={width}
            height={height}
            dataSource={raster}
            color={colors.color}
            backgroundColor={colors.backgroundColor}
            seriesStyles={lineStyles}
            {...(names.length < rows.length ? { seriesFilter: exactly(names) } : {})}
            windowingTime={bufferMs}
            clock={simClock}
            dataUpdatePeriod={updateMs}
            margin={{ left: labelWidth, right: 20, bottom: 48 }}
          >
            <ContinuousAxis axisId="x-axis-1" location={AxisLocation.Bottom} domain={timeDomain} label="t (ms)" />
            <OrdinalAxis
              axisId="y-axis-1"
              location={AxisLocation.Left}
              categories={names}
              label={showNames ? "" : `${names.length} neurons`}
              font={showNames ? (rowHeight < 14 ? { size: 9 } : undefined) : { color: "transparent" }}
            />
            <RasterPlot spikeMargin={rowHeight >= 10 ? 1 : 0} withCadence={cadence} {...ZOOM} />
            {/* Hovering a spike: its neuron and time, and that neuron's spike count and mean interval (the library's content). */}
            <Tooltip visible style={{ ...colors.tooltip, backgroundOpacity: 0.9 }}>
              {/* A spike's value is its amplitude: the neuron's spike potential. */}
              <RasterPlotTooltipContent xFormatter={ms} yFormatter={(v) => `${v.toLocaleString(undefined, { maximumFractionDigits: 3 })} mV`} intervalFormatter={ms} />
            </Tooltip>
          </Chart>
        )}
      </div>
    );
  };

  /** A rate chart: the whole network's mean (the stream's own rate), or the layout's groups. */
  const rateChart = (chart: Extract<ChartSpec, { type: "rate" }>, index: number, first: boolean, legend: LegendShown) => {
    // (A legend on the right takes room from the chart.)
    const w = legend.show && legend.position === "right" ? width - RIGHT_LEGEND : width;
    const source = wholeRate(chart) ? live?.rate : rateSources?.get(`rate-${index}`);
    const unit = RATE_UNIT[chart.aggregate];
    const height = chart.height ?? 180;
    return (
      <div className="relative" data-testid={first ? "rate" : undefined} data-time-domain={timeDomain.join(",")}>
        {chart.bands && source && <InputBands bands={bands} timeDomain={timeDomain} width={w} height={height} margin={{ left: labelWidth, right: 20, top: 30, bottom: 48 }} />}
        {source && (
          <Chart
            key={chartKey}
            chartId={200 + index}
            width={w}
            height={height}
            dataSource={source}
            color={colors.color}
            backgroundColor={colors.backgroundColor}
            seriesStyles={stylesIn(chart)}
            windowingTime={bufferMs}
            clock={simClock}
            dataUpdatePeriod={16}
            margin={{ left: labelWidth, right: 20, bottom: 48 }}
          >
            <ContinuousAxis axisId="x-axis-1" location={AxisLocation.Bottom} domain={timeDomain} label="t (ms)" />
            <ContinuousAxis
              axisId="y-axis-1"
              location={AxisLocation.Left}
              domain={[chart.y.min, chart.y.max]}
              label={chart.aggregate === "mean" ? "Hz" : unit}
              autoScale={chart.y.auto}
              autoScaleMin={chart.y.min}
            />
            <ScatterPlot withCadence={cadence} {...ZOOM} />
            <ChartLegend host={legend.show ? (legendHosts[`rate-${index}`] ?? null) : null} colors={colors} layout={legend.layout} position={legend.show ? legend.position : "below"} seriesNames={rateNames(index, chart)} />
            <Tooltip visible style={{ ...colors.tooltip, backgroundOpacity: 0.9 }}>
              <ScatterPlotTooltipContent
                xLabel="t (ms)"
                yLabel={unit}
                xValueFormatter={ms}
                xChangeFormatter={(a, b) => ms(b - a)}
                yValueFormatter={(v) => v.toFixed(2)}
                yChangeFormatter={(a, b) => `${b - a >= 0 ? "+" : ""}${(b - a).toFixed(2)}`}
              />
            </Tooltip>
          </Chart>
        )}
      </div>
    );
  };

  /** A synchrony chart: each group's χ over a sliding window, from 0 (independent) to 1 (lockstep). */
  const synchronyChart = (index: number, height: number, legend: LegendShown, bandsOn: boolean) => {
    const w = legend.show && legend.position === "right" ? width - RIGHT_LEGEND : width;
    const source = rateSources?.get(`synchrony-${index}`);
    return (
      <div className="relative" data-testid="synchrony" data-time-domain={timeDomain.join(",")}>
        {bandsOn && source && <InputBands bands={bands} timeDomain={timeDomain} width={w} height={height} margin={{ left: labelWidth, right: 20, top: 30, bottom: 48 }} />}
        {source && (
          <Chart
            key={chartKey}
            chartId={400 + index}
            width={w}
            height={height}
            dataSource={source}
            color={colors.color}
            backgroundColor={colors.backgroundColor}
            seriesStyles={stylesIn(view.charts[index]!)}
            windowingTime={bufferMs}
            clock={simClock}
            dataUpdatePeriod={16}
            margin={{ left: labelWidth, right: 20, bottom: 48 }}
          >
            <ContinuousAxis axisId="x-axis-1" location={AxisLocation.Bottom} domain={timeDomain} label="t (ms)" />
            <ContinuousAxis axisId="y-axis-1" location={AxisLocation.Left} domain={[0, 1]} label="χ" />
            <ScatterPlot withCadence={cadence} {...ZOOM} />
            <ChartLegend host={legend.show ? (legendHosts[`synchrony-${index}`] ?? null) : null} colors={colors} layout={legend.layout} position={legend.show ? legend.position : "below"} seriesNames={synchronyNames(index)} />
            <Tooltip visible style={{ ...colors.tooltip, backgroundOpacity: 0.9 }}>
              <ScatterPlotTooltipContent
                xLabel="t (ms)"
                yLabel="χ"
                xValueFormatter={ms}
                xChangeFormatter={(a, b) => ms(b - a)}
                yValueFormatter={(v) => v.toFixed(3)}
                yChangeFormatter={(a, b) => `${b - a >= 0 ? "+" : ""}${(b - a).toFixed(3)}`}
              />
            </Tooltip>
          </Chart>
        )}
      </div>
    );
  };

  /** A learning chart's lines: each class's mean weight (or its mean over its start), or its turnover. */
  const learningLines = (chart: Extract<ChartSpec, { type: "learning" }>, index: number, height: number, legend: LegendShown) => {
    const w = legend.show && legend.position === "right" ? width - RIGHT_LEGEND : width;
    const source = learningSources?.get(`learning-${index}`);
    const unit = chart.show === "turnover" ? "mV/s per synapse" : chart.relative ? "× start" : "mV";
    const digits = chart.show === "turnover" ? 4 : 3;
    return (
      <div className="relative" data-testid="learning" data-time-domain={timeDomain.join(",")}>
        {chart.bands && source && <InputBands bands={bands} timeDomain={timeDomain} width={w} height={height} margin={{ left: labelWidth, right: 20, top: 30, bottom: 48 }} />}
        {source && (
          <Chart
            key={chartKey}
            chartId={500 + index}
            width={w}
            height={height}
            dataSource={source}
            color={colors.color}
            backgroundColor={colors.backgroundColor}
            seriesStyles={lineStyles}
            windowingTime={bufferMs}
            clock={simClock}
            dataUpdatePeriod={16}
            margin={{ left: labelWidth, right: 20, bottom: 48 }}
          >
            <ContinuousAxis axisId="x-axis-1" location={AxisLocation.Bottom} domain={timeDomain} label="t (ms)" />
            <ContinuousAxis axisId="y-axis-1" location={AxisLocation.Left} domain={chart.show === "turnover" ? [-0.01, 0.01] : [0, 1]} label={unit} autoScale />
            <ScatterPlot withCadence={cadence} {...ZOOM} />
            <ChartLegend host={legend.show ? (legendHosts[`learning-${index}`] ?? null) : null} colors={colors} layout={legend.layout} position={legend.show ? legend.position : "below"} seriesNames={learningNames(index)} />
            <Tooltip visible style={{ ...colors.tooltip, backgroundOpacity: 0.9 }}>
              <ScatterPlotTooltipContent
                xLabel="t (ms)"
                yLabel={unit}
                xValueFormatter={ms}
                xChangeFormatter={(a, b) => ms(b - a)}
                yValueFormatter={(v) => v.toPrecision(digits)}
                yChangeFormatter={(a, b) => `${b - a >= 0 ? "+" : ""}${(b - a).toPrecision(digits)}`}
              />
            </Tooltip>
          </Chart>
        )}
      </div>
    );
  };

  /** The layout's charts, in its order (the modulators apart: they're controls). */
  let rasterIndex = 0;
  let firstRate = true;
  const items: StackItem[] = view.charts.map((chart, index): StackItem => {
    const legend = legendOf(view, chart);
    const common = { key: `${index}:${chart.type}`, index, type: chart.type, legend: legend.show, legendPosition: legend.position, bands: chart.bands };
    switch (chart.type) {
      case "raster": {
        const names = chartRows[rasterIndex] ?? [];
        const first = rasterIndex++ === 0;
        return { ...common, title: chart.title, rows: names.length, legend: false, framed: true, content: rasterChart(chart, index, names, first) };
      }
      case "rate": {
        const first = firstRate;
        firstRate = false;
        return {
          ...common,
          title: chart.title,
          series: seriesOf(rateNames(index, chart), stylesIn(chart)),
          legendHost: legendHostFor(`rate-${index}`),
          framed: true,
          content: rateChart(chart, index, first, legend),
        };
      }
      case "learning": {
        const unlisted = !!network && network.synapses.length !== network.synapseCount;
        const note = unlisted && <Notice>The learning chart needs the network to list its synapses (up to 500,000); this one has {network?.synapseCount.toLocaleString()}.</Notice>;
        if (chart.show === "matrix") {
          const names = learningNames(index);
          const source = learningSources?.get(`learning-${index}`);
          const height = chart.height ?? Math.max(160, Math.min(500, 60 + names.length * (names.length <= 60 ? 14 : 4)));
          return {
            ...common,
            title: chart.title ?? "Learning: each block's weight change",
            rows: names.length,
            legend: false,
            framed: true,
            content:
              note ||
              (source && names.length > 0 && (
                <div className="relative" data-testid="learning-matrix" data-time-domain={timeDomain.join(",")}>
                  <HeatmapChart
                    dataSource={source}
                    names={names}
                    colors={colors}
                    width={width}
                    height={height}
                    timeDomain={timeDomain}
                    binMs={chart.binMs}
                    aggregation="latest"
                    {...(chart.bands ? { bands } : {})}
                    missingData="interpolate"
                    chartKey={chartKey}
                    bufferMs={bufferMs}
                    cadence={cadence}
                    chartId={500 + index}
                    labelWidth={labelWidth}
                    colorInterpolator={DIVERGING}
                    min={-chart.scaleMax}
                    max={chart.scaleMax}
                    unit=""
                    format={(v) => `×${(2 ** v).toPrecision(3)} (log₂ ${v >= 0 ? "+" : ""}${v.toFixed(2)})`}
                    barFormat={(v) => `×${Number((2 ** v).toPrecision(2))}`}
                  />
                </div>
              )),
          };
        }
        return {
          ...common,
          title: chart.title ?? (chart.show === "turnover" ? "Learning: turnover per class" : "Learning: mean weight per class"),
          series: seriesOf(learningNames(index)),
          legendHost: legendHostFor(`learning-${index}`),
          framed: true,
          content: note || learningLines(chart, index, chart.height ?? 200, legend),
        };
      }
      case "synchrony":
        return {
          ...common,
          title: chart.title ?? "Synchrony (χ)",
          series: seriesOf(synchronyNames(index), stylesIn(chart)),
          legendHost: legendHostFor(`synchrony-${index}`),
          framed: true,
          content: synchronyChart(index, chart.height ?? 180, legend, !!chart.bands),
        };
      case "activity": {
        const names = activitySpecs.find((a) => a.key === `activity-${index}`)?.groups.names ?? [];
        const source = rateSources?.get(`activity-${index}`);
        const height = chart.height ?? Math.max(160, Math.min(600, 60 + names.length * (names.length <= 60 ? 12 : 3)));
        return {
          ...common,
          title: chart.title ?? "Activity (Hz per neuron)",
          rows: names.length,
          legend: false,
          framed: true,
          content: source && names.length > 0 && (
            <div className="relative" data-testid="activity" data-time-domain={timeDomain.join(",")}>
              <HeatmapChart
                dataSource={source}
                names={names}
                colors={colors}
                width={width}
                height={height}
                timeDomain={timeDomain}
                binMs={chart.binMs}
                aggregation="sum"
                {...(chart.bands ? { bands } : {})}
                chartKey={chartKey}
                bufferMs={bufferMs}
                cadence={cadence}
                chartId={300 + index}
                labelWidth={labelWidth}
                colorInterpolator={COLORMAPS[chart.colormap]}
                {...(chart.scaleAuto || chart.scaleMax === undefined ? {} : { max: chart.scaleMax })}
                onFollow={(on, top) =>
                  // (Off, the top stays at the layout's, or where it is.)
                  setLayoutDraft(active, {
                    ...view,
                    charts: view.charts.map((c, i) => (i === index && c.type === "activity" ? { ...c, scaleAuto: on, ...(on || c.scaleMax !== undefined ? {} : { scaleMax: Math.max(1, Math.ceil(top)) }) } : c)),
                  })
                }
              />
            </div>
          ),
        };
      }
      case "network3d":
        return {
          ...common,
          legend: false,
          framed: true,
          // Its header has the 3D view's own controls, and the pencil after them.
          ownHeader: true,
          content: network && live && (
            <>
            <div className="flex flex-wrap items-center gap-3">
              <div className="flex-1" data-testid={chart.title ? "view-chart-title" : undefined}>
                <Heading>{chart.title ?? "Network"}</Heading>
              </div>
              <Toggle label="3D view" checked={show3d} onChange={setShow3d} />
              {show3d && colorChoice("color-by")}
              {show3d && sizeSlider("neuron-size")}
              {show3d && connectionsToggle("show-connections")}
              {show3d && shapeToggle("show-shape")}
              {show3d && bodyToggles("show-bending")}
              {show3d && tooltipsToggle("Show tooltips")}
              {show3d && (
                <Button variant="outline" size="sm" onClick={() => setFull3d(true)} title="Fill the window with the 3D view" data-testid="full-window">
                  <Maximize2 data-icon="inline-start" />
                  Full window
                </Button>
              )}
              <ChartEditButton type="network3d" onClick={() => openLayoutEditor(index)} />
            </div>
            {show3d && !full3d && view3d(width, chart.height ?? 420)}
            {show3d && full3d && (
              <>
                <p className="text-xs text-muted-foreground">The 3D view is filling the window.</p>
                <FullWindowView
                  title={
                    <>
                      <StateBadge state={state} />
                      <span className="truncate" data-testid="strip-network">
                        {session.name}
                      </span>
                      <span className="font-normal text-muted-foreground tabular-nums">
                        {network.neurons.length.toLocaleString()} neurons · {network.synapses.length.toLocaleString()} synapses
                      </span>
                    </>
                  }
                  items={stripItems}
                  actions={
                    <>
                      {colorChoice("color-by-full")}
                      {sizeSlider("neuron-size-full")}
                      {connectionsToggle("show-connections-full")}
                      {shapeToggle("show-shape-full")}
                      {bodyToggles("show-bending-full")}
                      {tooltipsToggle("Tooltips")}
                    </>
                  }
                  onExit={() => setFull3d(false)}
                >
                  {(w, h) => (
                    <>
                      {/* (Room for the key under the view, when there is one.) */}
                      {view3d(w, colorMode !== "none" ? h - keyHeight(colorKey.groups, w) : h)}
                      {colorKeyLegend("color-key-full")}
                    </>
                  )}
                </FullWindowView>
              </>
            )}
            {show3d && !full3d && colorKeyLegend("color-key")}
            {sensors.length > 0 && (
              <div className="flex flex-wrap items-center gap-1.5" data-testid="sensor-legend">
                <span className="text-xs text-muted-foreground">Sensors</span>
                {sensors.map((x) => (
                  <Badge key={x.id} variant="outline" className="gap-1.5" title={`${x.encoding} encoding · ${x.samples.toLocaleString()} samples · ${x.inputs.toLocaleString()} inputs`}>
                    <span className={`size-2 rounded-full ${sensorActive.has(x.id) ? "bg-[#009e73]" : "bg-muted-foreground/40"}`} />
                    {x.name} · {x.channels.length} channel{x.channels.length === 1 ? "" : "s"}
                  </Badge>
                ))}
              </div>
            )}
            </>
          ),
        };
      case "weights":
        // (Its own panel and header: the title and the edit button go in it.)
        return {
          ...common,
          legend: false,
          framed: false,
          ownHeader: true,
          content: network && client && (
            <WeightsPanel
              client={client}
              session={id}
              network={network}
              width={width}
              labelWidth={labelWidth}
              colors={colors}
              windowMs={windowMs}
              title={chart.title}
              action={<ChartEditButton type="weights" onClick={() => openLayoutEditor(index)} />}
            />
          ),
        };
      case "overview":
        return {
          ...common,
          title: chart.title ?? (replay ? "The whole recording" : "Overview"),
          legend: false,
          framed: true,
          content: network && client && (
            <OverviewChart
              client={client}
              session={id}
              network={network}
              running={running && state !== "paused"}
              simMs={session.simMs}
              windowMs={windowMs}
              whole={wholeRun}
              onWhole={viewSetter("run", "wholeRun")}
              {...(chart.cadence === undefined ? {} : { cadence: chart.cadence })}
              {...(replay
                ? { replayEndMs: session.replayEndMs ?? 0, ...(running ? {} : { onSeek: (ms: number) => void act(() => client.seek(id, ms))() }) }
                : { onSave: (part: Range) => void act(async () => setSavedNote(savedText(await client.saveMoment(id, part.fromMs, part.toMs), part.fromMs)))() })}
              width={width}
              height={chart.height ?? 180}
              labelWidth={labelWidth}
            />
          ),
        };
      case "body":
        return {
          ...common,
          title: chart.title ?? "Body",
          legend: false,
          framed: true,
          content: network && live && <BodyView network={network} frames={live.frames} spec={chart} width={width} height={chart.height ?? 300} />,
        };
      case "modulators":
        return {
          ...common,
          title: chart.title,
          legend: false,
          framed: false,
          content: network && client && !replay && <Modulators client={client} session={id} modulators={network.modulators} onError={setError} />,
        };
      case "membrane": {
        const names = membraneSpecs.find((m) => m.key === `membrane-${index}`)?.neurons.map((n) => n.name) ?? [];
        const source = membraneSources?.get(`membrane-${index}`);
        const height = chart.height ?? 200;
        const w = legend.show && legend.position === "right" ? width - RIGHT_LEGEND : width;
        return {
          ...common,
          title: chart.title,
          series: seriesOf(names),
          legendHost: legendHostFor(`membrane-${index}`),
          framed: true,
          content: source && names.length > 0 && (
            <div className="relative">
              {chart.bands && <InputBands bands={bands} timeDomain={timeDomain} width={w} height={height} margin={{ left: 48, right: 20, top: 30, bottom: 48 }} />}
              <MembraneChart
                dataSource={source}
                names={names}
                styles={lineStyles}
                colors={colors}
                width={w}
                height={height}
                timeDomain={timeDomain}
                chartKey={chartKey}
                bufferMs={bufferMs}
                cadence={cadence}
                chartId={20 + index}
                legendHost={legend.show ? (legendHosts[`membrane-${index}`] ?? null) : null}
                legendLayout={legend.layout}
                legendPosition={legend.show ? legend.position : undefined}
              />
            </div>
          ),
        };
      }
    }
  });
  const modulatorsItem = items.find((item) => item.type === "modulators");
  const stackItems = items.filter((item) => item.type !== "modulators");
  // The time charts' toolbar (rows, time window, chart settings, layout): just before the first of them.
  const firstTimed = stackItems.findIndex((item) => item.type === "raster" || item.type === "rate" || item.type === "activity" || item.type === "synchrony" || item.type === "learning" || item.type === "membrane");
  const toolbarAt = firstTimed < 0 ? stackItems.length : firstTimed;

  return (
    <div className="flex flex-col gap-3">
      <Panel>
        <Row className="items-end">
          <ShardsField label="Shards" width={90} value={run.shards} fallback={shards} onChange={(v) => runSettingsChanged({ shards: v })} />
          <NumberField label="Seed" width={90} integer min={0} value={seed} onChange={(v) => runSettingsChanged({ seed: v })} />
          {!replay && <TimeStepChoice value={run.timeStepMs} onChange={(ms) => runSettingsChanged({ timeStepMs: ms })} />}
          <Button
            variant={needsRebuild && !running ? "default" : "outline"}
            className={needsRebuild && !running ? "bg-warning text-black hover:bg-warning/80" : undefined}
            disabled={!client || running || building}
            data-testid="build"
            onClick={act(async () => {
              setBuilding(true);
              try {
                await buildNetwork(client!, id, {
                  shards,
                  seed,
                  timeStepMs: replay ? null : run.timeStepMs,
                  cluster: replay ? null : clusterSettings(useSettings.getState(), shards),
                  inputs: replay ? null : inputs,
                  inputsKey: inputsKey(inputsName, inputs),
                  dataFiles: useProject.getState().dataFiles,
                });
              } finally {
                setBuilding(false);
              }
            })}
          >
            <Hammer data-icon="inline-start" />
            {building ? "Building…" : replay ? "Load" : needsRebuild && network ? "Rebuild to apply" : "Build"}
          </Button>
          <div className="flex-1" />
          {network && (
            <span className="pb-1.5 text-sm text-muted-foreground">
              {network.neurons.length.toLocaleString()} neurons · {network.synapseCount.toLocaleString()} synapses
              {network.timeStepMs != null && <span data-testid="in-steps"> · steps of {network.timeStepMs} ms</span>}
            </span>
          )}
          <div className="pb-1.5">
            <StateBadge state={state} data-testid="state" />
          </div>
        </Row>
        {state === "failed" && session.failure && (
          <FailedRun failure={session.failure} shards={shards} busy={!client || building} onGoOn={() => void goOn()} />
        )}
        {network?.notInSteps && (
          <p className="text-xs text-warning" data-testid="not-in-steps">
            This network can't use a time step, so it runs exactly: {network.notInSteps}.
          </p>
        )}
      </Panel>

      <Panel data-testid="run-panel">
        <Row>
          {state === "paused" ? (
            <Button onClick={act(() => client!.resume(id))} title="Continue the paused run where it left off (same run: its duration and recording carry on)">
              <Play data-icon="inline-start" />
              Resume
            </Button>
          ) : (
            <Button
              disabled={!network || running || building || state === "failed"}
              data-testid="start"
              title="Start a run from the current state and time (with the speed, duration and recording set now)"
              onClick={act(async () => {
                const trigger = replay ? null : triggerFrom(moments);
                const set = replay ? null : client!.setTrigger(id, trigger);
                // (If the bursts can't be saved, the run doesn't start.)
                if (trigger) await set;
                const save = replay ? null : client!.setAutoSave(id, run.saveEveryMin);
                const start = client!.start(id, {
                  speed,
                  durationMs: run.durationS === null ? null : run.durationS * 1000,
                  autoSlowdown: run.autoSlowdown,
                  record: record && !replay,
                  ...(builtNodes.length > 0 ? { lockstep } : {}),
                });
                await Promise.all([set, save, start]);
              })}
            >
              <Play data-icon="inline-start" />
              Start
            </Button>
          )}
          <Button
            variant="outline"
            disabled={state !== "running" || collecting !== null}
            onClick={act(() => client!.pause(id))}
            data-testid="pause"
            title="Hold the run at this moment, to look, step or fire a pulse; Resume continues the same run"
          >
            <Pause data-icon="inline-start" />
            Pause
          </Button>
          <Button
            variant="outline"
            disabled={!network || state === "running" || building || state === "failed"}
            onClick={act(() => client!.step(id, 10))}
            title="Advance the simulation by 10 ms (while paused or stopped)"
          >
            <SkipForward data-icon="inline-start" />
            Step 10 ms
          </Button>
          <Button
            variant="outline"
            disabled={!running}
            onClick={act(() => client!.stop(id))}
            data-testid="stop"
            title={
              collecting
                ? "Leave the rest of the recording on the other machines (it says where)"
                : "End the run: its recording is finished, and the network can be changed or rebuilt. Start continues from here, as a new run."
            }
          >
            <Square data-icon="inline-start" />
            Stop
          </Button>
          <Button
            variant="outline"
            disabled={!network || running || building}
            data-testid="reset"
            title="Put the network back as it was built: time 0, its initial weights and state, and its inputs (connections made since are gone). Start then runs it from the beginning again."
            onClick={act(async () => {
              setBuilding(true);
              try {
                await client!.reset(id);
                built(await client!.getNetwork(id));
              } finally {
                setBuilding(false);
              }
            })}
          >
            <RotateCcw data-icon="inline-start" />
            Reset
          </Button>
          {!replay && (
            <Button
              variant="outline"
              disabled={!network || building || saving || collecting !== null || !(state === "ready" || running)}
              title="Save the run so far, to continue it later (from the Recordings page). A run that goes on waits while it's saved"
              data-testid="save-run"
              onClick={act(async () => {
                setSaving(true);
                try {
                  const saved = await client!.saveRun(id, session.name);
                  setSavedNote(`Saved at ${(saved.atMs / 1000).toFixed(2)} s. Continue it from the Recordings page.`);
                } finally {
                  setSaving(false);
                }
              })}
            >
              <Save data-icon="inline-start" />
              {saving ? "Saving…" : "Save"}
            </Button>
          )}
          <div className="flex-1" />
          {panelCollapsed && (active.error || layoutModified) && (
            // The layout row is hidden: its state isn't.
            <button
              type="button"
              className={cn("pb-2 text-xs", active.error ? "text-destructive" : "text-muted-foreground hover:text-foreground")}
              onClick={() => viewChanged("run", { panelCollapsed: false })}
              title="Show the run settings and the layout"
              data-testid="run-panel-layout-note"
            >
              {active.error ? "layout error" : "layout modified"}
            </button>
          )}
          <Button
            variant="ghost"
            size="icon"
            aria-label={panelCollapsed ? "Show the run settings, inputs and layout" : "Hide the run settings, inputs and layout"}
            title={panelCollapsed ? "Show the run settings, inputs and layout" : "Show only the run controls"}
            aria-expanded={!panelCollapsed}
            onClick={() => viewChanged("run", { panelCollapsed: !panelCollapsed })}
            data-testid="run-panel-toggle"
          >
            {panelCollapsed ? <ChevronDown /> : <ChevronUp />}
          </Button>
        </Row>
        {collecting && (
          <div className="text-sm text-muted-foreground tabular-nums" data-testid="collecting">
            The run is over. Collecting its recording from the other machines
            {collecting.totalBytes > 0 ? `: ${bytes(collecting.doneBytes)} of ${bytes(collecting.totalBytes)}.` : "…"} Stop leaves the rest there.
          </div>
        )}
        {!panelCollapsed && (
          <>
        <Row>
          <Field
            label="Run for (s)"
            width={110}
            value={durationText}
            placeholder="until stopped"
            onChange={(e) => setDurationText(e.target.value.replace(/[^\d.]/g, ""))}
            onBlur={() => runSettingsChanged({ durationS: Number(durationText) > 0 ? Number(durationText) : null })}
          />
          <div className="grid w-52 gap-2 pb-1.5">
            <span className="text-xs text-muted-foreground">Speed {asFastAsPossible ? "max" : speedLabel(speedLog)}</span>
            <Slider
              min={-6}
              max={6}
              step={1}
              value={[speedLog]}
              disabled={asFastAsPossible}
              aria-label="Speed"
              onValueChange={([v]) => setSpeedLog(v!)}
              onValueCommit={([v]) => running && void act(() => client!.setSpeed(id, speedOf(v!)))()}
            />
          </div>
          <Toggle
            label="As fast as possible"
            checked={asFastAsPossible}
            onChange={(on) => {
              setAsFastAsPossible(on);
              if (running) void act(() => client!.setSpeed(id, on ? null : speedOf(speedLog)))();
            }}
          />
          <Toggle
            label="Auto slowdown"
            checked={run.autoSlowdown}
            disabled={asFastAsPossible}
            onChange={(on) => {
              setAutoSlowdown(on);
              if (running) void act(() => client!.setAutoSlowdown(id, on))();
            }}
            testId="auto-slowdown"
            title="The speed set is the most the run goes at. When this machine can't keep up with it, slow down to what it can manage, and go back to the set speed as soon as it can, instead of falling behind and catching up later. The results are the same. On a cluster, the slowest node sets the speed for all, with or without lockstep."
          />
          {!replay && (
            <Toggle
              label="Record"
              checked={record}
              disabled={running}
              onChange={setRecord}
              testId="record"
              title="Record the run (spikes, weights, membrane of inspected neurons); see the Recordings page"
            />
          )}
        </Row>
        {!replay && (
          <MomentsRow settings={moments} saved={session.moments} network={network} onChange={setMoments}>
            <AutoSave everyMin={run.saveEveryMin} usual={lastSaveEvery} savedMs={session.savedItselfMs} onChange={setSaveEvery} />
          </MomentsRow>
        )}
        {replay && (
          <div className="flex items-center gap-4" data-testid="seek">
            <span className="text-sm whitespace-nowrap">Replay · seek</span>
            <Slider
              className="flex-1"
              min={session.replayStartMs}
              max={Math.max(session.replayEndMs ?? 0, session.replayStartMs + 1)}
              value={[running ? session.simMs : seekMs]}
              disabled={running || !network}
              aria-label="Seek"
              onValueChange={([v]) => {
                setSeeking(true);
                setSeekMs(v!);
              }}
              onValueCommit={([v]) => {
                setSeeking(false);
                void act(() => client!.seek(id, v!))();
              }}
            />
            <span className="text-xs whitespace-nowrap text-muted-foreground">
              {running ? "stop to seek" : `${(seekMs / 1000).toFixed(2)} of ${((session.replayEndMs ?? 0) / 1000).toFixed(2)} s`}
            </span>
          </div>
        )}
        {!replay && (
          // The input file: every source a run gets at Build (edited on the Inputs page).
          <Row>
            <NetworkSelect client={client} busy={building} layoutModified={layoutModified} onBusy={setBuilding} onError={setError} />
            <Choice
              label="Input file"
              width={210}
              value={inputsName ?? NO_INPUTS}
              onChange={(v) => inputsSelected(v === NO_INPUTS ? null : v)}
              options={[{ value: NO_INPUTS, label: "none" }, ...inputNames.map((n) => ({ value: n, label: n.replace(/\.inputs\.toml$/, "") }))]}
              testId="input-file"
            />
            {inputs && (
              <span className="pb-2 text-xs text-muted-foreground" data-testid="input-summary">
                {inputs.sources.filter((x) => x.enabled).length} of {inputs.sources.length} source{inputs.sources.length === 1 ? "" : "s"} on
                {wantsRealtime.length > 0 &&
                  `, ${wantsRealtime.length} realtime${running || realtime.length > 0 ? `: ${streaming} streaming` : ""}`}
              </span>
            )}
          </Row>
        )}
        {!replay && inputs && (
          // What the selected file does: its `@doc` comments, or else source by source; shown on hover.
          <DocTip doc={inputs.doc ?? describeInputFile(inputs).map((l) => `- ${l}`).join("\n")} testId="input-description">
            <button type="button" className="-mt-1 flex w-fit items-center gap-1 text-xs text-muted-foreground hover:text-foreground" data-testid="input-info">
              <Info className="size-3.5" />
              About this input
            </button>
          </DocTip>
        )}
        {!replay && (
          // Pulse sources can be fired by hand (what Stimulate did); everything else is edited on the Inputs page.
          <Row className="min-h-8 items-center">
            {pulses.map((p) => (
              <FireButton key={p.name} source={p.name} ready={canFire(p.name)} onError={setError} />
            ))}
            {pulses.length === 0 && <span className="text-xs text-muted-foreground">No pulse sources to fire in this input file.</span>}
            <Button variant="outline" size="sm" onClick={onInputs} data-testid="edit-inputs" title="Edit the input file's sources and trials">
              <SlidersHorizontal data-icon="inline-start" />
              Edit inputs
            </Button>
          </Row>
        )}
        {needsRebuild && !replay && (
          <p className="text-xs text-warning" data-testid="rebuild-hint">
            {newInputs ? "Inputs are given to the run" : "The time step is set"} when the network is built: {running ? "stop and rebuild" : "press Rebuild"} to apply the change.
          </p>
        )}
        <div className="flex flex-wrap items-center gap-x-3 gap-y-2 text-sm">
          <span
            className="flex items-center gap-2"
            data-testid="view-layout"
            title="The chart layout: project.toml's [[views]] names one for a network and input file"
          >
            <span className="text-muted-foreground">Layout</span>
            <span className="font-medium">{active.file ?? "default"}</span>
            {layoutModified && (
              <Badge variant="secondary">
                <span className="sr-only"> · </span>modified
              </Badge>
            )}
          </span>
          <button
            type="button"
            className="text-muted-foreground hover:text-foreground"
            aria-label="How chart layouts work"
            title="How chart layouts work"
            onClick={() => setLayoutHelp(true)}
            data-testid="view-help"
          >
            <CircleHelp className="size-4" />
          </button>
          {active.error && (
            <span className="text-destructive" data-testid="view-error">
              {active.error} (showing the default layout)
            </span>
          )}
          {active.error && active.file && (
            <Button variant="outline" size="sm" onClick={() => openLayoutEditor()} title="Open the layout's text in the editor, with the error marked" data-testid="view-error-fix">
              Fix in the editor
            </Button>
          )}
          {layoutModified && (
            <Button
              variant="outline"
              size="sm"
              onClick={discardLayoutDraft}
              title="Put the layout back as its file has it: the charts, and the window, filter, 3D view and chart settings"
              data-testid="view-revert"
            >
              Revert
            </Button>
          )}
          <Button
            variant="outline"
            size="sm"
            onClick={() => openLayoutEditor()}
            title="Choose the charts, what they show and how: the page shows the changes as you make them"
            data-testid="view-edit"
          >
            <Pencil data-icon="inline-start" />
            Edit layout
          </Button>
          {layoutName === null ? (
            <Button
              variant="outline"
              size="sm"
              // (Nothing to write while the page matches its layout file; with no file yet, Save makes one.)
              disabled={!folder || (active.file !== null && !layoutModified)}
              title={
                !folder
                  ? "Save the project to a folder first: a layout is a file in the project folder"
                  : active.file && !layoutModified
                    ? `No changes to save: the page matches ${active.file}`
                    : active.file
                    ? `Write the window, filter, 3D view and chart settings to ${active.file}`
                    : "Save these charts and settings as a new layout: name it, and choose what it applies to"
              }
              onClick={() => (active.file ? void act(() => saveView(active))() : setLayoutName(""))}
              data-testid="view-save"
            >
              <Save data-icon="inline-start" />
              Save layout
            </Button>
          ) : (
            <NewLayoutForm
              id="view"
              onSave={(name, pattern, networks) => {
                setLayoutName(null);
                void act(() => saveView(active, name, pattern, networks))();
              }}
              onCancel={() => setLayoutName(null)}
            />
          )}
        </div>
          </>
        )}
      </Panel>


      {/* The modulators are controls: with the run's, wherever the layout lists them. */}
      {modulatorsItem && <ChartStack items={[modulatorsItem]} onEdit={openLayoutEditor} />}

      {!replay && asFastAsPossible && wantsRealtime.length > 0 && (
        <Notice tone="warning" data-testid="realtime-asap-note">
          The run is as fast as possible, and realtime input (
          {wantsRealtime.map((x) => x.name).join(", ")}) can't be had faster than it happens, so those sources won't start. Pick a speed to stream them; the
          simulated sources run either way.
        </Notice>
      )}
      {!replay && realtime.length > 0 && (
        <Panel data-testid="realtime-status">
          <div className="flex flex-col gap-1 text-sm">
            {realtime.map((x) => (
              <div key={x.name} className="flex flex-wrap items-baseline gap-x-2" data-testid={`rt-run-${x.name}`}>
                <span className="font-medium">{x.name}</span>
                <span className="text-xs text-muted-foreground">{x.kind}</span>
                <Badge variant={x.state === "error" || x.state === "refused" ? "destructive" : "secondary"} className="font-normal" data-testid={`rt-run-state-${x.name}`}>
                  {x.state}
                </Badge>
                <span className="text-xs text-muted-foreground tabular-nums">{liveDetail(x)}</span>
              </div>
            ))}
          </div>
        </Panel>
      )}
      {error && (
        <Notice tone="error" onClose={() => setError(null)}>
          {error}
        </Notice>
      )}
      {savedNote && (
        <Notice tone="success" onClose={() => setSavedNote(null)} data-testid="saved-note">
          {savedNote}
        </Notice>
      )}

      <Panel>
        <div className="flex flex-wrap gap-x-8 gap-y-2" data-testid="timing">
          {/* Fixed-width figures, right-aligned (statFormat.ts): as they change, nothing on the panel moves. */}
          <Stat label="Simulated time" value={simTimeText(simMs)} />
          {trials.length > 0 && <Stat label="Trial" value={trialAt(trials, simMs)} testId="trial" />}
          <Stat label="Speed" value={fixedText(speedText, 8)} warn={slowed} testId="stat-speed" />
          <Stat label="Behind the clock" value={lagText(lagMs)} warn={lagMs > 20} />
          <Stat label="Frames" value={framesText(shown?.framesPerS ?? 0)} />
          <Stat label="Spikes" value={spikesText(shown?.spikesPerS ?? 0)} />
          <Stat label="Detail" value={fixedText(detailText, 6)} warn={!!shown && shown.lod !== Lod.Exact} info={DETAIL_INFO} testId="stat-detail" />
          <Stat label="Dropped frames" value={countText(shown?.droppedFrames ?? 0)} warn={(shown?.droppedFrames ?? 0) > 0} info={DROPPED_FRAMES_INFO} testId="stat-dropped-frames" />
          <Stat label="Dropped events" value={countText(shown?.droppedEvents ?? 0)} warn={(shown?.droppedEvents ?? 0) > 0} info={DROPPED_EVENTS_INFO} testId="stat-dropped-events" />
        </div>
      </Panel>

      {network && client && builtNodes.length > 0 && <ClusterPanel client={client} session={id} running={running} lockstep={lockstep} onLockstep={setLockstep} />}

      <ChartStack items={stackItems.slice(0, toolbarAt)} onEdit={openLayoutEditor} />

      <Panel>
        <Row>
          <Heading className="flex-1 self-center">
            Spikes {selection.length < (network?.neurons.length ?? 0) ? `(${selection.length} of ${network?.neurons.length})` : ""}
          </Heading>
          {region && (
            <Badge variant="secondary" className="mb-1.5 gap-1 pr-0.5" data-testid="region">
              Region: {region.length.toLocaleString()} neurons{region.length > MAX_ROWS ? ` (first ${MAX_ROWS} shown)` : ""}
              <button type="button" aria-label="Clear the region" className="opacity-60 hover:opacity-100" onClick={() => setRegion(null)}>
                <X className="size-3" />
              </button>
            </Badge>
          )}
          <NeuronMatchField label="Show neurons" width={260} value={filter} onChange={viewSetter("run", "filter")} neurons={network?.neurons} testId="spikes-filter" />
          <Choice
            label="Time window"
            width={120}
            value={windowMs}
            onChange={setWindowMs}
            testId="time-window"
            options={[...new Set([...WINDOWS, windowMs])].sort((a, b) => a - b).map((ms) => ({ value: ms, label: `${ms / 1000} s` }))}
          />
        </Row>
        <ChartControls />
        {/* The charts' width: this panel's. */}
        <div ref={rasterRef} />
      </Panel>

      <ChartStack items={stackItems.slice(toolbarAt)} onEdit={openLayoutEditor} />
      {editor.open && (
        <LayoutEditor
          view={active.view}
          file={active.file}
          network={network ? network.neurons : null}
          inputFile={inputs}
          onChange={(v, text) => setLayoutDraft(active, v, text)}
          onSave={(name, pattern, networks) => void act(() => saveView(active, name, pattern, networks))()}
          onDiscard={discardLayoutDraft}
          onClose={closeLayoutEditor}
          focusChart={editor.focus ?? undefined}
          fileError={active.error}
          modified={layoutModified}
          saveDisabled={folder ? undefined : "Save the project to a folder first: a layout is a file in the project folder"}
        />
      )}
      {layoutHelp && <HelpDrawer title="The network language" pages={languageHelpPages} initialPath="chart-layouts.md" onClose={() => setLayoutHelp(false)} />}

      {network && client && (
        <Inspector
          client={client}
          session={id}
          network={network}
          width={width}
          labelWidth={labelWidth}
          colors={colors}
          windowMs={windowMs}
          picked={picked}
          onPicked={setPicked}
          replay={replay}
        />
      )}
    </div>
  );
}

// What the timing panel's less obvious figures mean, shown on hovering their ⓘ.
const DETAIL_INFO = `**How much detail the charts get about spikes.** The engine sends each view at most so many bytes a second. When a frame's spikes don't fit:

- **exact**: every spike, with its time. The usual.
- **counts**: how many times each neuron fired in the frame. Spike times within the frame are lost.
- **cells**: how many spikes each region of space had in the frame. Which neuron fired is lost too.

Anything but exact shows in amber. Running at a slower speed brings back exact detail.`;

const DROPPED_FRAMES_INFO = `**Frames this page didn't take in time**, since the view opened. The engine keeps a short queue of frames for each view; when the page reads too slowly and the queue is full, the next frame is dropped, and the charts have a gap there.

Usually the page is busy drawing: fewer charts, a longer update rate, or a slower speed helps. The simulation itself isn't affected.`;

const DROPPED_EVENTS_INFO = `**Spikes and other events lost before they reached this view**, since it opened: the engine's stream to the view fell behind the simulation, and the oldest events were let go. The charts miss them; the simulation itself isn't affected.

A slower speed, or a smaller network, helps.`;
