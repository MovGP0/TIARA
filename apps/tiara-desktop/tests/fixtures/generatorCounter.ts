import type { CounterAction, CounterPanel, CounterSettings, Generator } from "../../src/instruments/generatorTypes";
import type { Status } from "../../src/instruments/types";

const defaults: CounterSettings = {
  gateSeconds: 0.00131, measure: "frequency", coupling: "ac", levelVolts: 0, sensitivityPercent: 25,
  hfSuppression: false, statistics: false, display: "digital",
};

function initial(connected: boolean, settings = defaults): CounterPanel
{
  return { connected, state: "off", gateSeconds: settings.gateSeconds ?? 0.00131, reading: null, atPs: null, statistics: null };
}

// Each queued frequency supplies one complete gate of a 25% pulse train.
// Unqueued acquisitions leave the gate pending. This keeps Run, Single and
// Stop deterministic regardless of how quickly the browser polls the host.
export function counterInput()
{
  const gates: (number | null)[] = [];
  let elapsedPs = 0;
  let values: number[] = [];
  function attach(device: Generator, connected: boolean)
  {
    if (device.counter?.connected === connected) { return; }
    device.counter = initial(connected, device.settings.counter);
    values = [];
  }
  function control(device: Generator, command: { counter: CounterAction } | { counterSettings: CounterSettings })
  {
    const panel = device.counter!;
    const current = device.settings.counter ?? defaults;
    if ("counterSettings" in command)
    {
      const next = command.counterSettings;
      if (current.gateSeconds !== next.gateSeconds || current.coupling !== next.coupling ||
          current.hfSuppression !== next.hfSuppression || current.levelVolts !== next.levelVolts ||
          current.sensitivityPercent !== next.sensitivityPercent)
      {
        Object.assign(panel, initial(panel.connected, next), { state: panel.state });
      }
      if (!panel.statistics || current.statistics !== next.statistics || current.measure !== next.measure)
      { panel.statistics = null; values = []; }
      device.settings = { ...device.settings, counter: next };
      return;
    }
    const action = command.counter;
    if (!panel.connected && (action === "run" || action === "single")) { throw new Error("Connect both counter leads"); }
    if (action === "off") { device.counter = initial(panel.connected, current); values = []; }
    else if (action === "clear")
    {
      if (!current.statistics) { throw new Error("Enable counter statistics"); }
      panel.statistics = null;
      values = [];
    }
    else { panel.state = action; }
  }
  function acquire(device: Generator, status: Status)
  {
    const panel = device.counter!;
    if (!panel.connected || (panel.state !== "run" && panel.state !== "single"))
    { throw new Error("Unexpected counter acquisition while disconnected or inactive"); }
    const frequencyHz = gates.shift();
    if (frequencyHz === undefined) { return; }
    elapsedPs += Math.round(panel.gateSeconds * 1e12);
    status.lastPs = elapsedPs;
    panel.atPs = elapsedPs;
    if (panel.state === "single") { panel.state = "stop"; }
    if (frequencyHz === null) { panel.reading = null; return; }
    const periodSeconds = 1 / frequencyHz;
    const positiveSeconds = periodSeconds / 4;
    const negativeSeconds = 3 * positiveSeconds;
    panel.reading = { frequencyHz, periodSeconds, dutyPercent: 25, positiveSeconds, negativeSeconds };
    const settings = device.settings.counter ?? defaults;
    if (settings.gateSeconds === null)
    {
      panel.gateSeconds = [0.00131, 0.01048, 0.1667, 1.342, 10.73, 100].find(s => s >= periodSeconds * 4) ?? 100;
    }
    if (!settings.statistics) { return; }
    values.push({ frequency: frequencyHz, period: periodSeconds, duty: 25, positiveWidth: positiveSeconds,
      negativeWidth: negativeSeconds }[settings.measure]);
    const count = values.length;
    const mean = values.reduce((sum, v) => sum + v, 0) / count;
    const deviation = Math.sqrt(values.reduce((sum, v) => sum + (v - mean) ** 2, 0) / count);
    panel.statistics = { count, min: Math.min(...values), max: Math.max(...values), mean, deviation, history: values.slice(-128) };
  }
  return { attach, control, acquire, pulse: (...frequencies: (number | null)[]) => gates.push(...frequencies) };
}
