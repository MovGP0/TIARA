import { readingText } from "../controls/units";
import type { ViewProps } from "./ScopeMath";
import { type Screen, standardScreen, zoomSettings } from "../scopeProjection";
import { origin, palette, path, xyPath, type Result, type ScopeView } from "../scopeView";
import { useScopeSession } from "../scopeSession";
import { Rsx } from "../Rsx";
import { useTraces } from "./ScopeTraces";
import type { Scope, ScopeSettings } from "../scopeTypes";

export function ScreenTools({ view, edit, roll, segments }: ViewProps & { roll: boolean; segments: boolean })
{
  const { screen } = view;
  const session = useScopeSession();
  const set = (patch: Partial<Screen>) => edit({ screen: { ...screen, ...patch } });
  type Command =
    | { type: "ScreenCommand"; patch: Partial<Screen> }
    | { type: "AxisCommand"; patch: Partial<ScopeView["xy"]> }
    | { type: "RestoreLayoutCommand" | "ClearTrailsCommand" };
  return <Rsx view="ScopeScreen" snapshot={{
    screen, xy: view.xy, roll, segments,
    persistence: [0, 0.001, 0.01, 0.1, 1, 10, -1].map(n => [n, n < 0 ? "Infinite" : n ? readingText(n, "s") : "Off"]),
  }} send={(command: Command) => {
    switch (command.type) {
      case "ScreenCommand": return set(command.patch.anchor ? { ...command.patch, pan: 0 } : command.patch);
      case "AxisCommand": return edit({ xy: { ...view.xy, ...command.patch } });
      case "RestoreLayoutCommand":
        return set({ main: true, sideXY: false, mathPane: false, table: false, zoom: 1, height: standardScreen.height });
      case "ClearTrailsCommand": session.history = {}; return set({});
    }
  }} />;
}

export function ExtraPanes({ view, results, settings, scope, zoom }: {
  view: ScopeView; results: Result[]; settings: ScopeSettings; scope?: Scope; zoom?: [number, number];
})
{
  const { screen, xy, math } = view;
  const record = scope?.capture;
  const height = screen.height;
  const active = results.some(r => r.values);
  const enlarged = record && zoom ? zoomSettings(record, settings, zoom) : undefined;
  const samples = useTraces({ capture: enlarged ? record : undefined, settings: enlarged ?? settings, screen });
  return <Rsx view="ScopePanes" snapshot={{
    height, samples, scale: enlarged && readingText(enlarged.secondsPerDiv, "s"),
    xy: screen.sideXY ? { x: xy.x + 1, y: xy.y + 1, d: xyPath(record, xy, settings.channels) ?? "" } : undefined,
    math: screen.mathPane ? { scale: active ? readingText(settings.secondsPerDiv, "s") : undefined,
      traces: record ? results.flatMap(({ values }, i) => values ? [{
        color: palette[i],
        d: path(values.length, j => 500 + 100 * (settings.positionDiv + (j * record.stepSeconds - origin(record, values.length)) / settings.secondsPerDiv),
          j => 400 - 100 * (values[j] + math[i].offset) / math[i].scale),
      }] : []) : [],
    } : undefined,
    table: screen.table ? record?.channels.flatMap((t, i) => {
      if (!t) { return []; }
      const m = t.measurements;
      return [{ label: settings.channels[i].label || "CH" + (i + 1),
        cells: [m.minVolts, m.maxVolts, m.meanVolts, m.rmsVolts, m.frequencyHz].map((v,j) =>
          v == null ? "—" : readingText(v, j === 4 ? "Hz" : settings.channels[i].unit ?? "V")),
      }];
    }) ?? [] : undefined,
  }} />;
}
