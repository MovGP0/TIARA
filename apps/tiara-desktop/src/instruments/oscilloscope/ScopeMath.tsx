import { useState } from "react";
import { fit, palette, sources, type Curve, type Result, type ScopeView } from "../scopeView";
import { Rsx } from "../Rsx";

import { binary, logic, operations } from "../scopeOperations";
import { filters, windows } from "../scopeSpectrum";

export interface ViewProps
{
  view: ScopeView;
  edit: (changes: Partial<ScopeView>) => void;
}

export function ScopeMath({ view, edit, results }: ViewProps & { results: Result[] })
{
  const [index, select] = useState(0);
  const curve = view.math[index], result = results[index];
  const change = (patch: Partial<Curve>) => edit({
    math: view.math.map((prior, i) => i === index ? { ...prior, ...patch } : prior),
  });
  type Command =
    | { type: "SelectCurveCommand"; index: number }
    | { type: "EditCurveCommand"; patch: Partial<Curve> }
    | { type: "EditPeaksCommand"; patch: Partial<Curve["peaks"]> }
    | { type: "FitCommand" };
  const op = curve.operation;
  const kind = logic.some(item => item === op) ? "Logic" : op === "AX + B" ? "Linear" :
    op === "Integral" || op === "Derivative" ? op : op === "FFT" ? "Fft" :
    filters.some(item => item === op) ? op.startsWith("Band") ? "Band" : "Filter" : "Simple";
  return <Rsx view="ScopeMath" snapshot={{
    index, curve, palette, windows, operations, kind, two: binary.some(item => item === op),
    enabled: view.math.map(c => c.enabled), references: view.references.map(r => r?.label),
    sources: sources.slice(0, 8 + index), unit: result.unit, error: result.error, available: !!result.values,
  }} send={(command: Command) => {
    switch (command.type) {
      case "SelectCurveCommand": return select(command.index);
      case "EditCurveCommand": return change(command.patch);
      case "EditPeaksCommand": return change({ peaks: { ...curve.peaks, ...command.patch } });
      case "FitCommand": if (result.values) { change(fit(result.values)); }
    }
  }} />;
}
