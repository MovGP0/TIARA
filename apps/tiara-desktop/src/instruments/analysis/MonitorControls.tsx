import { PanelKey } from "../controls/PanelControls";
import { quantity } from "../controls/units";
import type { Scope } from "../scopeTypes";
import { gateSeconds, voltage, type Dvm, type Counter } from "./monitor";
import { Entry, formatted, Source } from "./Fields";
import type { Session } from "./session";

export function Monitor({ model, batch }: { model: Session; batch: Scope["monitor"] })
{
  const { dvm, counter, gate, useDvm, useCounter, update } = model;
  const reading = voltage(batch, dvm);
  const set = (next: Partial<Counter>) => update(() => { Object.assign(counter, next); gate.reset(batch); });
  const result = !batch?.channels[counter.source]?.length ? "Waiting for samples" :
    counter.mode === "total" ? gate.count + " edges" :
      !gate.period ? "Waiting for full periods" : counter.mode === "frequency" ?
        quantity(1 / gate.period, "Hz", counter.digits) : quantity(gate.period, "s", counter.digits);

  return <>
    <small>Samples the raw voltage inputs independently, even while the sweep is stopped.</small>
    <div className="sa-grid">
      <PanelKey pressed={useDvm} onPress={() => update(() => { model.useDvm = !useDvm; })}>DVM</PanelKey>
      <PanelKey pressed={useCounter} onPress={() => update(() => { model.useCounter = !useCounter; gate.reset(batch); })}>Counter</PanelKey>
    </div>
    {useDvm && <div className="sa-result">
      <div className="sa-grid">
        <Source label="DVM source" value={dvm.source} set={v => update(() => { dvm.source = v; })} />
        <label>Voltage<select value={dvm.mode} onChange={event => update(() => { dvm.mode = event.target.value as Dvm["mode"]; })}>
          <option value="mean">DC</option><option value="ac">AC RMS</option><option value="rms">AC+DC RMS</option>
        </select></label>
        <label>Alert when<select value={dvm.limits} onChange={event => update(() => { dvm.limits = event.target.value as Dvm["limits"]; })}>
          <option value="off">Off</option><option value="inside">Inside limits</option><option value="outside">Outside limits</option>
        </select></label>
        {dvm.limits !== "off" && <>
          <Entry label="Lower limit" value={dvm.low} unit="V" accept={n => n < dvm.high} set={n => update(() => { dvm.low = n; })} />
          <Entry label="Upper limit" value={dvm.high} unit="V" accept={n => n > dvm.low} set={n => update(() => { dvm.high = n; })} />
        </>}
      </div>
      <output data-alert={reading?.alert}>{reading ? formatted(reading.value, "V") : "Waiting for samples"}
        {reading?.alert && " · Limit alert"}</output>
      {dvm.limits !== "off" && <small>Inside includes both boundaries.</small>}
    </div>}
    {useCounter && <div className="sa-result">
      <div className="sa-grid">
        <Source label="Counter source" value={counter.source} set={source => set({ source })} />
        <label>Count<select value={counter.mode} onChange={event => set({ mode: event.target.value as Counter["mode"] })}>
          <option value="frequency">Frequency</option><option value="period">Period</option><option value="total">Totalize</option>
        </select></label>
        <Entry label="Edge level" value={counter.level} unit="V" set={level => set({ level })} />
        <label>Count edge<select value={counter.edge} onChange={event => set({ edge: event.target.value as Counter["edge"] })}>
          <option value="rising">Rising</option><option value="falling">Falling</option>
        </select></label>
        {counter.mode !== "total" && <label>Resolution<select value={counter.digits}
          onChange={event => set({ digits: Number(event.target.value) })}>
          {[3, 4, 5, 6].map(n => <option value={n} key={n}>{n} digits</option>)}
        </select></label>}
        <PanelKey onPress={() => update(() => gate.reset(batch))}>Clear count</PanelKey>
      </div>
      <output>{result}</output>
      {counter.mode !== "total" && <small>Simulation gate {formatted(gateSeconds(counter.digits), "s")} · {gate.count} edges total</small>}
    </div>}
  </>;
}
