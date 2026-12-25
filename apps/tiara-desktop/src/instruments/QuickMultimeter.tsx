import { useState } from "react";
import { FixedLeads } from "./controls/InstrumentPanel";
import { Indicator, PanelKey } from "./controls/PanelControls";
import { readingText } from "./controls/units";
import { useControlledInstrument } from "./InstrumentProvider";
import { useInstrumentPreferences } from "./useInstrumentPreferences";
import { VoltageInput } from "./VoltageInput";
import type { MeterSettings } from "./preferenceTypes";
import type { Port, QuickMeter } from "./types";

export function QuickMultimeter({ meter, slot }: { meter: QuickMeter; slot: number })
{
  const { id, device, positive, reference, branch, error } = meter;
  const voltage = device === "voltmeter";
  const connected = !error && !!positive && !!reference && (voltage || !!branch);
  return <>
    {!connected ? <Indicator state="disconnected" detail={error || (voltage ?
      "Connect V and COM to the circuit." : "Connect A and COM in series with the load.")} /> :
      <Meter device={device} slot={slot} id={id} />}
    {!voltage && branch && <small className="quick-branch">Branch {branch} · A → COM</small>}
    <FixedLeads connected={connected} positive={(voltage ? "V+ " : "A ") + (positive ?? "—")}
      common={"COM " + (reference ?? "—")} />
  </>;
}

function Meter({ device, slot, id }: { device: QuickMeter["device"]; slot: number; id: number })
{
  const prefs = useInstrumentPreferences(device, slot);
  const [attempt, retry] = useState(0);
  if (prefs.state === "loading") { return <Indicator state="connecting" />; }
  if (prefs.state === "error")
  {
    return <><Indicator state="error" detail={prefs.message} /><PanelKey onPress={prefs.reload}>Reload</PanelKey></>;
  }
  const { settings, save } = prefs;
  const port: Port = device === "voltmeter"
    ? { type: "schematicVoltmeter", meter: id, settings }
    : { type: "schematicAmmeter", meter: id, settings: { mode: settings.mode } };
  return <>
    <Live key={attempt} device={device} port={port} settings={settings} retry={() => retry(attempt + 1)} />
    <div className="quick-keys">
      {(["dc", "acRms"] as const).map(mode => <PanelKey key={mode} pressed={settings.mode === mode}
        onPress={() => save(previous => ({ ...previous, mode }))}>{mode === "dc" ? "DC" : "AC"}</PanelKey>)}
    </div>
    {port.type === "schematicVoltmeter" &&
      <VoltageInput ideal={!!port.settings.ideal} megohms={settings.mode === "dc" ? 10 : 5}
        change={ideal => save(previous => ({ ...previous, ideal }))} />}
    {prefs.state === "saving" && <small>Saving settings…</small>}
  </>;
}

function Live({ device, port, settings, retry }: {
  device: QuickMeter["device"]; port: Port; settings: MeterSettings; retry: () => void;
})
{
  const { view, hold } = useControlledInstrument({ mode: { type: "waveform" }, frames: 1, stepPs: 1,
    channels: [{ number: 0, port }] });
  const [error, report] = useState("");
  const sample = view.state === "live" && view.measurements.find(item => item.channel === 0);
  const meter = sample && sample.type === device ? sample : null;
  if (view.state === "error" || (view.state === "live" && !meter))
  {
    return <><Indicator state="error" detail={view.state === "error" ? view.message :
      "Missing " + device + " reading."} /><PanelKey onPress={retry}>Retry</PanelKey></>;
  }
  const reading = meter?.reading;
  if (reading?.type === "open") { return <Indicator state="disconnected" detail="Open terminals." />; }
  const ready = reading?.type === "value";
  const text = !ready ? "—" : "volts" in reading ? readingText(reading.volts, "V") : readingText(reading.amperes, "A");
  const held = !!meter?.held;
  return <>
    <div className="vi-screen">
      <Indicator state={!ready ? "connecting" : held ? "held" : "live"} />
      <b>{settings.mode === "dc" ? "DC" : "AC RMS"}</b>
      <output>{text}</output>
      <PanelKey pressed={held} disabled={!ready} onPress={() =>
      {
        report("");
        void hold(0, !held).catch(reason => report(reason instanceof Error ? reason.message : String(reason)));
      }}>Hold</PanelKey>
    </div>
    {error && <small role="alert">{error}</small>}
  </>;
}
