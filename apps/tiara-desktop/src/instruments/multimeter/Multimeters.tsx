import { Rsx } from "../Rsx";
import { useEffect, useMemo, useState } from "react";
import type { Snapshot } from "../../types";
import { connections, InstrumentLeads, voltageChannels, useLeads } from "../InstrumentLeads";
import { useControlledInstrument } from "../InstrumentProvider";
import { useUnit } from "../DeviceContext";
import { useInstrumentPreferences } from "../useInstrumentPreferences";
import { InstrumentPanel } from "../controls/InstrumentPanel";
import { Indicator, PanelKey } from "../controls/PanelControls";
import { readingText } from "../controls/units";
import type { MultimeterSettings } from "../preferenceTypes";
import { VoltageInput } from "../VoltageInput";
import { CurveTracer, useCharacteristicSession } from "./CurveTracer";
import type { Channel } from "../types";
import { MeterAcquisition, Integer, secondaries } from "./MeterAcquisition";
import { MeterMath } from "./MeterMathControls";
import { derivedReading, resetReferences, type References } from "../meterMath";
import "./multimeter.css";

type Preferences = Extract<ReturnType<typeof useInstrumentPreferences<"multimeter">>, { settings: MultimeterSettings }>;
type Mode = MultimeterSettings["mode"];
const modes: Record<Mode, string> = {
  dcVolts: "DCV", acVolts: "ACV", dcAmperes: "DCI", acAmperes: "ACI",
  resistance: "Ω", kelvin: "4W Ω", continuity: "Cont", capacitance: "CAP",
  frequency: "Hz", period: "Period", diode: "Diode",
};

function passive(mode: Mode)
{
  return mode === "diode" || mode === "resistance" || mode === "kelvin" || mode === "continuity" || mode === "capacitance";
}

export function Multimeters({ sheet, focusRequest, onClose, slot, add }: {
  sheet: Snapshot; focusRequest: object; onClose: () => void; slot: number; add?: () => void;
})
{
  return <div className="dmm-bench">
    <InstrumentPanel name={"Multimeter " + slot} label={"Simulated multimeter " + slot}
      model="Simulated" focusRequest={focusRequest} closeLabel={"Close multimeter " + slot} dismissOnEscape collapsible
      onClose={onClose}>
      <Multimeter slot={slot} sheet={sheet} add={add} />
    </InstrumentPanel>
  </div>;
}

function Multimeter({ slot, sheet, add }: { slot: number; sheet: Snapshot; add?: () => void })
{
  const prefs = useInstrumentPreferences("multimeter", slot);
  if (prefs.state === "loading") { return <Indicator state="connecting" />; }
  if (prefs.state === "error")
  {
    return <><Indicator state="error" detail={prefs.message} /><PanelKey onPress={prefs.reload}>Reload</PanelKey></>;
  }
  return <Panel slot={slot} sheet={sheet} prefs={prefs} add={add} />;
}

