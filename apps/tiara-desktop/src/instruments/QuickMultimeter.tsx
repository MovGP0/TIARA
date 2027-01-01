import MeterView from "./MeterView";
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
  const { mode } = settings;
  const ac = mode === "acRms" || mode === "frequency";
  if (device === "voltmeter" && mode === "totalRms") { return <Indicator state="error" detail="Unexpected voltage mode." />; }
  const port: Port = device === "voltmeter" && mode !== "totalRms"
    ? { type: "schematicVoltmeter", meter: id, settings: { ...settings, mode } }
    : { type: "schematicAmmeter", meter: id, settings: { mode } };
  if (device === "voltmeter") {
    return <MeterView key={attempt} device={device} port={port} mode={mode} saving={prefs.state === "saving"}
      select={mode => save(previous => ({ ...previous, mode }))}
      input={ideal => save(previous => ({ ...previous, ideal }))} retry={() => retry(attempt + 1)} />;
  }
  const select = (mode: MeterSettings["mode"]) => save(previous => ({ ...previous, mode }));
  return <>
    <Live key={attempt} device={device} port={port} settings={settings} retry={() => retry(attempt + 1)} />
    <div className={device === "ammeter" ? "quick-keys quick-ammeter-keys" : "quick-keys"}>
      <PanelKey pressed={mode === "dc"} onPress={() => select("dc")}>DC</PanelKey>
      <PanelKey pressed={ac} onPress={() => select("acRms")}>AC</PanelKey>
      {device === "ammeter" && <PanelKey pressed={mode === "totalRms"} onPress={() => select("totalRms")}>Total RMS</PanelKey>}
      <PanelKey disabled={!ac} pressed={mode === "frequency"}
        onPress={() => select(mode === "frequency" ? "acRms" : "frequency")}>Hz</PanelKey>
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
  const { view, hold, quickStatistics } = useControlledInstrument({ mode: { type: "waveform" }, frames: 1, stepPs: 1,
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
  const present = reading?.type === "frequency" ? reading.hertz : reading?.type === "value"
    ? "volts" in reading ? reading.volts : reading.amperes : undefined;
  const stats = meter?.statistics;
  const value = stats && stats.selected !== "present" ? stats[stats.selected] : present;
  const unit = settings.mode === "frequency" ? "Hz" : device === "voltmeter" ? "V" : "A";
  const title = { dc: "DC", acRms: "AC RMS", totalRms: "AC + DC RMS", frequency: "Frequency" }[settings.mode];
  const held = !!meter?.held;
  const send = (request: Promise<void>) =>
  {
    report("");
    void request.catch(reason => report(reason instanceof Error ? reason.message : String(reason)));
  };
  const clear = () => send(quickStatistics(0, "clear"));
  return <>
    <div className="vi-screen quick-reading">
      <Indicator state={held ? "held" : present === undefined ? "connecting" : "live"} />
      <b>{title}</b>
      <output>{value === undefined ? "—" : readingText(value, unit)}</output>
      {stats && <span className="quick-statistic">
        {{ maximum: "MAX", minimum: "MIN", average: "AVG", present: "Present" }[stats.selected]}
        {" · "}{stats.count} {stats.count === 1 ? "reading" : "readings"}{held && " · Paused"}
      </span>}
      <PanelKey pressed={held} disabled={present === undefined} onPress={() => send(hold(0, !held))}>Hold</PanelKey>
    </div>
    {settings.mode === "frequency" && <small className="quick-counter">
      {device === "voltmeter" ? "AC-coupled V–COM" : "DC-coupled A–COM"}
      {present === undefined && " · Waiting for sampled zero crossings"}
    </small>}
    <div className="quick-keys">
      <PanelKey pressed={!!stats} disabled={!stats && present === undefined}
        onPress={() => send(quickStatistics(0, "cycle"))} alternate={stats ? { label: "clear recording", press: clear } : undefined}>MIN MAX</PanelKey>
      {stats && <PanelKey onPress={clear}>Clear</PanelKey>}
    </div>
    {error && <small role="alert">{error}</small>}
  </>;
}
