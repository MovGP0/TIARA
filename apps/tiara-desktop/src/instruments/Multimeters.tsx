import { useEffect, useMemo, useState } from "react";
import type { Snapshot } from "../types";
import { connections, InstrumentLeads, voltageChannels, useLeads } from "./InstrumentLeads";
import { useControlledInstrument } from "./InstrumentProvider";
import { useUnit } from "./DeviceContext";
import { useInstrumentPreferences } from "./useInstrumentPreferences";
import { InstrumentPanel } from "./controls/InstrumentPanel";
import { Indicator, PanelKey } from "./controls/PanelControls";
import { readingText } from "./controls/units";
import type { MultimeterSettings } from "./preferenceTypes";
import { VoltageInput } from "./VoltageInput";
import { CurveTracer, useCharacteristicSession } from "./CurveTracer";
import type { Channel } from "./types";
import { MeterMath } from "./MeterMathControls";
import { resetReferences, type References } from "./meterMath";
import "./multimeter.css";

type Preferences = Extract<ReturnType<typeof useInstrumentPreferences<"multimeter">>, { settings: MultimeterSettings }>;
type Mode = MultimeterSettings["mode"];
const modes: Record<Mode, string> = {
  dcVolts: "DCV", acVolts: "ACV", dcAmperes: "DCI", acAmperes: "ACI",
  resistance: "Ω", kelvin: "4W Ω", continuity: "Cont", capacitance: "CAP",
  frequency: "Hz", period: "Period",
};

function passive(mode: Mode)
{
  return mode === "resistance" || mode === "kelvin" || mode === "continuity" || mode === "capacitance";
}

