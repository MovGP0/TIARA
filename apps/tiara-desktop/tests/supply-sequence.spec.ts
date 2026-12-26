import { expect, test, type Page } from "@playwright/test";
import { draftSymbols } from "../src/draftSymbols";
import type { Part } from "../src/types";
import { restoreOutput, type Power, type SupplySettings, type TimerCursor } from "../src/instruments/powerTypes";
import { bench } from "./fixtures/bench";

const settings = (): SupplySettings => ({
  channels: Array.from({ length: 3 }, () => ({ volts: 5, currentLimit: 1, ovpVolts: null, ocpAmperes: null })),
  tracking: { mode: "independent", channels: [false, false], output: false },
  programs: [null, null, null],
});
const idle = (): TimerCursor => ({ enabled: false, group: null, cycle: 0, nextPs: null, stop: null });

async function placed(page: Page)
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
  }, { parts: [supply], selected: [8], instrumentTerminals: { 8: [true, true, true, true, true, true] } });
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
  return { calls, saved, panel, monitor, select, field, edit, button, advance: (seconds: number) => { elapsed = seconds; } };
}

test("placed DP832 follows only the leading voltage and optionally the output switch", async ({ page }, info) =>
{
  const { panel, monitor, select, field, edit, button, calls, saved } = await placed(page);
  await button("Track CH1").click();
  await button("Track on/off").click();
  await edit("Voltage", "12 V");
  await select(2);
  await expect(field("Voltage")).toBeDisabled();
  await expect(field("Voltage")).toHaveValue("12 V");
  await expect(button("Out 2")).toBeDisabled();
  await edit("Current limit", "400 mA");
  await button("Out 1").click();
  await expect(monitor).toContainText("CC10 V1 A10 W");
  await expect(monitor).toContainText("CC8 V400 mA3.2 W");
  await panel.screenshot({ path: info.outputPath("tracking.png") });
  await button("Track CH2").click();
  await button("Track CH1").click();
  await edit("Voltage", "6 V");
  await select(1);
  await expect(field("Voltage")).toBeDisabled();
  await expect(field("Voltage")).toHaveValue("6 V");
  await panel.getByLabel("Tracking mode").selectOption("synchronous");
  await expect(field("Voltage")).toBeEnabled();
  await button("Track on/off").click();
  await button("Out 1").click();
  await expect(button("Out 2")).toHaveAttribute("aria-pressed", "true");
  await button("Track CH1").click();
  await expect(button("Track CH2")).toHaveAttribute("aria-pressed", "false");
  await select(3);
  await expect(field("Voltage")).toHaveValue("5 V");
  await expect(button("Track CH1")).toHaveCount(0);
  await expect.poll(() => saved.get("supply")?.settings.tracking?.channels).toEqual([false, false]);
  const added = calls.find(a => a.type === "addSupply");
  expect(added?.type === "addSupply" && added.channels.map(c => c.port)).toEqual([1, 2, 3].map(i =>
    ({ type: "voltage", leads: ["+", "-"].map(sign => ({ type: "pin", value: { part: 8, name: "CH" + i + sign } })) })));
});

test("placed DP832 previews groups, arms while off and locks timing until stopped", async ({ page }, info) =>
{
  const { panel, monitor, button, saved, advance, field } = await placed(page);
  await button("Timer").click();
  const input = (label: string) => panel.getByLabel(label, { exact: true });
  await input("Groups").fill("3");
  for (const [i, v, a, t] of [[0, 3, 1, 1], [1, 12, 0.6, 2], [2, 5, 0.8, 1]])
  {
    await input("Group " + i + " voltage").fill(String(v));
    await input("Group " + i + " current limit").fill(String(a));
    await input("Group " + i + " duration").fill(String(t));
  }
  await input("Cycles").fill("2");
  const end = panel.getByRole("combobox", { name: "End state" });
  await end.selectOption("last");
  await expect(panel.getByRole("img", { name: "Timer voltage and current limit versus time" })).toBeVisible();
  await expect(panel).toContainText("Page · 4 s");
  await button("Apply program").click();
  await button("Enable timer").click();
  await expect(panel).toContainText("Armed · waiting for output");
  await expect(input("Group 0 voltage")).toBeDisabled();
  await expect(button("Apply program")).toBeDisabled();
  await button("Out 1").click();
  await expect(monitor).toContainText("CV3 V300 mA900 mW");
  advance(1);
  await expect(panel).toContainText("Cycle 1 · Group 1");
  await expect(monitor).toContainText("CC6 V600 mA3.6 W");
  await panel.screenshot({ path: info.outputPath("timer.png") });
  await button("Setpoints").click();
  await expect(field("Voltage")).toBeDisabled();
  await expect(field("Voltage")).toHaveValue("12 V");
  await button("Timer").click();
  await button("Stop timer").click();
  await expect(input("Groups")).toBeEnabled();
  await input("Continuous").check();
  await expect(end).toBeDisabled();
  await expect(input("Cycles")).toBeDisabled();
  await input("Group 1 duration").fill("0");
  await expect(button("Apply program")).toBeDisabled();
  await input("Group 1 duration").fill("1");
  await button("Apply program").click();
  await expect.poll(() => saved.get("supply")?.settings.programs?.[0]?.cycles).toBeNull();
});

test("placed DP832 timer pages 2048 groups and rejects invalid CH3 settings", async ({ page }) =>
{
  const { panel, button, select, saved } = await placed(page);
  await select(3);
  await button("Timer").click();
  await panel.getByLabel("Groups").fill("2049");
  await expect(button("Apply program")).toBeDisabled();
  await panel.getByLabel("Groups").fill("2048");
  await button("Next").click();
  await panel.getByLabel("Group 6 voltage").fill("6");
  await expect(button("Apply program")).toBeDisabled();
  await panel.getByLabel("Group 6 voltage").fill("3");
  await button("Previous").click();
  await button("Apply program").click();
  await expect.poll(() => saved.get("supply")?.settings.programs?.[2]?.groups.length).toBe(2048);
  expect(saved.get("supply")?.settings.programs?.[2]?.groups[6].volts).toBe(3);
});

test("a rebuilt circuit cannot power a follower directly or resume an interrupted timer", () =>
{
  const profile = settings();
  profile.tracking = { mode: "independent", channels: [false, true], output: true };
  const panel = { settings: profile, enabled: [true, true, true], timers: [idle(), idle(), idle()] };
  expect([0, 1, 2].map(i => restoreOutput(panel, i))).toEqual([false, true, true]);
  panel.timers[1].enabled = true;
  expect([0, 1, 2].map(i => restoreOutput(panel, i))).toEqual([false, false, true]);
});
