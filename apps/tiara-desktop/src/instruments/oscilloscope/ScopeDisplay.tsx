import { Rsx } from "../Rsx";
import { useAnalysisOverlay } from "../analysis/ScopeAnalysis";
import { useScopeSession } from "../scopeSession";
import type { Scope, ScopeSettings, Vertical } from "../scopeTypes";
import { analysisInputs, sampleX, palette, type Result, type ScopeView } from "../scopeView";

export const colors = ["ch1", "ch2", "ch3", "ch4"] as const;

// Analysis overlays share the main graticule's coordinate system.
const x = (div: number) => 500 + div * 100;
const row = (value: number, channel: Vertical) => 400 - (value + channel.offsetVolts) * 100 / channel.voltsPerDiv;

export function ScopeDisplay({ settings, scope, selected, view, results, zoom }: {
  zoom?: [number, number];
  view: ScopeView; results: Result[];
  settings: ScopeSettings; scope?: Scope; selected: number;
})
{
  const session = useScopeSession();
  const capture = scope?.capture;
  const overlay = useAnalysisOverlay({
    scope, settings, x: capture ? sampleX(capture, settings) : x, row, zoom, ...analysisInputs(view, results),
  });
  return <Rsx view="ScopeDisplay" snapshot={{
    settings, selected, screen: view.screen, xy: view.xy, zoom, palette,
    session: session.id, generation: session.generation,
    roll: settings.acquisition?.mode === "roll", replay: scope?.frames?.selected != null,
    capture, stored: scope?.stored, overlay,
    references: view.references.map(ref => ref?.enabled ? ref : null),
    math: view.math.map(({ enabled, label, scale, offset }, i) => {
      const { values, unit, error } = results[i];
      return enabled ? { label, scale, offset, values, unit, error } : null;
    }),
  }} />;
}
