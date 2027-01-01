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
  type MathCommand = { type: "FitCommand"; index: number } | { type: "ChangeCommand"; math: Curve[] };
  return <Rsx view="ScopeMath" snapshot={{
    math: view.math, palette, windows, operations, binary, logic, filters, sources,
    references: view.references.map(r => r?.label),
    results: results.map(r => ({ available: !!r.values, unit: r.unit, error: r.error })),
  }} send={(command: MathCommand) => {
    if (command.type === "ChangeCommand") { return edit({ math: command.math }); }
    const values = results[command.index].values;
    if (values) { edit({ math: view.math.map((c,i) => i === command.index ? { ...c, ...fit(values) } : c) }); }
  }} />;
}
