import { Choice } from "@/components/kit";
import { LEGEND_LAYOUT_CHOICES, LEGEND_POSITION_CHOICES, type LegendLayout, type LegendPosition } from "../../chartView";

export const LEGEND_LAYOUT_LABELS: Record<LegendLayout, string> = { row: "In a row", column: "In a column" };
export const LEGEND_POSITION_LABELS: Record<LegendPosition, string> = {
  below: "Below the chart",
  above: "Above the chart",
  right: "Right of the chart",
  "top-left": "Over the plot, top left",
  "top-right": "Over the plot, top right",
  "bottom-left": "Over the plot, bottom left",
  "bottom-right": "Over the plot, bottom right",
};

/** Not set: the layout's (for a chart) or the usual (for the layout). */
const UNSET = "unset";

/**
 * A legend's layout and position. `inherited`: what an unset value gives, said in its option (for the layout:
 * the usual, row and below; for a chart: the layout's).
 */
export function LegendFields({
  layout,
  position,
  inherited,
  inheritedFrom,
  onChange,
  testId,
}: {
  layout: LegendLayout | undefined;
  position: LegendPosition | undefined;
  inherited: { layout: LegendLayout; position: LegendPosition };
  /** "usual" or "as the layout". */
  inheritedFrom: string;
  onChange: (patch: { legendLayout?: LegendLayout; legendPosition?: LegendPosition }) => void;
  testId: string;
}) {
  return (
    <>
      <Choice<string>
        label="Legend layout"
        width={190}
        value={layout ?? UNSET}
        options={[
          { value: UNSET, label: `${LEGEND_LAYOUT_LABELS[inherited.layout]} (${inheritedFrom})` },
          ...LEGEND_LAYOUT_CHOICES.map((v) => ({ value: v, label: LEGEND_LAYOUT_LABELS[v] })),
        ]}
        onChange={(v) => onChange({ legendLayout: v === UNSET ? undefined : (v as LegendLayout), legendPosition: position })}
        testId={`${testId}-layout`}
      />
      <Choice<string>
        label="Legend position"
        width={250}
        value={position ?? UNSET}
        options={[
          { value: UNSET, label: `${LEGEND_POSITION_LABELS[inherited.position]} (${inheritedFrom})` },
          ...LEGEND_POSITION_CHOICES.map((v) => ({ value: v, label: LEGEND_POSITION_LABELS[v] })),
        ]}
        onChange={(v) => onChange({ legendLayout: layout, legendPosition: v === UNSET ? undefined : (v as LegendPosition) })}
        testId={`${testId}-position`}
      />
    </>
  );
}
