import { useEffect, useState } from "react";
import { Rsx } from "../Rsx";
import type { PowerReading, SupplySettings } from "../powerTypes";
import "./supply-monitor.css";

type Condition = { comparison: "above" | "below" | "off"; value: number };
type Join = "and" | "or";
type Response = { warning: boolean; beeper: boolean; outputOff: boolean };
export interface Monitor
{
  enabled: boolean;
  voltage: Condition;
  current: Condition;
  power: Condition;
  afterVoltage: Join;
  afterCurrent: Join;
  response: Response;
}
export interface MonitorStatus extends Response { reading: PowerReading | null }

export function SupplyMonitor({ settings, selected, disabled, update }: {
  settings: SupplySettings; selected: number; disabled: boolean; update: (next: SupplySettings) => void;
})
{
  const monitors = settings.monitors ?? [null, null, null];
  function dispatch({ rule }: { type: "UpdateMonitorCommand"; rule: Monitor }) {
    update({ ...settings, monitors: monitors.map((m, i) => i === selected ? rule : m) });
  }
  return <Rsx view="SupplyMonitor" send={dispatch} snapshot={{ selected, disabled, rule: monitors[selected] }} />;
}

// Mount once per matching interval, so successive samples do not replay a beep.
function MonitorAlert({ status, channel }: { status: MonitorStatus; channel: number })
{
  const [unavailable, setUnavailable] = useState(false);
  useEffect(() =>
  {
    if (!status.beeper) { return; }
    let audio: AudioContext | undefined;
    try
    {
      const context = new AudioContext();
      audio = context;
      if (context.state === "suspended") { void context.resume().catch(() => setUnavailable(true)); }
      const beep = context.createOscillator();
      const gain = context.createGain();
      const now = context.currentTime;
      beep.frequency.value = 1000;
      gain.gain.setValueAtTime(0, now);
      gain.gain.linearRampToValueAtTime(0.08, now + 0.005);
      gain.gain.linearRampToValueAtTime(0, now + 0.12);
      beep.connect(gain).connect(context.destination);
      beep.onended = () => { if (context.state !== "closed") { void context.close(); } };
      beep.start(now);
      beep.stop(now + 0.13);
    }
    catch { setUnavailable(true); }
    return () => { if (audio && audio.state !== "closed") { void audio.close(); } };
  }, [status.beeper]);
  return <Rsx view="SupplyAlert" snapshot={{ ...status, channel, unavailable }} />;
}

export function MonitorAlerts({ monitors }: { monitors?: MonitorStatus[] })
{
  return <>{monitors?.map((status, i) => status.reading && <MonitorAlert key={i} channel={i + 1} status={status} />)}</>;
}
