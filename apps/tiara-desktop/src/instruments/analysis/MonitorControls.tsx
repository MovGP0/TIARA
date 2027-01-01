import { Rsx } from "../Rsx";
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

  type MonitorCommand = { type: "DvmCommand" | "CounterCommand" | "ClearCommand" }
    | { type: "VoltageCommand"; mode: Dvm["mode"] } | { type: "LimitCommand"; limits: Dvm["limits"] }
    | { type: "CountCommand"; mode: Counter["mode"] } | { type: "EdgeCommand"; edge: Counter["edge"] }
    | { type: "ResolutionCommand"; digits: number };
  function send(command: MonitorCommand)
  {
    switch (command.type)
    {
      case "DvmCommand": update(() => { model.useDvm = !useDvm; }); break;
      case "CounterCommand": update(() => { model.useCounter = !useCounter; gate.reset(batch); }); break;
      case "ClearCommand": update(() => gate.reset(batch)); break;
      case "VoltageCommand": update(() => { dvm.mode = command.mode; }); break;
      case "LimitCommand": update(() => { dvm.limits = command.limits; }); break;
      case "CountCommand": set({ mode: command.mode }); break;
      case "EdgeCommand": set({ edge: command.edge }); break;
      case "ResolutionCommand": set({ digits: command.digits }); break;
    }
  }
  return <Rsx view="AnalysisMonitor" send={send} snapshot={{
    useDvm, useCounter, voltage: dvm.mode, limits: dvm.limits, mode: counter.mode, edge: counter.edge, digits: counter.digits,
    reading: reading ? formatted(reading.value, "V") : "Waiting for samples", alert: !!reading?.alert,
    result, duration: formatted(gateSeconds(counter.digits), "s"), count: gate.count,
  }} slots={{
    dvm: <Source label="DVM source" value={dvm.source} set={v => update(() => { dvm.source = v; })} />,
    low: <Entry label="Lower limit" value={dvm.low} unit="V" accept={n => n < dvm.high} set={n => update(() => { dvm.low = n; })} />,
    high: <Entry label="Upper limit" value={dvm.high} unit="V" accept={n => n > dvm.low} set={n => update(() => { dvm.high = n; })} />,
    counter: <Source label="Counter source" value={counter.source} set={source => set({ source })} />,
    level: <Entry label="Edge level" value={counter.level} unit="V" set={level => set({ level })} />,
  }} />;
}
