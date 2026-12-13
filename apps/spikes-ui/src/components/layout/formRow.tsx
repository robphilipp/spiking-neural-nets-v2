import { type ReactNode, useState } from "react";
import { Field } from "@/components/kit";
import { cn } from "@/lib/utils";

// The layout forms' rows: fields side by side, aligned at the top, so their labels line up and their inputs line up
// (all 32 px tall), whatever help text a field has below it. A toggle, button or note in a row goes in an
// `Unlabelled` cell, which leaves the label's line empty and centres it on the inputs' line.

/** Fields side by side, wrapping, aligned at the top. */
export function Row({ children, className }: { children: ReactNode; className?: string }) {
  return <div className={cn("flex flex-wrap items-start gap-3", className)}>{children}</div>;
}

/** A label's text, as tall as the kit's field labels (16 px: text-xs's own line height). */
export function LabelText({ children }: { children: ReactNode }) {
  return <span className="text-xs text-muted-foreground">{children}</span>;
}

/** A cell without a label: an empty label line, then its content centred on the inputs' line. */
export function Unlabelled({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <div className={cn("grid gap-1", className)}>
      <span aria-hidden className="text-xs">
        &nbsp;
      </span>
      <div className="flex h-8 items-center gap-1">{children}</div>
    </div>
  );
}

/**
 * A number that may be left out: empty means not set, and the placeholder says what that gives ("the page's",
 * "usual"). Typed freely, like the kit's NumberField; out of its limits, it shows them below and isn't applied.
 */
export function OptionalNumberField({
  label,
  value,
  onChange,
  placeholder,
  min = -Infinity,
  positive = false,
  integer = false,
  width,
  title,
}: {
  label: string;
  value: number | undefined;
  onChange: (value: number | undefined) => void;
  placeholder: string;
  min?: number;
  /** Above 0 (rather than at least `min`). */
  positive?: boolean;
  integer?: boolean;
  width?: number;
  title?: string;
}) {
  const [text, setText] = useState(value === undefined ? "" : String(value));
  // Follow changes made elsewhere, keeping what's being typed (as NumberField does).
  const [shown, setShown] = useState(value);
  const parse = (t: string): number | undefined | null => {
    if (t.trim() === "") return undefined;
    const v = Number(t);
    return Number.isFinite(v) && (!integer || Number.isInteger(v)) && v >= min && (!positive || v > 0) ? v : null;
  };
  if (value !== shown) {
    setShown(value);
    if (parse(text) !== value) setText(value === undefined ? "" : String(value));
  }
  const valid = parse(text) !== null;
  const limits = `${integer ? "a whole number" : "a number"}${positive ? " above 0" : min > -Infinity ? `, at least ${min}` : ""}; empty: ${placeholder}`;
  return (
    <Field
      label={label}
      width={width}
      inputMode={integer && min >= 0 ? "numeric" : "decimal"}
      placeholder={placeholder}
      value={text}
      error={!valid}
      help={valid ? undefined : limits}
      title={title}
      onChange={(e) => {
        setText(e.target.value);
        const v = parse(e.target.value);
        if (v !== null) onChange(v);
      }}
      onBlur={() => setText(value === undefined ? "" : String(value))}
    />
  );
}
