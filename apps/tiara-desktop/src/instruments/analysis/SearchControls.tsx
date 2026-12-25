import { PanelKey } from "../controls/PanelControls";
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
  return <>
    <div className="sa-grid">
      <Source label="Search source" value={q.source} traces={traces} set={source => set({ source })} />
      <label>Find<select value={pulse ? "pulse" : "edge"} onChange={event => set(event.target.value === "edge" ?
        { pulse: undefined } : { pulse: { test: "less", upper: interval }, slope: q.slope === "either" ? "rising" : q.slope })}>
        <option value="edge">Edge</option><option value="pulse">Pulse width</option>
      </select></label>
      <label>{pulse ? "Polarity" : "Direction"}<select value={q.slope} onChange={event => set({ slope: event.target.value as Slope })}>
        <option value="rising">{pulse ? "Positive" : "Rising"}</option>
        <option value="falling">{pulse ? "Negative" : "Falling"}</option>
        {!pulse && <option value="either">Either</option>}
      </select></label>
      <Entry label="Search level" value={q.level} unit={trace?.unit ?? "V"} set={level => set({ level })} />
      {pulse && <>
        <label>Width filter<select value={pulse.test} onChange={event => comparison(event.target.value as Timing["test"])}>
          <option value="less">Less than</option><option value="greater">Greater than</option>
          <option value="inside">Inside</option>
        </select></label>
        {pulse.lower !== undefined && <Entry label="Min width" value={pulse.lower} unit="s" set={lower => set({ pulse: { ...pulse, lower } })} />}
        {pulse.upper !== undefined && <Entry label="Max width" value={pulse.upper} unit="s" set={upper => set({ pulse: { ...pulse, upper } })} />}
      </>}
    </div>
    {!stopped ? <small>Stop the sweep to search a capture.</small> : !trace ? <small>No captured samples for this source.</small> :
      pulse && !valid(pulse, step) ? <small role="alert">Order limits between one sample ({formatted(step, "s")}) and 10 s.</small> :
      <div className="sa-result">
        <output>{hit ? "Match " + (selected + 1) + " of " + matches.length : "No matches"}</output>
        {hit && <>
          <span>{hit.edge === "rising" ? "↑" : "↓"} {formatted(hit.seconds, "s")}
            {hit.width !== undefined && " · Width " + formatted(hit.width, "s")}</span>
          <div className="sa-grid">
            <PanelKey disabled={!selected} onPress={() => go(selected - 1)}>Previous hit</PanelKey>
            <PanelKey disabled={selected === matches.length - 1} onPress={() => go(selected + 1)}>Next hit</PanelKey>
          </div>
        </>}
      </div>}
    <small>Times relative to trigger or record centre. Pulse markers show the trailing edge. Width bounds are strict.</small>
    <div className="sa-grid">
      <PanelKey disabled={!imported} onPress={() => imported && set(imported)}>From trigger</PanelKey>
      <PanelKey disabled={!stopped || !trigger || replay} onPress={() => trigger && change({ ...settings, trigger })}>To trigger</PanelKey>
    </div>
    {!imported && <small>Match the trigger and search types. Import requires DC coupling with noise rejection off.</small>}
    {q.source >= 4 && <small>Math traces cannot drive a trigger.</small>}
    {replay && <small>Exit replay to edit the trigger.</small>}
  </>;
}