function Panel({ sheet, prefs, add, slot }: { slot: number; sheet: Snapshot; prefs: Preferences; add?: () => void })
{
  const nodes = useMemo(() => connections(sheet), [sheet]);
  const [probes, connect] = useLeads([{ positive: "", reference: "ground" }, { positive: "", reference: "" }]);
  const [branch, choose] = useState("");
  const [settings, configure] = useState(prefs.settings);
  const [trigger, setTrigger] = useState<MultimeterSettings["trigger"]>();
  const [armed, arm] = useState(false);
  const [tolerance, selectTolerance] = useState<NonNullable<MultimeterSettings["readingHold"]>>("0.1%");
  const [paused, pause] = useState(false);
  const [held, hold] = useState(false);
  const [retry, refresh] = useState(0);
  const [tracing, showTracer] = useState(false);
  const session = useCharacteristicSession();
  const { mode } = settings;
  const unit = useUnit();
  const runtime = unit?.runtime;
  const legacy = unit && unit.part.pins.length < 4;
  const kelvin = mode === "kelvin";
  const [refs, setRefs] = useState(() => runtime?.meterReferences?.mode === mode
    ? runtime.meterReferences : resetReferences(mode));
  function revise(next: References)
  {
    if (runtime) { runtime.meterReferences = next; }
    setRefs(next);
  }
  function change(next: MultimeterSettings)
  {
    if (next.mode !== mode)
    {
      arm(false);
      revise(resetReferences(next.mode));
      next = { ...next, secondary: undefined };
    }
    else if (next.secondary && (refs.operation === "limits" ||
      (next.secondary !== mode && refs.operation !== "relative" && refs.operation !== "off")))
    {
      revise({ ...refs, operation: "off" });
    }
    configure(next);
    prefs.save(() => next);
  }
  const current = mode === "dcAmperes" || mode === "acAmperes";
  const needsCurrent = current || settings.secondary === "dcAmperes" || settings.secondary === "acAmperes";
  const needsVoltage = !current || settings.secondary === "dcVolts" || settings.secondary === "acVolts";
  const meters = sheet.quickMeters?.filter(m => m.device === "ammeter") ?? [];
  const meter = meters.find(m => String(m.id) === branch);
  const terminals = voltageChannels(nodes, kelvin ? probes : [probes[0]]);
  const series: Channel | undefined = meter && !meter.error
    ? { number: current ? 1 : 2, port: { type: "current", meter: meter.id } } : undefined;
  const channels: Channel[] = needsCurrent
    ? !series ? [] : !needsVoltage ? [series] : !terminals.length ? []
    : current ? [series, { number: 2, port: terminals[0].port }] : [terminals[0], series]
    : kelvin && terminals.length !== 2 ? [] : terminals;
  const circuit = useMemo(() => JSON.stringify([retry, sheet.parts, sheet.wires, sheet.netNames, sheet.virtualLabels, sheet.notes]), [sheet, retry]);

  if (tracing) { return <CurveTracer session={session} back={() => showTracer(false)} />; }
  type PanelCommand = { type: "ModeCommand"; value: Mode } | { type: "SecondaryCommand"; value: Mode | "" }
    | { type: "InputCommand"; value: "ideal" | "high" | "realistic" }
    | { type: "RangeCommand"; value: MultimeterSettings["dcHighRange"] }
    | { type: "ToleranceCommand"; value: typeof tolerance }
    | { type: "BranchCommand"; value: string }
    | { type: "FilterCommand" | "ArmCommand" | "TracerCommand" | "AddCommand" | "PauseCommand" };
  function send(command: PanelCommand)
  {
    switch (command.type)
    {
      case "ModeCommand": if (mode !== command.value) { change({ ...settings, mode: command.value }); } break;
      case "SecondaryCommand": change({ ...settings, secondary: command.value || undefined }); break;
      case "InputCommand":
        change({ ...settings, ideal: command.value === "ideal",
          dcHighRange: command.value === "high" ? settings.dcHighRange ?? "2V" :
            command.value === "ideal" ? settings.dcHighRange : undefined });
        break;
      case "RangeCommand": change({ ...settings, dcHighRange: command.value }); break;
      case "ToleranceCommand": selectTolerance(command.value); break;
      case "BranchCommand": choose(command.value); break;
      case "FilterCommand": change({ ...settings, acFilter: !settings.acFilter }); break;
      case "ArmCommand": arm(!armed); break;
      case "TracerCommand": arm(false); showTracer(true); break;
      case "AddCommand": add?.(); break;
      case "PauseCommand": hold(false); arm(false); pause(!paused); break;
    }
  }
  const hint = !needsVoltage || passive(mode) ? current ? meter?.error || (meter ? "Series current" : "Choose a schematic ammeter.") :
    kelvin ? channels.length ? "1 mA · unpowered resistors" : "Connect both force and sense pairs." :
    mode === "diode" ? "1 mA · HI to anode, LO to cathode" :
    mode === "capacitance" ? "1 kHz · isolated, discharged capacitors" : "Use an unpowered passive circuit." : null;
  const threshold = settings.continuityOhms ?? 10;
  return <Rsx view="Multimeter" snapshot={{
    modes: Object.entries(modes), mode, paused, held, armed, tolerance, canAdd: !!add, hint,
    needsCurrent, needsVoltage, branch, legacy: !!legacy, threshold, filter: !!settings.acFilter,
    meters: meters.map(m => [String(m.id), sheet.parts.find(part => part.id === m.id)?.label || "Ammeter " + m.id]),
    secondary: settings.secondary ?? "", choices: secondaries(mode).map(m => [m, modes[m]]),
    dc: mode === "dcVolts" || current && settings.secondary === "dcVolts",
    filterable: [mode, settings.secondary].some(m => m === "dcVolts" || m === "dcAmperes"),
    input: settings.ideal ? "ideal" : settings.dcHighRange ? "high" : "realistic", range: settings.dcHighRange,
  }} send={send} slots={{
    live: !paused && <Live slot={slot} refs={refs} revise={revise} channels={channels} setTrigger={setTrigger}
      settings={{ ...settings, trigger, readingHold: armed ? tolerance : undefined }}
      disarm={() => arm(false)} circuit={circuit} onHeld={hold} retry={() => refresh(retry + 1)} />,
    threshold: <Integer label="Threshold (Ω)" value={threshold} min={1} disabled={held}
      save={continuityOhms => change({ ...settings, continuityOhms })} />,
    leads: kelvin ? <InstrumentLeads nodes={nodes} probes={probes} selected={0} label="Force HI" reference="Force LO" change={connect} /> :
      <InstrumentLeads nodes={nodes} probes={[probes[0]]} selected={0} label="HI" reference="LO"
        change={next => connect([next[0], probes[1]])} />,
    sense: <InstrumentLeads nodes={nodes} probes={probes} selected={1} label="Sense HI" reference="Sense LO" change={connect} />,
    voltage: <VoltageInput ideal={!!settings.ideal} megohms={1} disabled={held} change={ideal => change({ ...settings, ideal })} />,
  }} />;
}

