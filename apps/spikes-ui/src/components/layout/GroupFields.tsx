import { Palette, Plus, Share2, Trash2 } from "lucide-react";
import { type ReactNode, useMemo, useState } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { type ChartSpec, type ChartView, type GroupSpec, type LayoutGroup, selectNeurons, styleOf } from "../../chartView";
import { addLayoutGroups, chartsUsing, includeGroups, removeLayoutGroup, setLayoutGroup, shareGroups, shareProblem, withChartGroups } from "../../layoutGroups";
import { checkGroups, familySets, type Neurons, nameFamilies, paletteColor, populationSelector } from "../../layoutHelpers";
import { familyGroups } from "../../layoutTemplates";
import { LabelText, Row, Unlabelled } from "./formRow";
import { populationsOf, SelectorField } from "./SelectorField";

// Groups of neurons in the layout editor: the layout's (its Groups section), and a chart's, which are the layout's
// it lists, or its own.

/** What a colour field shows: its #rrggbb, or null for other forms (it takes no other). */
const toHex = (c: string | undefined): string | null => (c && /^#[0-9a-f]{6}$/i.test(c) ? c : null);

/**
 * A group's name. A name in use isn't applied, only said to be, so typing one on the way to another (col-1, before
 * col-10) doesn't join the two groups.
 */
function NameField({ value, taken, onChange }: { value: string; taken: ReadonlySet<string>; onChange: (name: string) => void }) {
  const [text, setText] = useState(value);
  const [shown, setShown] = useState(value);
  if (shown !== value) {
    // Changed elsewhere (the Text tab, Discard), or by what was typed.
    setShown(value);
    setText(value);
  }
  const problem = text === "" ? "needs a name" : taken.has(text) ? "already used" : null;
  return (
    <label className="grid gap-1">
      <LabelText>Name</LabelText>
      <Input
        className="w-32"
        value={text}
        aria-invalid={problem !== null}
        onChange={(e) => {
          setText(e.target.value);
          if (e.target.value !== "" && !taken.has(e.target.value)) onChange(e.target.value);
        }}
        onBlur={() => problem && setText(value)}
        data-testid="layout-group-name"
      />
      {problem && <span className="text-xs text-destructive">{problem}</span>}
    </label>
  );
}

/** One group: its name, colour (unless `colour` is null: the chart has no use for one), size and neurons. */
function GroupCard({
  group,
  index,
  taken,
  colour,
  colourTitle,
  size,
  note,
  onChange,
  onRemove,
  removeTitle,
  neurons,
}: {
  group: LayoutGroup;
  index: number;
  /** The other groups' names. */
  taken: ReadonlySet<string>;
  colour: string | undefined | null;
  colourTitle: string;
  size: number | undefined;
  note?: ReactNode;
  onChange: (g: LayoutGroup) => void;
  onRemove: () => void;
  removeTitle: string;
  neurons: Neurons | null;
}) {
  return (
    <div className="grid gap-2 rounded-md border p-3" data-testid="layout-group">
      <Row className="gap-2">
        <NameField value={group.name} taken={taken} onChange={(name) => onChange({ ...group, name })} />
        {colour !== null && (
          <label className="grid gap-1" title={colourTitle}>
            <LabelText>Colour</LabelText>
            <input
              type="color"
              className="h-8 w-12 cursor-pointer rounded-md border bg-transparent p-1"
              value={toHex(colour) ?? "#888888"}
              onChange={(e) => onChange({ ...group, color: e.target.value, darkColor: undefined })}
              data-testid="layout-group-colour"
            />
          </label>
        )}
        {size !== undefined && (
          <Unlabelled>
            <span className="text-xs text-muted-foreground tabular-nums" data-testid="layout-group-size">
              {size.toLocaleString()} neurons
            </span>
          </Unlabelled>
        )}
        <Unlabelled className="ml-auto">
          {note}
          <Button variant="ghost" size="icon-sm" aria-label={`Remove group ${group.name}`} title={removeTitle} onClick={onRemove}>
            <Trash2 />
          </Button>
        </Unlabelled>
      </Row>
      <SelectorField label="Neurons" value={group.select} onChange={(select) => onChange({ ...group, select })} neurons={neurons} testId={`layout-group-${index}`} />
    </div>
  );
}

/** Buttons that add groups: one to fill in, one per population, or one per member of a name family. */
function AddGroups({ neurons, onAdd, unused }: { neurons: Neurons | null; onAdd: (groups: GroupSpec[]) => void; /** A name for a new group. */ unused: string }) {
  const sets = useMemo(() => (neurons ? familySets(nameFamilies(neurons)) : []), [neurons]);
  const pops = useMemo(() => (neurons ? populationsOf(neurons) : []), [neurons]);
  return (
    <>
      <Button variant="outline" size="sm" onClick={() => onAdd([{ name: unused, select: { match: { mode: "prefix", pattern: "" } } }])} data-testid="layout-add-group">
        <Plus data-icon="inline-start" />
        Add a group
      </Button>
      {pops.length > 1 && (
        <Button variant="outline" size="sm" onClick={() => onAdd(pops.map((p) => ({ name: p.name, select: populationSelector(p.name) })))} data-testid="layout-add-populations">
          <Plus data-icon="inline-start" />
          One per population
        </Button>
      )}
      {sets.map((s) => (
        <Button key={s.parent} variant="outline" size="sm" onClick={() => onAdd(familyGroups(s))} data-testid={`layout-add-family-${s.parent}`}>
          <Plus data-icon="inline-start" />
          One per {s.parent}… ({s.members.length})
        </Button>
      ))}
    </>
  );
}

function PaletteButton({ onClick }: { onClick: () => void }) {
  return (
    <Button variant="ghost" size="sm" onClick={onClick} title="Give each group the next colour of a categorical palette" data-testid="layout-palette">
      <Palette data-icon="inline-start" />
      Colour by palette
    </Button>
  );
}

/** "group 1", "group 2", …: the first that no group of the layout or its charts has. */
function unusedName(view: ChartView): string {
  const names = new Set([...(view.groups ?? []), ...view.charts.flatMap((c) => ("groups" in c ? c.groups : []))].map((g) => g.name));
  let n = 1;
  while (names.has(`group ${n}`)) n++;
  return `group ${n}`;
}

const others = (groups: { name: string }[], i: number) => new Set(groups.filter((_, j) => j !== i).map((g) => g.name));

/** The layout's groups: each defined here once, with the colour it has in every chart. */
export function GroupsForm({ view, onChange, neurons }: { view: ChartView; onChange: (v: ChartView) => void; neurons: Neurons | null }) {
  const groups = view.groups ?? [];
  const sizes = useMemo(() => (neurons ? groups.map((g) => selectNeurons(neurons, g.select).length) : null), [neurons, view.groups]);
  return (
    <div className="grid gap-3" data-testid="layout-shared-groups">
      <p className="text-sm text-muted-foreground">
        Groups of neurons the charts share. Each has one colour everywhere: its line in a chart, and its neurons in the raster and the 3D view. A chart
        shows the groups you choose for it, and can also have groups of its own.
      </p>
      {groups.map((g, i) => {
        const used = chartsUsing(view, g.name).length;
        return (
          <GroupCard
            key={i}
            group={g}
            index={i}
            taken={others(groups, i)}
            colour={g.color}
            colourTitle="The colour of its line, and of its neurons in the raster and the 3D view"
            size={sizes?.[i]}
            note={<span className="text-xs text-muted-foreground">{used === 0 ? "in no chart" : used === 1 ? "in 1 chart" : `in ${used} charts`}</span>}
            onChange={(next) => onChange(setLayoutGroup(view, g.name, next))}
            onRemove={() => onChange(removeLayoutGroup(view, g.name))}
            removeTitle={used ? "Remove the group, from its charts too" : "Remove the group"}
            neurons={neurons}
          />
        );
      })}
      <div className="flex flex-wrap gap-2">
        <AddGroups neurons={neurons} unused={unusedName(view)} onAdd={(gs) => onChange(addLayoutGroups(view, gs))} />
        {groups.length > 0 && <PaletteButton onClick={() => onChange({ ...view, groups: groups.map((g, i) => ({ ...g, color: paletteColor(i), darkColor: undefined })) })} />}
      </div>
    </div>
  );
}

/**
 * A chart's groups: the layout's it lists, edited for every chart, and its own. Groups added here are the layout's,
 * unless they're for this chart only.
 */
export function GroupsField({ view, index, onChange, neurons }: { view: ChartView; index: number; onChange: (v: ChartView) => void; neurons: Neurons | null }) {
  const chart = view.charts[index] as Extract<ChartSpec, { groups: GroupSpec[] }>;
  const groups = chart.groups;
  // (A heatmap's cells and a learning chart's classes have colours of their own: a group's isn't drawn there.)
  const coloursLines = chart.type === "rate" || chart.type === "synchrony";
  const check = useMemo(() => (neurons ? checkGroups(neurons, groups) : null), [neurons, groups]);
  const own = groups.filter((g) => !g.shared);
  const problem = own.length ? shareProblem(view, index) : null;
  const listed = new Set(groups.map((g) => g.name));
  const available = (view.groups ?? []).filter((g) => !listed.has(g.name));
  const setOwn = (i: number, g: GroupSpec) => onChange(withChartGroups(view, index, groups.map((x, j) => (j === i ? g : x))));
  return (
    <div className="grid gap-3" data-testid="layout-groups">
      {groups.map((g, i) => {
        const shared = g.shared ? view.groups?.find((s) => s.name === g.name) : undefined;
        const used = shared ? chartsUsing(view, g.name).length : 0;
        return (
          <GroupCard
            key={i}
            group={shared ?? g}
            index={i}
            taken={shared ? new Set([...others(groups, i), ...(view.groups ?? []).filter((s) => s !== shared).map((s) => s.name)]) : others(groups, i)}
            colour={shared ? shared.color : coloursLines ? (g.color ?? styleOf(view.styles, g.name, false).color) : null}
            colourTitle={shared ? "Its colour in every chart: its lines, and its neurons in the raster and the 3D view" : "Its line's colour, in this chart only"}
            size={check?.sizes[i]}
            note={
              <span
                className="text-xs text-muted-foreground"
                title={shared ? "One of the layout's groups: a change here changes it in every chart" : "This chart's own group: other charts don't have it"}
                data-testid="layout-group-scope"
              >
                {!shared ? "this chart only" : used > 1 ? `shared by ${used} charts` : "shared"}
              </span>
            }
            onChange={(next) => (shared ? onChange(setLayoutGroup(view, g.name, next)) : setOwn(i, next))}
            onRemove={() => onChange(withChartGroups(view, index, groups.filter((_, j) => j !== i)))}
            removeTitle={shared ? "Leave it out of this chart (the layout and its other charts keep it)" : "Remove the group"}
            neurons={neurons}
          />
        );
      })}
      {check?.overlaps.map((o) => (
        <p key={`${o.a}|${o.b}`} className="text-xs text-muted-foreground" data-testid="layout-overlap">
          {o.a} and {o.b} share {o.shared.toLocaleString()} neurons, {coloursLines ? "which count in both lines" : `which go in ${o.a}`}.
        </p>
      ))}
      {available.length > 0 && (
        <div className="flex flex-wrap items-center gap-2" data-testid="layout-include-groups">
          <span className="text-xs text-muted-foreground">The layout's other groups:</span>
          {available.map((g) => (
            <Button key={g.name} variant="outline" size="sm" onClick={() => onChange(includeGroups(view, index, [g.name]))} title={`Show ${g.name} in this chart too`} data-testid="layout-include-group">
              <span aria-hidden className="size-2.5 rounded-full" style={{ background: g.color ?? "var(--muted-foreground)" }} />
              {g.name}
            </Button>
          ))}
          {available.length > 1 && (
            <Button variant="ghost" size="sm" onClick={() => onChange(includeGroups(view, index, available.map((g) => g.name)))} data-testid="layout-include-all">
              All
            </Button>
          )}
        </div>
      )}
      <div className="flex flex-wrap gap-2">
        <AddGroups
          neurons={neurons}
          unused={unusedName(view)}
          onAdd={(gs) => {
            const more = gs.filter((g) => !listed.has(g.name));
            if (more.length) onChange(includeGroups(addLayoutGroups(view, more), index, more.map((g) => g.name)));
          }}
        />
        <Button
          variant="ghost"
          size="sm"
          onClick={() => onChange(withChartGroups(view, index, [...groups, { name: unusedName(view), select: { match: { mode: "prefix", pattern: "" } } }]))}
          title="A group other charts don't have, and whose colour they don't use"
          data-testid="layout-add-own-group"
        >
          <Plus data-icon="inline-start" />
          For this chart only
        </Button>
        {own.length > 0 && (
          <Button
            variant="ghost"
            size="sm"
            disabled={problem !== null}
            onClick={() => onChange(shareGroups(view, index))}
            title={problem ?? "Make this chart's own groups the layout's, so other charts can show them too, in the same colours"}
            data-testid="layout-share-groups"
          >
            <Share2 data-icon="inline-start" />
            Share with the other charts
          </Button>
        )}
      </div>
    </div>
  );
}
