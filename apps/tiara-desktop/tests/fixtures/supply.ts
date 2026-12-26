import { expect, type Page } from "@playwright/test";
import { draftSymbols } from "../../src/draftSymbols";
import type { Part } from "../../src/types";
import type { Status } from "../../src/instruments/types";
import { type PowerControl, type Power, type SupplySettings, type TimerCursor } from "../../src/instruments/powerTypes";
import { bench } from "./bench";

export const settings = (): SupplySettings => ({
  channels: Array.from({ length: 3 }, () => ({ volts: 5, currentLimit: 1, ovpVolts: null, ocpAmperes: null })),
  tracking: { mode: "independent", channels: [false, false], output: false },
  programs: [null, null, null],
});
export const idle = (): TimerCursor => ({ enabled: false, group: null, cycle: 0, nextPs: null, stop: null });

export async function placed(page: Page, handler?: (host: Power<SupplySettings>, action: PowerControl, status: Status) => void,
  connected = [...Array<boolean>(6).fill(true), ...Array<boolean>(5).fill(false)])
{
  const supply: Part = { id: 8, kind: "PowerSupply", label: "PS1", value: "", at: { x: 20, y: 20 },
    rotation: "None", mirrored: false, locked: false, hidden: false,
    pins: draftSymbols.PowerSupply.pins.map(({ name, x, y }) => ({ name, offset: { x, y } })) };
  const host: Power<SupplySettings> = {
    settings: settings(), enabled: [false, false, false], timers: [idle(), idle(), idle()], readings: [],
  };
  let elapsed = 0;
  const { calls, saved } = await bench(page, { supply: host.settings }, (action, status) =>
  {
    if (action.type === "addSupply")
    {
      const channels = action.channels.map(c => ({ number: c.number, kind: c.port.type, frequencyHz: null, units: [] }));
      status.devices.push({ instance: "1", channels, supply: host });
    }
    else if (action.type === "supply")
    {
      const c = action.control;
      if (c === "reset") { host.enabled.fill(false); host.timers = [idle(), idle(), idle()]; }
      else if ("settings" in c && "channels" in c.settings) { host.settings = c.settings; }
      else if ("all" in c) { host.enabled.fill(c.all); }
      else if ("output" in c)
      {
        const { channel, enabled } = c.output;
        const tracking = host.settings.tracking;
        host.enabled[channel - 1] = enabled;
        if (channel <= 2 && tracking?.channels[channel - 1] && tracking.output) { host.enabled[2 - channel] = enabled; }
      }
      else if ("timer" in c)
      {
        const { channel, enabled } = c.timer;
        host.timers![channel - 1] = { ...idle(), enabled, stop: enabled ? null : "interrupted" };
        elapsed = 0;
      }
      handler?.(host, c, status);
    }
    else if (action.type !== "acquire") { throw new Error("Unexpected action " + action.type); }

    host.applied = host.settings.channels.map((channel, i) =>
    {
      const timer = host.timers![i];
      const program = host.settings.programs?.[i];
      if (!program || !timer.enabled || !host.enabled[i]) { return channel; }
      const total = program.groups.reduce((sum, group) => sum + group.seconds, 0);
      let offset = elapsed % total;
      timer.cycle = Math.floor(elapsed / total) + 1;
      let index = 0;
      for (const group of program.groups)
      {
        if (offset < group.seconds) { break; }
        offset -= group.seconds;
        index++;
      }
      timer.group = index;
      return { ...channel, ...program.groups[index] };
    });
    host.readings = host.applied.map((c, i) =>
    {
      const ohms = [10, 20, 50][i];
      const volts = host.enabled[i] ? Math.min(c.volts, ohms * c.currentLimit) : 0;
      const amperes = volts / ohms;
      return { volts, amperes, watts: volts * amperes, ohms, trip: null, state: !host.enabled[i] ? "off" : volts < c.volts ? "cc" : "cv" };
    });
    return action.type === "addSupply" ? "1" : null;
  }, { parts: [supply], selected: [8], instrumentTerminals: { 8: connected } });
  await page.getByRole("button", { name: "Open PS1 · DC power supply" }).click();
  const panel = page.getByRole("region", { name: "PS1 · Simulated DC power supply" });
  await expect(panel).toContainText("CH1+ · Connected");
  const button = (name: string) => panel.getByRole("button", { name, exact: true });
  const monitor = panel.locator(".power-monitor");
  const select = (n: number) => monitor.getByRole("button").nth(n - 1).click();
  const field = (name: string) => panel.getByRole("textbox", { name, exact: true });
  async function edit(name: string, value: string)
  {
    await field(name).fill(value);
    await field(name).press("Enter");
  }
  return { host, calls, saved, panel, monitor, select, field, edit, button, advance: (seconds: number) => { elapsed = seconds; } };
}
