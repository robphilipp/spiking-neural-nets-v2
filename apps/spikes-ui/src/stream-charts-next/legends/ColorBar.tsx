/*
    A color bar (a continuous color legend) for the heatmap, for stream-charts (see ../README.md):
    src/app/charts/legends/. It needs no chart context, so it can sit anywhere near the chart.
 */
import {type CSSProperties, type ReactElement, useEffect, useId, useState} from "react";

export interface Props {
    /** The colors, as the plot's `colorInterpolator`: a value's place in the range (0 to 1) to a color */
    colorInterpolator: (fraction: number) => string
    /** The values at the ends: as the plot's `valueDomain`, or the range its `onValueRangeChange` reports */
    range: [min: number, max: number]
    /** What the values are (e.g. "Hz"), after the top value */
    label?: string
    /** The bar's size (px; default 160 × 10) */
    width?: number
    height?: number
    /** The labels' color, and font size (px; default 11) */
    color?: string
    fontSize?: number
    /** Formats the values at the ends (default: up to 3 significant figures) */
    formatter?: (value: number) => string
    style?: CSSProperties
}

// the gradient's stops (enough for any of d3's color scales to look smooth)
const STOPS = 16

const defaultFormatter = (value: number): string => value.toLocaleString(undefined, {maximumSignificantDigits: 3})

/**
 * A horizontal color bar: the bottom value, the bar (low to high, left to right), then the top value
 * and the label.
 */
export function ColorBar(props: Props): ReactElement {
    const {
        colorInterpolator,
        range: [min, max],
        label,
        width = 160,
        height = 10,
        color = "currentColor",
        fontSize = 11,
        formatter = defaultFormatter,
        style,
    } = props
    const id = useId()
    return (
        <span style={{display: "inline-flex", alignItems: "center", gap: 6, fontSize, color, ...style}}>
            <span style={{fontVariantNumeric: "tabular-nums"}}>{formatter(min)}</span>
            <svg width={width} height={height} aria-hidden="true" style={{display: "block"}}>
                <defs>
                    <linearGradient id={id}>
                        {Array.from({length: STOPS}, (_, i) => (
                            <stop key={i} offset={i / (STOPS - 1)} stopColor={colorInterpolator(i / (STOPS - 1))}/>
                        ))}
                    </linearGradient>
                </defs>
                <rect width={width} height={height} fill={`url(#${CSS.escape(id)})`}/>
            </svg>
            <span style={{fontVariantNumeric: "tabular-nums"}}>{formatter(max)}{label ? ` ${label}` : ""}</span>
        </span>
    )
}

/**
 * Something to report a range to and listen to: hand `report` to the plot's `onValueRangeChange`,
 * and the store to a {@link LiveColorBar}, so only the bar redraws as the range changes (and not
 * the chart that holds the plot).
 */
export class RangeStore {
    private range: [number, number] | undefined
    private readonly listeners = new Set<(range: [number, number]) => void>()

    /** Reports a new range (a stable function, so it can go straight to `onValueRangeChange`) */
    readonly report = (range: [number, number]): void => {
        this.range = range
        this.listeners.forEach(listener => listener(range))
    }

    /** The last range reported */
    current(): [number, number] | undefined {
        return this.range
    }

    /** Calls the listener with each range reported; returns the function that stops it */
    subscribe(listener: (range: [number, number]) => void): () => void {
        this.listeners.add(listener)
        return () => this.listeners.delete(listener)
    }
}

/** A {@link ColorBar} whose range follows a {@link RangeStore} (nothing until a range is reported) */
export function LiveColorBar(props: Omit<Props, "range"> & { store: RangeStore }): ReactElement | null {
    const {store, ...rest} = props
    const [range, setRange] = useState(store.current())
    useEffect(() => {
        setRange(store.current())
        return store.subscribe(setRange)
    }, [store])
    return range === undefined ? null : <ColorBar {...rest} range={range}/>
}
