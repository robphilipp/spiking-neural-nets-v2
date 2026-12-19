# stream-charts-next

New plot types for [stream-charts](https://github.com/robphilipp/stream-charts), written here first, where the
app needs them. Each one is written as if it already lived in the library, so moving it there is a copy plus import
changes.

| File | What it is | Its place in the library |
| --- | --- | --- |
| `plots/HeatmapPlot.tsx` | A streaming heatmap: a row per series, a cell per datum, coloured by its value | `src/app/charts/plots/` |
| `plots/heatmapCells.ts` | The heatmap's cell arithmetic (spans, hit-testing, colour levels, auto-scale) | `src/app/charts/plots/plot-utils/` |
| `tooltips/HeatmapTooltipContent.tsx` | The heatmap's tooltip: the cell's row, bin and value, and the row over the window | `src/app/charts/tooltips/` |
| `legends/ColorBar.tsx` | A colour bar (`ColorBar`), and one that follows the plot's auto-scale (`LiveColorBar`, `RangeStore`) | `src/app/charts/legends/` |

## How they're written

They follow the library's own plots (`RasterPlot` above all): a child of `<Chart>`, reading the chart's state with
`useChart()`, `usePlotDimensions()`, `useDataSource()` and friends; drawing onto the chart's shared canvas through
`canvasContext.register(...)`; and following the data source's time with `useStreamingTimeAxes`, so panning,
zooming, cadence and the view driver behave as in the other time plots. The data is the library's: a
`TimeSeriesDataSource`, series of `{x, y}`.

Some of what they use isn't in the library's public index (`useStreamingTimeAxes`, `useInitialData`, `clipToArea`,
`timeSeriesAxisTimes`, the tooltip helpers). They reach it through the alias `@stream-charts-internal/*`, which points
at the library's compiled modules (`node_modules/stream-charts/dist/app/charts/*`; set in `vite.config.ts`,
`vitest.config.ts` and `tsconfig.json`). The compiled modules are the same ones the public index re-exports, so the
React contexts (the chart's, the data source's) are the same instances and the plots work inside a `<Chart>` from
`"stream-charts"`.

## Moving one into the library

1. Copy the file to its place (the table above).
2. Replace each `@stream-charts-internal/` in its imports with the relative path from there, e.g. in
   `src/app/charts/plots/HeatmapPlot.tsx`, `@stream-charts-internal/hooks/useChart` becomes `../hooks/useChart`.
   Imports between these files (`./heatmapCells`, `../tooltips/HeatmapTooltipContent`) change to match their new
   places too.
3. Export it from `src/app/charts/index.ts` (the plot, its `Props` under a plot-specific name, and the tooltip
   content and its metadata type), as the other plots are.
4. Move its tests (`apps/spikes-ui/test/heatmapCells.test.ts`) next to the library's own.
5. Here, import it from `"stream-charts"` and delete the copy.

The files use the library's code style (4-space indent, no semicolons), not the app's, so a copy needs no reformat.
