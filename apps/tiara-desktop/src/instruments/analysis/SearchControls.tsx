import { Rsx } from "../Rsx";
import type { ScopeSettings } from "../scopeTypes";
import type { Timing, Slope } from "../scopeTrigger";
import { Entry, formatted, Source } from "./Fields";
import { find, fromTrigger, toTrigger, valid, type Search } from "./search";
import type { Session } from "./session";
import type { Signal } from "./measurements";

export function SearchControls({ model, traces, settings, change, stopped, replay }: {
  model: Session; traces: (Signal | undefined)[]; settings: ScopeSettings;
  change: (settings: ScopeSettings) => void; stopped: boolean; replay: boolean;
})
{
  const { search: q, update } = model;
  const { pulse } = q;
  const trace = traces[q.source];
  const step = trace?.step ?? 1e-12;
  const set = (next: Partial<Search>) => update(() => { model.search = { ...q, ...next }; model.hit = 0; });
  const matches = stopped ? find(trace, q) : [];
  const selected = Math.min(model.hit, matches.length - 1);
  const hit = matches[selected];
  const go = (n: number) => update(() => { model.hit = n; });
  const imported = fromTrigger(settings.trigger, !!pulse);
  const trigger = toTrigger(q, settings.trigger, step);
  const interval = Math.max(step, settings.secondsPerDiv);
  function comparison(test: Timing["test"])
  {
    set({ pulse: test === "less" ? { test, upper: interval } : test === "greater" ?
      { test, lower: interval } : { test, lower: interval, upper: interval * 2 } });
  }
  type SearchCommand = { type: "FindCommand"; pulse: boolean } | { type: "SlopeCommand"; slope: Slope }
    | { type: "WidthCommand"; test: Timing["test"] }
    | { type: "PreviousCommand" | "NextCommand" | "ImportCommand" | "ExportCommand" };
  function send(command: SearchCommand)
  {
    switch (command.type)
    {
      case "FindCommand": set(command.pulse ? { pulse: { test: "less", upper: interval },
        slope: q.slope === "either" ? "rising" : q.slope } : { pulse: undefined }); break;
      case "SlopeCommand": set({ slope: command.slope }); break;
      case "WidthCommand": comparison(command.test); break;
      case "PreviousCommand": go(selected - 1); break;
      case "NextCommand": go(selected + 1); break;
      case "ImportCommand": if (imported) { set(imported); } break;
      case "ExportCommand": if (trigger) { change({ ...settings, trigger }); } break;
    }
  }
  return <Rsx view="AnalysisSearch" snapshot={{
    slope: q.slope, filter: pulse?.test, stopped, captured: !!trace, replay, math: q.source >= 4,
    invalid: pulse && !valid(pulse, step) ? formatted(step, "s") : null,
    count: matches.length, selected: selected + 1, canImport: !!imported, canExport: stopped && !!trigger && !replay,
    hit: hit && (hit.edge === "rising" ? "↑ " : "↓ ") + formatted(hit.seconds, "s") +
      (hit.width !== undefined ? " · Width " + formatted(hit.width, "s") : ""),
  }} send={send} slots={{
    source: <Source label="Search source" value={q.source} traces={traces} set={source => set({ source })} />,
    level: <Entry label="Search level" value={q.level} unit={trace?.unit ?? "V"} set={level => set({ level })} />,
    min: pulse?.lower !== undefined && <Entry label="Min width" value={pulse.lower} unit="s"
      set={lower => set({ pulse: { ...pulse, lower } })} />,
    max: pulse?.upper !== undefined && <Entry label="Max width" value={pulse.upper} unit="s"
      set={upper => set({ pulse: { ...pulse, upper } })} />,
  }} />;
}
