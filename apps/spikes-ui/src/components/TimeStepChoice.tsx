import { Choice } from "./kit";

/** The steps to choose from, ms (a project file can have others). */
const STEPS = [0.05, 0.1, 0.2, 0.5];

const HELP =
  "Computes all neurons together in short steps of time, instead of taking each signal at its exact time. A large network in which all neurons are active runs several times as fast, a small or quiet one slower. A spike comes up to about a step earlier or later; with 0.1 ms, rates stay the same to a percent or two. Applies when the network is built.";

/** Chooses the time step that networks are built with (see `RunSettings.timeStepMs`). */
export function TimeStepChoice({ value, onChange, disabled }: { value: number | null; onChange: (ms: number | null) => void; disabled?: boolean }) {
  const steps = value && !STEPS.includes(value) ? [...STEPS, value].sort((a, b) => a - b) : STEPS;
  const options = [
    { value: "file", label: "As in the file" },
    { value: "0", label: "None (exact)" },
    ...steps.map((ms) => ({ value: String(ms), label: `${ms} ms` })),
  ];
  return (
    <Choice
      label="Time step"
      title={HELP}
      width={130}
      value={value === null ? "file" : String(value)}
      options={options}
      onChange={(v) => onChange(v === "file" ? null : Number(v))}
      disabled={disabled}
      testId="time-step"
    />
  );
}
