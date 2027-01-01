import { Rsx } from "./Rsx";
import { LcrMeter } from "./LcrMeter";
import { UnitProvider } from "./DeviceContext";
import { FixedLeads, InstrumentPanel } from "./controls/InstrumentPanel";
import { useEffect, useState } from "react";
import { QuickMultimeter } from "./QuickMultimeter";
import type { Snapshot } from "../types";
import { useInstrument } from "./InstrumentProvider";
import { useInstrumentPreferences } from "./useInstrumentPreferences";
import { Indicator, PanelKey } from "./controls/PanelControls";
import type { ImpedanceSettings } from "./preferenceTypes";
import type { Reading, SchematicMeter } from "./types";
import "./quick-meters.css";

export type QuickDevice = "impedance" | "lcr" | "voltmeter" | "ammeter";
type Session = { id: number; slot: number; device: QuickDevice };
type ImpedanceReading = Extract<Reading, { type: "finite" | "open" | "short" }>;
type Controls = Extract<ReturnType<typeof useInstrumentPreferences<"impedance">>, { settings: ImpedanceSettings }>;
const devices = {
  impedance: { title: "Impedance meter", model: "Ω" },
  lcr: { title: "LCR meter", model: "LCR" },
  voltmeter: { title: "Voltmeter", model: "V" },
  ammeter: { title: "Ammeter", model: "A" },
};

export function selectedMeter(sheet: Snapshot): { id: number; device: QuickDevice } | undefined
{
  if (sheet.selected.length !== 1) { return undefined; }
  const id = sheet.selected[0];
  const device = sheet.quickMeters?.find(m => m.id === id)?.device ??
    (sheet.impedanceMeters?.some(m => m.id === id)
      ? sheet.parts.some(p => p.id === id && p.kind === "LcrMeter") ? "lcr" : "impedance"
      : undefined);
  return device && { id, device };
}

export function MeterLauncher({ sheet, available, open, tabs }: {
  sheet: Snapshot; available: boolean; open: (meter: NonNullable<ReturnType<typeof selectedMeter>>) => void;
  tabs: readonly { device: string; id?: number }[];
})
{
  const picked = selectedMeter(sheet);
  if (!picked) { return null; }
  type MeterCommand = { Open: QuickDevice };
  return <Rsx view="MeterLauncher" snapshot={{ device: picked.device, available,
    tabs: tabs.filter(tab => tab.id === picked.id).map(tab => tab.device) }}
    send={(c: MeterCommand) => open({ id: picked.id, device: c.Open })} />;
}

export function QuickMeterPanel({ sheet, panel, onDismiss, dismissOnEscape }: {
  sheet: Snapshot; panel: Session; onDismiss: () => void; dismissOnEscape: boolean;
})
{
  const { id, slot, device } = panel;
  const part = sheet.parts.find(part => part.id === id);
  const name = part?.label || "Meter " + slot;
  const info = devices[device];
  const meter = sheet.impedanceMeters?.find(item => item.id === id);
  const quick = sheet.quickMeters?.find(item => item.id === id && item.device === device);
  if (!meter && !quick) { return null; }
  const body = <InstrumentPanel key={device + id} label={info.title + " " + name} focusRequest={panel}
    name={name} model={info.model + " · " + slot} closeLabel={(device === "lcr" ? "Close LCR meter " : "Close meter ") + name}
    dismissOnEscape={dismissOnEscape} onClose={onDismiss}>
    {quick && <QuickMultimeter slot={slot} meter={quick} />}
    {meter && <>
      {device === "lcr" ? <LcrMeter slot={slot} meter={meter} /> : <Preferences slot={slot} meter={meter} />}
      <FixedLeads connected={meter.connected} />
    </>}
  </InstrumentPanel>;
  return part ? <UnitProvider key={device + id} sheet={sheet} part={part} device={device} slot={slot}>
    {body}
  </UnitProvider> : body;
}

function Preferences({ slot, meter }: { slot: number; meter: SchematicMeter })
{
  const prefs = useInstrumentPreferences("impedance", slot);
  if (prefs.state === "loading") { return <Indicator state="connecting" />; }
  if (prefs.state === "error")
  {
    return <><Indicator state="error" detail={prefs.message} /><PanelKey onPress={prefs.reload}>Reload</PanelKey></>;
  }
  if (!meter.settings) { return <Indicator state="error" detail="Set a positive test frequency on the schematic." />; }
  if (!meter.connected) { return <Indicator state="disconnected" detail="Connect both meter terminals." />; }
  return <Panel key={JSON.stringify(meter.settings)} prefs={prefs} meter={meter} original={meter.settings} />;
}

