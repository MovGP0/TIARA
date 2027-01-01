import { Rsx } from "./Rsx";
import type { Curve, Result } from "./scopeView";

export function ScopeSpectrum({ curve, result, color }: { curve: Curve; result: Result; color: string })
{
  if (!result.spectrum) { return null; }
  const { label, start, stop, log, peaks } = curve;
  return <Rsx view="ScopeSpectrum" snapshot={{
    color, label, start, stop, log, peaks, unit: result.unit, ...result.spectrum,
  }} />;
}
