import { LcrMeter } from "./LcrMeter";
import { UnitProvider } from "./DeviceContext";
import { FixedLeads, InstrumentPanel } from "./controls/InstrumentPanel";
import { useEffect, useState } from "react";
import { QuickMultimeter } from "./QuickMultimeter";
import type { Snapshot } from "../types";
import { useInstrument } from "./InstrumentProvider";
import { useInstrumentPreferences } from "./useInstrumentPreferences";
import { Indicator, PanelKey } from "./controls/PanelControls";
import { parseQuantity, quantity, readingText } from "./controls/units";
import type { ImpedanceSettings } from "./preferenceTypes";
import type { Reading, SchematicMeter } from "./types";
import "./quick-meters.css";

export type QuickDevice = "impedance" | "lcr" | "voltmeter" | "ammeter";
type Session = { id: number; slot: number; device: QuickDevice };
type ImpedanceReading = Extract<Reading, { type: "finite" | "open" | "short" }>;
type Controls = Extract<ReturnType<typeof useInstrumentPreferences<"impedance">>, { settings: ImpedanceSettings }>;
const devices = {
  impedance: { title: "Impedance meter", model: "Ω", open: "impedance meter" },
  lcr: { title: "LCR meter", model: "LCR", open: "LCR meter" },
  voltmeter: { title: "Voltmeter", model: "V", open: "voltmeter" },
  ammeter: { title: "Ammeter", model: "A", open: "ammeter" },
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
  const impedance = picked.device === "impedance" || picked.device === "lcr";
  const choices: QuickDevice[] = impedance ? ["impedance", "lcr"] : [picked.device];
  return <section className="quick-meters" aria-label="Quick measurements">
    {choices.map(device => <button key={device} className="quick-open" disabled={!available}
      onClick={() => open({ id: picked.id, device })}>
      {tabs.some(tab => tab.id === picked.id && tab.device === device) ? "Show" : "Open"} {devices[device].open}
    </button>)}
    {impedance && tabs.filter(tab => tab.id === picked.id).length > 1 &&
      <small>Use the same frequency and mode in both views, or stop one meter before changing the other.</small>}
  </section>;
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

function describe(settings: ImpedanceSettings)
{
  return settings.mode === "resistance" ? "DC" : quantity(settings.frequencyHz, "Hz");
}

function Panel({ prefs, meter, original }: { prefs: Controls; meter: SchematicMeter; original: ImpedanceSettings })
{
  const [settings, configure] = useState<ImpedanceSettings>(() =>
    prefs.revision && (meter.supportsDc || prefs.settings.mode !== "resistance") ? prefs.settings : original);
  const [held, hold] = useState<ImpedanceReading | null>(null);
  const [stopped, stop] = useState(false);
  const [retry, refresh] = useState(0);
  const dc = settings.mode === "resistance";
  function change(next: ImpedanceSettings)
  {
    configure(next);
    prefs.save(() => next);
  }
  return <>
    {stopped ? <Screen state="stopped" /> :
      <Live key={retry} id={meter.id} settings={settings} held={held} hold={hold} retry={() => refresh(retry + 1)} />}
    {!dc && <Frequency hz={settings.frequencyHz} disabled={!!held}
      change={frequencyHz => change({ mode: "impedance", frequencyHz })} />}
    <div className="quick-keys">
      {meter.supportsDc && <PanelKey pressed={dc} disabled={!!held}
        onPress={() => change(dc ? original.mode === "impedance" ? original :
          { mode: "impedance", frequencyHz: 1000 } : { mode: "resistance" })}>DC Ω</PanelKey>}
      <PanelKey onPress={() => { hold(null); stop(!stopped); }}>{stopped ? "Run" : "Stop"}</PanelKey>
      <PanelKey disabled={!!held} onPress={() => { configure({ mode: "impedance", frequencyHz: 1000 }); prefs.reset(); }}>Reset</PanelKey>
    </div>
    <button className="quick-origin" disabled={!!held || describe(settings) === describe(original)}
      onClick={() => change(original)}>Use schematic ({describe(original)})</button>
    {prefs.state === "saving" && <small>Saving settings…</small>}
  </>;
}

function Frequency({ hz, change, disabled }: { hz: number; change: (hz: number) => void; disabled: boolean })
{
  const [draft, setDraft] = useState<string | null>(null);
  const [error, report] = useState(false);
  function commit()
  {
    if (draft === null) { return; }
    const value = parseQuantity(draft, "Hz");
    if (value === undefined || value <= 0) { report(true); return; }
    setDraft(null);
    report(false);
    if (value !== hz) { change(value); }
  }
  return <>
    <div className="quick-frequency">
      <label>Test frequency<input value={draft ?? quantity(hz, "Hz")} aria-invalid={error} disabled={disabled}
        onChange={event => { setDraft(event.target.value); report(false); }} onBlur={commit}
        onFocus={event => event.currentTarget.select()} onKeyDown={event =>
        {
          if (event.key === "Escape") { setDraft(null); report(false); }
          else if (event.key === "Enter") { commit(); }
          else { return; }
          event.preventDefault();
          event.stopPropagation();
        }} /></label>
      <PanelKey disabled={disabled} onPress={() =>
      {
        setDraft(null);
        report(false);
        change([100, 120, 1000, 10000, 100000].find(value => value > hz) ?? 100);
      }}>Freq</PanelKey>
    </div>
    {error && <small role="alert">Enter a positive frequency, such as 120 Hz or 1 kHz.</small>}
  </>;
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
  const z = reading?.type === "finite" ? reading.impedance : null;
  const primary = z ? readingText(dc ? z.real : z.magnitude, "Ω") :
    reading?.type === "open" ? "Open" : reading?.type === "short" ? "Short" : "—";
  return <div className="vi-screen">
    <Indicator state={state} />
    {onHold && <div className="quick-keys">
      {onNext && <PanelKey disabled={waiting} onPress={onNext}>Next</PanelKey>}
      <PanelKey onPress={onHold}>{state === "held" ? "Release" : "Hold"}</PanelKey>
    </div>}
    <output>{primary}</output>
    <span>{dc ? "DC resistance" : z ? "Phase " + Number(z.phase.toFixed(3)) + "°" : "Phase —"}</span>
    {waiting && <small role="status" className="quick-pending">Waiting for a stable reading…</small>}
    {error && <small role="alert" className="quick-pending">{error}</small>}
  </div>;
}
