import type { Mode } from "./types.ts";

export const modeChoices: { value: Mode; label: string }[] = [
  { value: "single", label: "Single" },
  { value: "temperatureStepping", label: "Temperature stepping" },
  { value: "parameterStepping", label: "Parameter stepping" },
  { value: "worstCase", label: "Worst Case" },
  { value: "monteCarlo", label: "Monte Carlo" },
];

export function listControls(rows: number)
{
  return { canAdd: rows < 1000, canRemove: rows > 2, canClose: rows > 1 };
}
