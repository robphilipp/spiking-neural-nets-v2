import { useState } from "react";
import { Field } from "@/components/kit";
import { PARTITIONS } from "../machines";

/** Text that applies when it's done: on leaving the field, or with Enter. While `problem` finds something wrong with it, the
 *  field shows that; left like that, it goes back to what it was. */
export function TextField({
  value,
  onDone,
  problem = () => null,
  title,
  ...field
}: {
  label: string;
  hideLabel?: boolean;
  width?: number;
  title?: string;
  value: string;
  onDone: (value: string) => void;
  problem?: (value: string) => string | null;
  placeholder?: string;
  className?: string;
  "data-testid"?: string;
}) {
  const [text, setText] = useState(value);
  const [shown, setShown] = useState(value);
  if (value !== shown) {
    setShown(value);
    setText(value);
  }
  const wrong = problem(text.trim());
  return (
    <Field
      hideLabel
      value={text}
      error={wrong !== null}
      title={wrong ?? title}
      onChange={(e) => setText(e.target.value)}
      onBlur={() => {
        // (What it's changed to comes back as `value`.)
        setText(value);
        if (wrong === null && text.trim() !== value) onDone(text.trim());
      }}
      onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
      {...field}
    />
  );
}

const shardsProblem = (text: string) => {
  const n = Number(text);
  return text === "" || (Number.isInteger(n) && n >= 1 && n <= PARTITIONS) ? null : `A whole number from 1 to ${PARTITIONS}, or empty for one per fast core`;
};

/** A machine's shards: a number, or empty (null) for one per fast core, which is then `fallback`. */
export function ShardsField({
  value,
  fallback,
  onChange,
  ...field
}: {
  label: string;
  hideLabel?: boolean;
  width?: number;
  value: number | null;
  fallback: number;
  onChange: (shards: number | null) => void;
  "data-testid"?: string;
}) {
  return (
    <TextField
      hideLabel={false}
      title="Worker threads. Empty: one per fast core of the machine"
      value={value === null ? "" : String(value)}
      problem={shardsProblem}
      onDone={(text) => onChange(text === "" ? null : Number(text))}
      placeholder={String(fallback)}
      {...field}
    />
  );
}
