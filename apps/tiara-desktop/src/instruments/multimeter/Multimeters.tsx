import { meter_panel, meter_change, meter_connections, meter_live } from "../../wasm.ts";
import { Rsx } from "../Rsx";
import { useEffect, useMemo, useState } from "react";
import type { Snapshot } from "../../types";
import { connections, InstrumentLeads, voltageChannels, useLeads } from "../InstrumentLeads";
import { useControlledInstrument } from "../InstrumentProvider";
import { useUnit } from "../DeviceContext";
import { useInstrumentPreferences } from "../useInstrumentPreferences";
import { InstrumentWindow } from "../controls/InstrumentPanel";
import { Indicator, PanelKey } from "../controls/PanelControls";
import type { MultimeterSettings } from "../preferenceTypes";
import { VoltageInput } from "../VoltageInput";
import { CurveTracer, useCharacteristicSession } from "./CurveTracer";
import type { Channel } from "../types";
import { MeterAcquisition } from "./MeterAcquisition";
import { MeterMath } from "./MeterMathControls";
import type { References } from "../meterMath";
import "./multimeter.css";

type Preferences = Extract<ReturnType<typeof useInstrumentPreferences<"multimeter">>, { settings: MultimeterSettings }>;
type Acquisition = "impedance" | "waveform";
type Bench = {
  branch: string; settings: MultimeterSettings; refs: References; tracing: boolean;
  tolerance: NonNullable<MultimeterSettings["readingHold"]>; armed: boolean; paused: boolean;
};
type BenchResponse = { state: Bench; effects: { release: boolean; revise: boolean; save: boolean } };
type ConnectionResponse = { initial: MultimeterSettings; channels: Channel[]; panel: object; acquisition: Acquisition };

export function Multimeters({ sheet, focusRequest, onClose, slot, add }: {
  sheet: Snapshot; focusRequest: object; onClose: () => void; slot: number; add?: () => void;
})
{
  return <InstrumentWindow frame="dmm-bench" device="multimeter" slot={slot} name={"Multimeter " + slot}
    focusRequest={focusRequest} onClose={onClose}>
    {prefs => <Panel slot={slot} sheet={sheet} prefs={prefs} add={add} />}
  </InstrumentWindow>;
}

function Panel({ sheet, prefs, add, slot }: { slot: number; sheet: Snapshot; prefs: Preferences; add?: () => void })
{
  const nodes = useMemo(() => connections(sheet), [sheet]);
  const [probes, connect] = useLeads([{ positive: "", reference: "ground" }, { positive: "", reference: "" }]);
  const [trigger, setTrigger] = useState<MultimeterSettings["trigger"]>();
  const [held, hold] = useState(false);
  const [retry, refresh] = useState(0);
  const session = useCharacteristicSession();
  const unit = useUnit();
  const runtime = unit?.runtime;
  const [state, update] = useState<Bench>(() => JSON.parse(meter_panel(JSON.stringify({
    settings: prefs.settings, refs: runtime?.meterReferences,
  }))));
  const { settings, refs, paused, tracing } = state;
  function send(command: { type: string; value?: unknown }) {
    if (command.type === "AddCommand") return add?.();
    const response: BenchResponse = JSON.parse(meter_change(JSON.stringify(state), JSON.stringify(command)));
    const { effects, state: next } = response;
    if (effects.release) hold(false);
    if (effects.revise && runtime) runtime.meterReferences = next.refs;
    if (effects.save) prefs.save(() => next.settings);
    update(next);
  }
  const kelvin = settings.mode === "kelvin";
  const { panel, channels, acquisition, initial }: ConnectionResponse = JSON.parse(meter_connections(JSON.stringify({
    state, trigger, terminals: voltageChannels(nodes, kelvin ? probes : [probes[0]]),
    meters: sheet.quickMeters ?? [], parts: sheet.parts.map(({ id, label }) => ({ id, label })),
    pins: unit?.part.pins.length, held, canAdd: !!add,
  })));
  const circuit = useMemo(() => JSON.stringify([retry, sheet.parts, sheet.wires, sheet.netNames, sheet.virtualLabels, sheet.notes]), [sheet, retry]);

  if (tracing) return <CurveTracer session={session} back={() => send({ type: "ReturnCommand" })} />;
  return <Rsx view="Multimeter" snapshot={panel} send={send} slots={{
    live: !paused && <Live slot={slot} refs={refs} revise={value => send({ type: "ReferenceCommand", value })}
      acquisition={acquisition} channels={channels} setTrigger={setTrigger}
      settings={initial}
      disarm={() => send({ type: "DisarmCommand" })} circuit={circuit} onHeld={hold} retry={() => refresh(retry + 1)} />,
    leads: kelvin ? <InstrumentLeads nodes={nodes} probes={probes} selected={0} label="Force HI" reference="Force LO" change={connect} /> :
      <InstrumentLeads nodes={nodes} probes={[probes[0]]} selected={0} label="HI" reference="LO"
        change={next => connect([next[0], probes[1]])} />,
    sense: <InstrumentLeads nodes={nodes} probes={probes} selected={1} label="Sense HI" reference="Sense LO" change={connect} />,
    voltage: <VoltageInput ideal={!!settings.ideal} megohms={1} disabled={held} change={value => send({ type: "IdealCommand", value })} />,
  }} />;
}

function Live({ acquisition, channels, settings, circuit, onHeld, disarm, retry, refs, revise, slot, setTrigger }: {
  setTrigger: (next: NonNullable<MultimeterSettings["trigger"]>) => void;
  slot: number; disarm: () => void;
  refs: References; revise: (next: References) => void;
  acquisition: Acquisition; channels: Channel[]; settings: MultimeterSettings; circuit: string; onHeld: (held: boolean) => void; retry: () => void;
})
{
  const [error, report] = useState("");
  const { view, hold, statistics, triggerMeter } = useControlledInstrument({ mode: { type: acquisition },
    meter: { initial: settings, circuit }, channels, frames: 1, stepPs: 1 });
  const meter = view.state === "live" ? view.device.meter : undefined;
  useEffect(() => onHeld(!!meter?.held), [onHeld, meter?.held]);
  const reading = meter?.reading;
  if (view.state === "error")
  {
    return <><Indicator state="error" detail={view.message} /><PanelKey onPress={retry}>Retry</PanelKey></>;
  }
  return <Rsx view="MultimeterLive" snapshot={JSON.parse(meter_live(JSON.stringify({
    settings, refs, connected: !!channels.length, reading, held: !!meter?.held,
    secondary: meter?.secondary, continuity: meter?.continuity, error,
  })))} send={async () => {
    try { await hold(1, !meter?.held); if (meter?.held) { disarm(); } report(""); }
    catch (why) { report(why instanceof Error ? why.message : String(why)); }
  }} slots={{
    math: <MeterMath secondary={settings.secondary} slot={slot} refs={refs} change={revise} held={!!meter?.held}
      statistics={meter?.statistics} control={async action =>
      {
        try { await statistics(action); report(""); }
        catch (why) { report(why instanceof Error ? why.message : String(why)); }
      }}
      reading={channels.length && meter?.settings.mode === settings.mode ? reading : undefined} />,
    acquisition: <MeterAcquisition settings={settings} meter={meter} change={setTrigger} trigger={async arm =>
    {
      try { await triggerMeter(arm); report(""); }
      catch (why) { report(why instanceof Error ? why.message : String(why)); }
    }}/>
  }} />;
}