export function Multimeters({ sheet, focusRequest, onClose }: {
  sheet: Snapshot; focusRequest: object; onClose: () => void;
})
{
  const [slots, open] = useState([1]);
  const unit = useUnit();
  return <div className="dmm-bench">
    {slots.map(slot => <InstrumentPanel key={slot} name={"Multimeter " + slot} label={"Simulated multimeter " + slot}
      model="Simulated" focusRequest={focusRequest} closeLabel={"Close multimeter " + slot} dismissOnEscape collapsible
      onClose={() => slots.length === 1 ? onClose() : open(slots.filter(id => id !== slot))}>
      <Multimeter slot={slot} sheet={sheet} add={!unit && slots.length === 1 ? () => open([slot, slot === 1 ? 2 : 1]) : undefined} />
    </InstrumentPanel>)}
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
    if (next.mode !== mode) { arm(false); revise(resetReferences(next.mode)); }
    configure(next);
    prefs.save(() => next);
  }
  const current = mode === "dcAmperes" || mode === "acAmperes";
  const meters = sheet.quickMeters?.filter(m => m.device === "ammeter") ?? [];
  const meter = meters.find(m => String(m.id) === branch);
  const terminals = voltageChannels(nodes, kelvin ? probes : [probes[0]]);
  const channels: Channel[] = current ? meter && !meter.error ? [{ number: 1, port: { type: "current", meter: meter.id } }] : []
    : kelvin && terminals.length !== 2 ? [] : terminals;
  const circuit = useMemo(() => JSON.stringify([retry, sheet.parts, sheet.wires, sheet.netNames, sheet.virtualLabels, sheet.notes]), [sheet, retry]);

  if (tracing) { return <CurveTracer session={session} back={() => showTracer(false)} />; }
  return <>
    {paused ? <div className="vi-screen"><Indicator state="stopped" /><output>—</output></div> :
      <Live slot={slot} refs={refs} revise={revise} channels={channels} settings={{ ...settings, readingHold: armed ? tolerance : undefined }}
        disarm={() => arm(false)} circuit={circuit} onHeld={hold} retry={() => refresh(retry + 1)} />}
    <div className="dmm-keys">
      {(Object.keys(modes) as Mode[]).map(next =>
        <PanelKey key={next} pressed={mode === next} disabled={held} onPress={() =>
        {
          if (mode === next) { return; }
          change({ ...settings, mode: next });
        }}>{modes[next]}</PanelKey>)}
    </div>
    {mode === "continuity" && <Threshold value={settings.continuityOhms ?? 10} disabled={held}
      save={continuityOhms => change({ ...settings, continuityOhms })} />}
    <fieldset disabled={held} className="dmm-leads">
      {current ? <label>Series ammeter<select value={branch} onChange={event => choose(event.target.value)}>
        <option value="">Disconnected</option>
        {meters.map(m => <option key={m.id} value={m.id}>{sheet.parts.find(part => part.id === m.id)?.label || "Ammeter " + m.id}</option>)}
      </select></label> :
      kelvin ? <InstrumentLeads nodes={nodes} probes={probes} selected={0} label="Force HI" reference="Force LO" change={connect} /> :
      <InstrumentLeads nodes={nodes} probes={[probes[0]]} selected={0} label="HI" reference="LO"
        change={next => connect([next[0], probes[1]])} />}
    </fieldset>
    {kelvin && (legacy ? <small role="alert">This saved meter has two pins. Place a new bench multimeter for 4W Ω.</small> :
      <fieldset disabled={held} className="dmm-leads">
        <InstrumentLeads nodes={nodes} probes={probes} selected={1} label="Sense HI" reference="Sense LO" change={connect} />
      </fieldset>)}
    <div className="dmm-footer">
      <PanelKey pressed={armed} disabled={held || paused} onPress={() => arm(!armed)}>Reading Hold</PanelKey>
      <label>Stability
        <select disabled={held} value={tolerance} onChange={event => selectTolerance(event.target.value as typeof tolerance)}>
          {["0.01%", "0.1%", "1%", "10%"].map(value => <option key={value}>{value}</option>)}
        </select>
      </label>
      <small>{armed ? held ? "Captured · press Hold to release" : "Waiting for 4 stable readings" : "4 readings"}</small>
    </div>
    {mode === "dcVolts" && !armed && !settings.ideal && settings.dcHighRange &&
      <div className="dmm-footer">
        <label>DC range
          <select disabled={held} value={settings.dcHighRange}
            onChange={event => change({ ...settings, dcHighRange: event.target.value as MultimeterSettings["dcHighRange"] })}>
            <option value="200mV">200 mV</option>
            <option value="2V">2 V</option>
            <option value="20V">20 V</option>
            <option value="200V">200 V</option>
            <option value="1000V">1000 V</option>
          </select>
        </label>
        <small>{settings.dcHighRange === "200mV" || settings.dcHighRange === "2V"
          ? "20 GΩ simulated load" : "10 MΩ on this range"}</small>
      </div>}
    <div className="dmm-footer">
      {current || passive(mode)
        ? <small>{current ? meter?.error || (meter ? "Series current" : "Choose a schematic ammeter.") :
          kelvin ? channels.length ? "1 mA · unpowered resistors" : "Connect both force and sense pairs." :
          mode === "capacitance" ? "1 kHz · isolated, discharged capacitors" : "Use an unpowered passive circuit."}</small>
        : mode === "dcVolts" && armed ? <small>Reading Hold · 10 MΩ</small>
        : mode === "dcVolts" ? <label>Input model
          <select disabled={held} value={settings.ideal ? "ideal" : settings.dcHighRange ? "high" : "realistic"}
            onChange={event =>
            {
              const input = event.target.value;
              change({ ...settings, ideal: input === "ideal",
                dcHighRange: input === "high" ? settings.dcHighRange ?? "2V" :
                  input === "ideal" ? settings.dcHighRange : undefined });
            }}>
            <option value="realistic">Realistic · 10 MΩ</option>
            <option value="high">High Z · DC</option>
            <option value="ideal">Ideal · ∞ Ω</option>
          </select>
        </label>
        : <VoltageInput ideal={!!settings.ideal} megohms={1}
          disabled={held} change={ideal => change({ ...settings, ideal })} />}
      {add && <PanelKey onPress={add}>+ Meter</PanelKey>}
      <PanelKey onPress={() => { hold(false); arm(false); pause(!paused); }}>{paused ? "Run" : "Stop"}</PanelKey>
    </div>
    <PanelKey disabled={held} onPress={() => { arm(false); showTracer(true); }}>Device characteristics</PanelKey>
  </>;
}

