import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { ViewLegend } from "../src/components/ViewLegend";

const ITEMS = [
  { name: "Excitatory", color: "#ff0000", width: 3 },
  { name: "Inhibitory", color: "#0000ff" },
];

/** Splits the rendered markup into the legend's item elements, in order. */
function itemsOf(html: string): string[] {
  return html.split('data-testid="view-legend-item"').slice(1);
}

describe("ViewLegend", () => {
  it("renders one item per entry, in order", () => {
    const html = renderToStaticMarkup(<ViewLegend items={ITEMS} />);
    expect(html).toContain('data-testid="view-legend"');
    expect(itemsOf(html)).toHaveLength(2);
    const names = itemsOf(html).map((chunk) => chunk.match(/<\/span>([^<]+)</)?.[1]);
    expect(names).toEqual(["Excitatory", "Inhibitory"]);
  });

  it("uses the colour and width for each swatch", () => {
    const html = renderToStaticMarkup(<ViewLegend items={ITEMS} />);
    const [first, second] = itemsOf(html);
    expect(first).toContain("height:3px");
    expect(first).toContain("background-color:#ff0000");
    expect(second).toContain("height:2px");
    expect(second).toContain("background-color:#0000ff");
  });

  it("uses spans without onToggle", () => {
    const html = renderToStaticMarkup(<ViewLegend items={ITEMS} />);
    expect(html).not.toContain("<button");
    expect(html.match(/<span data-testid="view-legend-item"/g)).toHaveLength(2);
  });

  it("uses buttons with onToggle", () => {
    const html = renderToStaticMarkup(<ViewLegend items={ITEMS} onToggle={() => {}} />);
    expect(html.match(/<button type="button" data-testid="view-legend-item"/g)).toHaveLength(2);
    expect(html).not.toContain('<span data-testid="view-legend-item"');
  });

  it("renders nothing for no items", () => {
    expect(renderToStaticMarkup(<ViewLegend items={[]} />)).toBe("");
  });
});

describe("ViewLegend hover", () => {
  it("marks the hovered entry, fades the others, and draws ring swatches", () => {
    const html = renderToStaticMarkup(
      <ViewLegend
        items={[
          { name: "exc", color: "#123456" },
          { name: "inh", color: "#654321", ring: true },
        ]}
        hovered="inh"
        onHover={() => {}}
      />,
    );
    expect(html).toContain('data-hovered="true"');
    expect(html).toContain("opacity:0.35");
    expect(html).toContain("border-color:#654321");
  });
});
