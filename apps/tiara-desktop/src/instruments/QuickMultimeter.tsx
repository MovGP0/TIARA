import { useState } from "react";
import { FixedLeads } from "./controls/InstrumentPanel";
import { Indicator, PanelKey } from "./controls/PanelControls";
import { useInstrumentPreferences } from "./useInstrumentPreferences";
import type { Port, QuickMeter } from "./types";

import MeterView from "./MeterView";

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
  if (device === "voltmeter" && mode === "totalRms") { return <Indicator state="error" detail="Unexpected voltage mode." />; }
  const port: Port = device === "voltmeter" && mode !== "totalRms"
    ? { type: "schematicVoltmeter", meter: id, settings: { ...settings, mode } }
    : { type: "schematicAmmeter", meter: id, settings: { mode } };
  return <MeterView key={attempt} device={device} port={port} mode={mode} saving={prefs.state === "saving"}
      select={mode => save(previous => ({ ...previous, mode }))}
      input={ideal => save(previous => ({ ...previous, ideal }))} retry={() => retry(attempt + 1)} />;
}