function Panel({ prefs, meter, original }: { prefs: Controls; meter: SchematicMeter; original: ImpedanceSettings })
{
  const [settings, configure] = useState<ImpedanceSettings>(() =>
    prefs.revision && (meter.supportsDc || prefs.settings.mode !== "resistance") ? prefs.settings : original);
  const [held, hold] = useState<ImpedanceReading | null>(null);
  const [stopped, stop] = useState(false);
  const [retry, refresh] = useState(0);
  type SettingsCommand = "Toggle" | { Change: ImpedanceSettings } | { Reset: ImpedanceSettings };
  function send(command: SettingsCommand) {
    if (command === "Toggle") { hold(null); stop(!stopped); }
    else if ("Reset" in command) { configure(command.Reset); prefs.reset(); }
    else { configure(command.Change); prefs.save(() => command.Change); }
  }
  return <Rsx view="ImpedanceMeter" send={send} snapshot={{
    settings, original, supportsDc: !!meter.supportsDc, held: !!held, stopped,
    saving: prefs.state === "saving",
  }} slots={{ reading: stopped ? <Screen state="stopped" /> :
    <Live key={retry} id={meter.id} settings={settings} held={held} hold={hold} retry={() => refresh(retry + 1)} /> }} />;
}

function validReading(item: Reading | undefined, dc: boolean): item is ImpedanceReading
{
  if (item && "sample" in item && item.sample === 0) { return false; }
  if (item?.type === "open" || item?.type === "short") { return true; }
  if (item?.type !== "finite") { return false; }
  const z = item.impedance;
  return dc ? Number.isFinite(z?.real) :
    Number.isFinite(z?.magnitude) && z.magnitude >= 0 && Number.isFinite(z.phase);
}

function Live({ id, settings, held, hold, retry }: {
  id: number; settings: ImpedanceSettings; held: ImpedanceReading | null;
  hold: (reading: ImpedanceReading | null) => void; retry: () => void;
})
{
  const [waiting, wait] = useState<"armed" | "tracking" | null>(null);
  const [error, report] = useState("");
  const dc = settings.mode === "resistance";
  const view = useInstrument({ mode: { type: "impedance" }, frames: 1, stepPs: 1, paused: !!held && !waiting,
    channels: [{ number: 0, port: { type: "schematicImpedance", meter: id, settings } }] });
  const reading = view.state === "live" ? view.measurements.find(item => item.channel === 0) : undefined;
  useEffect(() =>
  {
    if (!waiting || !held || view.state === "connecting" || view.state === "paused") { return; }
    if (view.state === "error") { report(view.message); }
    else if (view.state !== "live") { report("Measurement interrupted. Check both terminals."); }
    else if (!validReading(reading, dc) || !Number.isSafeInteger(reading.sample) || typeof reading.settled !== "boolean")
    {
      report("No valid impedance sample. Check both terminals and try Next again.");
    }
    else
    {
      // Rebinding can restart the counter on the same instance. A new
      // unsettled sample marks that boundary even if the next ID repeats.
      if (waiting === "armed" && held.instance === reading.instance && held.sample === reading.sample) { return; }
      if (!reading.settled) { wait("tracking"); return; }
      hold(reading);
    }
    wait(null);
  }, [waiting, held, view, reading, dc, hold]);
  if (held)
  {
    return <Screen state="held" reading={held} dc={dc} waiting={!!waiting} error={error}
      onNext={() => { report(""); wait("armed"); }}
      onHold={() => { report(""); wait(null); hold(null); }} />;
  }
  if (view.state === "error")
  {
    return <><Indicator state="error" detail={view.message} /><PanelKey onPress={retry}>Retry</PanelKey></>;
  }
  if (view.state !== "live") { return <Screen state="connecting" />; }
  if (!validReading(reading, dc))
  {
    return <Indicator state="error" detail="No impedance reading for this channel." />;
  }
  return <Screen state="live" reading={reading} dc={dc} onHold={() => hold(reading)} />;
}

function Screen({ state, reading, dc, onHold, waiting, error, onNext }: {
  state: "live" | "held" | "connecting" | "stopped"; reading?: ImpedanceReading; dc?: boolean;
  onHold?: () => void; waiting?: boolean; error?: string; onNext?: () => void;
})
{
  return <Rsx view="ImpedanceReading" snapshot={{ state, reading, dc: !!dc, waiting: !!waiting, error }}
    send={(command: "Next" | "Hold") => command === "Next" ? onNext?.() : onHold?.()} />;
}
