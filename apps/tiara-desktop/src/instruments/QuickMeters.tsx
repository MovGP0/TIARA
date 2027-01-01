import { quick_meter_selection, quick_meter_title, impedance_sample, impedance_start, impedance_change } from "../wasm.ts";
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
import type { SchematicMeter } from "./types";
import "./quick-meters.css";

export type QuickDevice = "impedance" | "lcr" | "voltmeter" | "ammeter";
type Session = { id: number; slot: number; device: QuickDevice };
type Controls = Extract<ReturnType<typeof useInstrumentPreferences<"impedance">>, { settings: ImpedanceSettings }>;
type State = { settings: ImpedanceSettings; held: object | null; stopped: boolean; waiting: string | null };
type SettingsCommand = "Toggle" | { Change: ImpedanceSettings } | { Reset: ImpedanceSettings };
type SampleResponse = { screen: object; issue: { detail: string; retry: boolean } | null; next: State | null };

export function selectedMeter(sheet: Snapshot): { id: number; device: QuickDevice } | undefined
{
  if (sheet.selected.length !== 1) { return undefined; }
  const id = sheet.selected[0];
  const selected = quick_meter_selection(JSON.stringify({
    id, quick: sheet.quickMeters ?? [], impedance: sheet.impedanceMeters ?? [],
    kind: sheet.parts.find(part => part.id === id)?.kind,
  }));
  return selected ? JSON.parse(selected) : undefined;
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
  const title: { name: string; model: string; label: string; closeLabel: string } =
    JSON.parse(quick_meter_title(JSON.stringify({ slot, device, label: part?.label })));
  const meter = sheet.impedanceMeters?.find(item => item.id === id);
  const quick = sheet.quickMeters?.find(item => item.id === id && item.device === device);
  if (!meter && !quick) { return null; }
  const body = <InstrumentPanel key={device + id} {...title} focusRequest={panel}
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
  const [state, update] = useState<State>(() => JSON.parse(impedance_start(JSON.stringify({
    original, supportsDc: !!meter.supportsDc, settings: prefs.settings, revision: prefs.revision,
  }))));
  const [retry, refresh] = useState(0);
  function send(command: SettingsCommand) {
    update(JSON.parse(impedance_change(JSON.stringify(state), JSON.stringify(command), "null")));
    if (command === "Toggle") return;
    if ("Reset" in command) prefs.reset();
    else prefs.save(() => command.Change);
  }
  return <Rsx view="ImpedanceMeter" send={send} snapshot={{
    settings: state.settings, original, supportsDc: !!meter.supportsDc, held: !!state.held,
    stopped: state.stopped, saving: prefs.state === "saving",
  }} slots={{ reading: state.stopped
    ? <Rsx view="ImpedanceReading" snapshot={{ state: "stopped", dc: false, waiting: false }} />
    : <Live key={retry} id={meter.id} panel={state} update={update} retry={() => refresh(retry + 1)} /> }} />;
}

function Live({ id, panel, update, retry }: {
  id: number; panel: State; update: (next: State) => void; retry: () => void;
})
{
  const { settings, held, waiting } = panel;
  const view = useInstrument({ mode: { type: "impedance" }, frames: 1, stepPs: 1, paused: !!held && !waiting,
    channels: [{ number: 0, port: { type: "schematicImpedance", meter: id, settings } }] });
  const reading = view.state === "live" ? view.measurements.find(item => item.channel === 0) : undefined;
  const { next, issue, screen }: SampleResponse = JSON.parse(impedance_sample(JSON.stringify({
    ...panel, reading, state: view.state, message: view.state === "error" ? view.message : undefined,
  })));
  useEffect(() => { if (next) update(next); }, [next, update]);
  if (issue) return <><Indicator state="error" detail={issue.detail} />
    {issue.retry && <PanelKey onPress={retry}>Retry</PanelKey>}</>;
  return <Rsx view="ImpedanceReading" snapshot={screen} send={(command: "Next" | "Hold") =>
    update(JSON.parse(impedance_change(JSON.stringify(panel), JSON.stringify(command), JSON.stringify(reading ?? null))))} />;
}