// Manual DC bands allow 20% headroom except the highest. Keep the actual reading visible.
const dcLimits = { "200mV": 0.24, "2V": 2.4, "20V": 24, "200V": 240, "1000V": 1000 };

function Live({ channels, settings, circuit, onHeld, disarm, retry, refs, revise, slot, setTrigger }: {
  setTrigger: (next: NonNullable<MultimeterSettings["trigger"]>) => void;
  slot: number; disarm: () => void;
  refs: References; revise: (next: References) => void;
  channels: Channel[]; settings: MultimeterSettings; circuit: string; onHeld: (held: boolean) => void; retry: () => void;
})
{
  const [error, report] = useState("");
  const { view, hold, statistics, triggerMeter } = useControlledInstrument({ mode: { type: passive(settings.mode) ? "impedance" : "waveform" },
    meter: { initial: settings, circuit }, channels, frames: 1, stepPs: 1 });
  const meter = view.state === "live" ? view.device.meter : undefined;
  useEffect(() => onHeld(!!meter?.held), [onHeld, meter?.held]);
  const reading = meter?.reading;
  const processed = settings.secondary === settings.mode && reading?.type === "value" ? derivedReading(refs, reading) : undefined;
  const primary = processed && "value" in processed && Number.isFinite(processed.value)
    ? refs.operation === "relative" ? "REL " + readingText(processed.value, processed.unit) :
      Number(processed.value.toFixed(5)) + " " + processed.unit : undefined;
  const ac = settings.mode === "acVolts" || settings.mode === "acAmperes";
  if (view.state === "error")
  {
    return <><Indicator state="error" detail={view.message} /><PanelKey onPress={retry}>Retry</PanelKey></>;
  }
  const state = !channels.length || reading?.type === "open" ? "disconnected" : meter?.held ? "held" :
    !reading || reading.type === "waiting" ? "connecting" : "live";
  const secondary = settings.secondary && modes[settings.secondary] + " · " + (meter?.secondary?.type === "value"
    ? readingText(meter.secondary.value, meter.secondary.unit) : meter?.secondary?.type === "open" ? "Open" : "—");
  const hint = settings.mode === "diode" ?
    !channels.length ? "Connect an isolated generic diode" : reading?.type === "open" ? "No conduction · open or reversed" :
    reading?.type === "value" ? reading.value === 0 ? "Shorted leads" : "Forward drop at 1 mA" : "Waiting for diode test" :
    settings.mode === "continuity" ?
    !channels.length ? "Disconnected leads" : reading?.type === "open" ? "Open circuit" :
    meter?.continuity ? (meter.continuity.connected ? "Continuity" : "No continuity") +
      " · " + readingText(meter.continuity.testVolts, "V") + " at 1 mA" : "Testing…" : null;
  return <Rsx view="MultimeterLive" snapshot={{
    state, detail: modes[settings.mode] + (ac ? " · AC RMS" : ""), valid: reading?.type === "value",
    held: !!meter?.held, secondary, hint, error,
    above: settings.mode === "dcVolts" && !settings.readingHold && !settings.ideal && !!settings.dcHighRange
      && reading?.type === "value" && Math.abs(reading.value) > dcLimits[settings.dcHighRange],
    value: reading?.type === "value" ? primary ?? readingText(reading.value, reading.unit) :
      reading?.type === "open" || !channels.length ? "Open" : "—",
    waiting: (settings.mode === "frequency" || settings.mode === "period") && reading?.type === "waiting",
  }} send={async () => {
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
