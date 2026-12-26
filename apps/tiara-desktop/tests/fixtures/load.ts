import { expect, type Page, type TestInfo } from "@playwright/test";
import { draftDefinition, draftSymbols } from "../../src/draftSymbols";
import type { Part } from "../../src/types";
import type { LoadSettings, Power, PowerReading } from "../../src/instruments/powerTypes";
import type { TestStatus } from "../../src/instruments/loadTypes";
import { bench } from "./bench";

// Deliberately omit the new options to exercise pre-range profiles.
export const legacy = (): LoadSettings => ({
  mode: "cc", dynamic: false, amperes: 1, highAmperes: 2, volts: 5, ohms: 10, watts: 5,
  lowSeconds: 0.001, highSeconds: 0.001, slewAmperesPerSecond: 2500000,
  ovpVolts: null, ocpAmperes: null, oppWatts: null,
});

export function reading(state: PowerReading["state"], volts = 0, amperes = 0): PowerReading
{
  return { state, volts, amperes, watts: volts * amperes, ohms: amperes ? volts / amperes : null, trip: null };
}

export function testSample(patch: Partial<TestStatus>): TestStatus
{
  return { phase: "running", reason: null, elapsedSeconds: 0, mah: 0, target: null, measured: null, ...patch };
}

// The native solver has independent tests. Replay settled snapshots here to
// check the controls, time-dependent readout and placed-device IPC envelope.
export async function placedLoad(page: Page, info: TestInfo, wiring: "legacy" | "local" | "remote" = "local")
{
  const load: Part = { id: 8, kind: "ElectronicLoad", label: "EL1", value: "", at: { x: 20, y: 20 },
    rotation: "None", mirrored: false, locked: false, hidden: false,
    pins: draftSymbols.ElectronicLoad.pins.slice(0, wiring === "legacy" ? 2 : 4)
      .map(({ name, x, y }) => ({ name, offset: { x, y } })) };
  const host: Power<LoadSettings> = { settings: legacy(), enabled: [false], readings: [reading("off")] };
  expect(draftDefinition(load)?.pins.map(p => p.name)).toEqual(wiring === "legacy" ? ["+", "-"] : ["+", "-", "S+", "S-"]);
  const { calls, saved } = await bench(page, { load: host.settings }, (action, status) =>
  {
    if (action.type === "addLoad")
    {
      status.devices.push({ instance: "8", load: host,
        channels: action.channels.map(c => ({ number: c.number, kind: c.port.type, frequencyHz: null, units: [] })) });
      return "8";
    }
    if (action.type === "acquire")
    {
      status.lastPs = status.lastPs == null ? 0 : Number(status.lastPs) + (host.settings.dynamic ? 1e8 : 1e9);
      return null;
    }
    if (action.type !== "load" || action.instance !== "8") { throw new Error("Wrong DL3021 target"); }
    const c = action.control;
    if (c === "reset" || "output" in c)
    {
      const on = c !== "reset" && c.output.enabled;
      host.enabled[0] = on;
      host.short = false;
      const s = host.settings;
      const gated = on && (s.vonVolts ?? 0) > 5;
      host.readings = [on ? gated ? reading("armed", 5) : reading(s.mode, 5, s.amperes) : reading("off")];
      // 5 V at the source and 100 mΩ in each power lead at 1 A.
      if (on && wiring === "remote") { host.readings = [reading("cc", s.remoteSense ? 5 : 4.8, 1)]; }
      host.program = undefined;
      host.test = undefined;
      if (on && s.test) { host.test = testSample({ phase: s.test.kind === "charger" ? "cc" : "running" }); }
      if (on && (s.dynamic || s.program?.list))
      {
        host.program = { state: "armed", step: s.dynamic ? null : 1, cycle: null,
          level: s.dynamic ? "b" : null, value: s.program?.list?.steps[0].value ?? s.amperes };
      }
    }
    else if ("settings" in c && "mode" in c.settings) { host.settings = c.settings; }
    else if ("display" in c)
    {
      const current = host.waveform ?? { enabled: false, paused: false, seconds: 8, mode: "roll", quantity: "current", samples: [] };
      host.waveform = { ...current, ...("view" in c.display ? c.display.view : c.display) };
    }
    else if ("trigger" in c && (host.program || host.settings.program?.list) && c.trigger === host.settings.program?.trigger)
    {
      const list = host.settings.program.list;
      host.enabled[0] = true;
      host.program = list ? { state: "running", step: 2, cycle: 1, level: null, value: list.steps[1].value } :
        { state: "running", step: null, cycle: null, level: "a", value: host.settings.highAmperes };
      host.readings = [reading(host.settings.mode, 5, host.program.value!)];
    }
    else if ("short" in c)
    {
      // A 5 V source with 80 mΩ series resistance reaches the short ceiling.
      host.short = c.short;
      const current = 5 / (host.settings.ohms + 0.08);
      host.readings = [c.short ? reading("short", 5 - 44 * 0.08, 44) :
        reading(host.settings.mode, current * host.settings.ohms, current)];
    }
    else { throw new Error("Unexpected load command"); }
    return null;
  }, { parts: [load], selected: [8], instrumentTerminals: { 8: load.pins.map((_, i) => i < 2 || wiring === "remote") } });
  await page.getByRole("button", { name: "Open EL1 · Electronic load" }).press("Enter");
  const panel = page.getByRole("region", { name: "EL1 · Simulated Electronic load" });
  await expect(panel).toContainText("Positive · + · Connected");
  await expect(panel).toContainText("Negative · - · Connected");
  const button = (name: string) => panel.getByRole("button", { name, exact: true });
  const field = (name: string) => panel.getByRole("textbox", { name, exact: true });
  const check = (name: string) => panel.getByRole("checkbox", { name, exact: true });
  const menu = (name: string) => panel.getByRole("combobox", { name, exact: true });
  const edit = async (label: string, value: string) =>
  {
    await field(label).fill(value);
    await field(label).press("Enter");
  };
  const input = async (on: boolean) =>
  {
    await button("Input").press("Space");
    await expect(button("Input")).toHaveAttribute("aria-pressed", String(on));
  };
  const capture = async (name: string) =>
  {
    await page.mouse.move(0, 0);
    await panel.screenshot({ path: info.outputPath(name + ".png") });
  };
  await expect(button("Input")).toBeEnabled();
  const added = calls.find(c => c.type === "addLoad");
  expect(added?.type === "addLoad" && added.channels[0].port).toEqual({ type: "voltage",
    leads: ["+", "-"].map(name => ({ type: "pin", value: { part: 8, name } })) });
  return { host, calls, saved, panel, button, field, menu, check, edit, input, capture };
}