function Threshold({ value, disabled, save }: { value: number; disabled: boolean; save: (ohms: number) => void })
{
  const [draft, edit] = useState(String(value));
  return <div className="dmm-footer">
    <label>Threshold (Ω)
      <input type="number" min={1} max={2000} step={1} disabled={disabled} value={draft}
        onChange={event => edit(event.target.value)}
        onKeyDown={event => { if (event.key === "Enter") { event.currentTarget.blur(); } }}
        onBlur={event =>
        {
          const ohms = event.target.valueAsNumber;
          if (Number.isInteger(ohms) && ohms >= 1 && ohms <= 2000) { save(ohms); edit(String(ohms)); }
          else { edit(String(value)); }
        }} />
    </label>
    <small>1 mA · Pass at ≤ {value} Ω<br />Range 1–2000 Ω</small>
  </div>;
}

// Manual DC bands allow 20% headroom except the highest. Keep the actual reading visible.
const dcLimits = { "200mV": 0.24, "2V": 2.4, "20V": 24, "200V": 240, "1000V": 1000 };

function Live({ channels, settings, circuit, onHeld, disarm, retry, refs, revise, slot }: {
  slot: number; disarm: () => void;
  refs: References; revise: (next: References) => void;
  channels: Channel[]; settings: MultimeterSettings; circuit: string; onHeld: (held: boolean) => void; retry: () => void;
})
{
  const [error, report] = useState("");
  const { view, hold, statistics } = useControlledInstrument({ mode: { type: passive(settings.mode) ? "impedance" : "waveform" },
    meter: { initial: settings, circuit }, channels, frames: 1, stepPs: 1 });
  const meter = view.state === "live" ? view.device.meter : undefined;
  useEffect(() => onHeld(!!meter?.held), [onHeld, meter?.held]);
  const reading = meter?.reading;
  const ac = settings.mode === "acVolts" || settings.mode === "acAmperes";
  if (view.state === "error")
  {
    return <><Indicator state="error" detail={view.message} /><PanelKey onPress={retry}>Retry</PanelKey></>;
  }
  return <>
    <div className="vi-screen">
      <Indicator state={!channels.length || reading?.type === "open" ? "disconnected" : meter?.held ? "held" :
        !reading || reading.type === "waiting" ? "connecting" : "live"}
        detail={modes[settings.mode] + (ac ? " · AC RMS" : "")} />
      <PanelKey disabled={reading?.type !== "value"} pressed={!!meter?.held} onPress={async () =>
      {
        try { await hold(1, !meter?.held); if (meter?.held) { disarm(); } report(""); }
        catch (why) { report(why instanceof Error ? why.message : String(why)); }
      }}>Hold</PanelKey>
      {settings.mode === "dcVolts" && !settings.readingHold && !settings.ideal && settings.dcHighRange && reading?.type === "value"
        && Math.abs(reading.value) > dcLimits[settings.dcHighRange] && <small>Above selected range</small>}
      <output>{reading?.type === "value" ? readingText(reading.value, reading.unit) :
        reading?.type === "open" || !channels.length ? "Open" : "—"}</output>
      {(settings.mode === "frequency" || settings.mode === "period") && reading?.type === "waiting" &&
        <small>Waiting for two rising crossings · at least 8 samples per cycle</small>}
      {settings.mode === "continuity" && <small aria-live="polite">
        {!channels.length ? "Disconnected leads" : reading?.type === "open" ? "Open circuit" :
          meter?.continuity ? (meter.continuity.connected ? "Continuity" : "No continuity") +
            " · " + readingText(meter.continuity.testVolts, "V") + " at 1 mA" : "Testing…"}
      </small>}
    </div>
    <MeterMath slot={slot} refs={refs} change={revise} held={!!meter?.held}
      statistics={meter?.statistics} control={async action =>
      {
        try { await statistics(action); report(""); }
        catch (why) { report(why instanceof Error ? why.message : String(why)); }
      }}
      reading={channels.length && meter?.settings.mode === settings.mode ? reading : undefined} />
    {error && <span role="alert">{error}</span>}
  </>;
}
