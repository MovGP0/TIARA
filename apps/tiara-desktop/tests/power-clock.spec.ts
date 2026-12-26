import { readFile } from "node:fs/promises";
import { expect, test, type Locator, type Page } from "@playwright/test";
import { advanceTicks, tickPs, tickReading, tickSeconds, toTick } from "../src/instruments/powerClock";
import type { Power, LoadSettings } from "../src/instruments/powerTypes";
import { draftSymbols } from "../src/draftSymbols";
import type { Part } from "../src/types";
import { bench } from "./fixtures/bench";
import { legacy, reading } from "./fixtures/load";
import { placed } from "./fixtures/supply";

const before = 9_007_199_254_740_990;
const safe = 9_007_199_254_740_991;
const edge = "9007199254740992";
const after = "9007199254740993";
const hours80 = "288000000000000000";

test("DC clock keeps every picosecond when switching between numeric and decimal transport", () =>
{
  const ticks = [before, safe, edge, after];
  const seconds = ["9007.19925474099", "9007.199254740991", "9007.199254740992", "9007.199254740993"];
  expect(ticks.map(tickSeconds)).toEqual(seconds);
  expect(seconds.map(advanceTicks)).toEqual(ticks);
  for (const [i, value] of ticks.entries())
  {
    expect(toTick(tickPs(value))).toBe(value);
    if (i) { expect(tickPs(value) - tickPs(ticks[i - 1])).toBe(1n); }
  }
  expect(advanceTicks("1e-12")).toBe(1);
  expect(advanceTicks("288000")).toBe(hours80);
  expect(advanceTicks("1000000")).toBe("1000000000000000000");
  expect(tickReading(2_250_000_000)).toBe("2.25 ms");
  expect(tickReading(1)).toBe("1 ps");
  for (const invalid of ["", "0", "-1", "1e-13", "1.0000000000001", "1000000.000000000001", "1e1000"])
  { expect(advanceTicks(invalid)).toBeNull(); }
  for (const invalid of [safe + 1, -1, 0.1, "123.4", "1e8", "1000000000000000001"])
  { expect(() => tickPs(invalid)).toThrow(); }
});

async function csv(page: Page, button: Locator)
{
  const pending = page.waitForEvent("download");
  await button.click();
  const file = await pending;
  return (await readFile(await file.path(), "utf8")).trim().split("\n");
}

test("placed load advances the paused DC clock across the boundary and captures an 80-hour roll", async ({ page }, info) =>
{
  await page.setViewportSize({ width: 1300, height: 1280 });
  const part: Part = { id: 8, kind: "ElectronicLoad", label: "EL1", value: "", at: { x: 20, y: 20 },
    rotation: "None", mirrored: false, locked: false, hidden: false,
    pins: draftSymbols.ElectronicLoad.pins.map(({ name, x, y }) => ({ name, offset: { x, y } })) };
  const host: Power<LoadSettings> = { settings: legacy(), enabled: [false], readings: [reading("off")],
    waveform: { mode: "roll", quantity: "current", seconds: 8, enabled: true, paused: false, samples: [] } };
  const { calls } = await bench(page, { load: host.settings }, (action, status) =>
  {
    if (action.type === "addLoad")
    {
      status.devices.push({ instance: "8", load: host,
        channels: action.channels.map(c => ({ number: c.number, kind: c.port.type, frequencyHz: null, units: [] })) });
      return "8";
    }
    if (action.type === "advancePower")
    {
      // Only replay sparse native samples. Clock math in the UI is tested
      // against explicit decimal strings, independent of production helpers.
      const next = status.lastPs == null ? 0n : BigInt(status.lastPs) + BigInt(action.deltaPs);
      const atPs = next > BigInt(safe) ? String(next) : Number(next);
      status.lastPs = atPs;
      host.waveform!.samples.push({ atPs, volts: 5, amperes: 1, gap: false });
    }
    else if (action.type === "load" && typeof action.control === "object")
    {
      const c = action.control;
      if ("output" in c) { host.enabled[0] = c.output.enabled; host.readings = [reading("cc", 5, 1)]; }
      if ("display" in c && "view" in c.display) { Object.assign(host.waveform!, c.display.view); }
    }
    else if (action.type !== "acquire") { throw new Error("Unexpected action " + action.type); }
    return null;
  }, { parts: [part], selected: [8], instrumentTerminals: { 8: [true, true, false, false] } });
  await page.getByRole("button", { name: "Open EL1 · Electronic load" }).click();
  const panel = page.getByRole("region", { name: "EL1 · Simulated Electronic load" });
  const button = (name: string) => panel.getByRole("button", { name, exact: true });
  await button("Pause clock").click();
  const delta = panel.getByLabel("Advance by (s)");
  await delta.fill("0.0000000000001");
  await expect(button("Advance")).toBeDisabled();
  const range = panel.getByRole("textbox", { name: "Time range" });
  await range.fill("288000 s");
  await range.press("Enter");
  await expect(panel.getByRole("img", { name: "Load current over 80 h" })).toBeVisible();
  await button("Input").click();
  await button("Log data").click();
  const advances = [
    ["1", "0"], ["9007.19925474099", "9007.19925474099"], ["1e-12", "9007.199254740991"],
    ["1e-12", "9007.199254740992"], ["1e-12", "9007.199254740993"], ["278992.800745259007", "288000"],
  ];
  for (const [step, time] of advances)
  {
    await delta.fill(step);
    await button("Advance").click();
    await expect(panel.locator(".power-clock b")).toHaveText(time + " s");
  }
  await button("Stop log").click();
  expect(calls.filter(a => a.type === "acquire")).toHaveLength(0);
  expect(calls.flatMap(a => a.type === "advancePower" ? [a.deltaPs] : []))
    .toEqual([1e12, before, 1, 1, 1, "278992800745259007"]);
  const cursor = panel.getByRole("slider", { name: "Waveform sample" });
  for (const index of [4, 3, 2])
  {
    await cursor.press("ArrowLeft");
    await expect(cursor).toHaveAttribute("aria-valuetext", advances[index][1] + " s · 1 A");
    await expect(panel).toContainText("Δt 1 ps");
  }
  await panel.screenshot({ path: info.outputPath("load-clock.png") });
  const rows = await csv(page, button("Capture CSV"));
  const ticks = [0, before, safe, edge, after, hours80];
  expect(rows.slice(1).map(row => row.split(",").slice(0, 2)))
    .toEqual(ticks.map((tick, i) => [String(tick), advances[i][1]]));
  const log = await csv(page, button("CSV"));
  expect(log.slice(1)).toEqual(ticks.flatMap((tick, i) =>
    ["5,V", "1,A", "5,W"].map(value => [i, "ps", tick, 1, value].join(","))));
  await button("Resume clock").click();
  await expect(delta).toHaveCount(0);
  await expect.poll(() => calls.some(a => a.type === "acquire")).toBe(true);
});

test("placed supply keeps exact deadlines, recorded times and one-picosecond trigger transitions", async ({ page }, info) =>
{
  await page.setViewportSize({ width: 1300, height: 1260 });
  const { button, panel, host } = await placed(page, (device, control, status) =>
  {
    if (control === "reset") { return; }
    if ("timer" in control && control.timer.enabled) { device.timers![0].nextPs = "99999000000000001"; }
    if ("recorder" in control)
    {
      const record = control.recorder;
      if (record === "stop") { device.recorder = { ...device.recorder!, running: false, stop: "manual" }; }
      else if (typeof record === "object" && "start" in record)
      {
        device.recorder = { running: true, periodSeconds: record.start, stop: null, analysis: null,
          samples: ["99999000000000001", "199998000000000001"].map((atPs, i) => ({
            seconds: (i + 1) * 99999, atPs, channels: [1, 2, 3].map(volts => ({ volts, amperes: 1, watts: volts })),
          })) };
      }
    }
    device.triggers = [{ connected: true, high: false, nextPs: after, trace: [
      { atPs: safe, high: true }, { atPs: edge, high: false },
    ] }];
    status.lastPs = device.recorder?.samples.at(-1)?.atPs ?? device.triggers[0].trace.at(-1)!.atPs;
  });
  const spin = (name: string) => panel.getByRole("spinbutton", { name, exact: true });
  await button("Timer").click();
  await spin("Group 0 duration").fill("99999");
  await expect(panel).toContainText("Page · 99999 s");
  await button("Apply program").click();
  await button("Enable timer").click();
  await expect(panel).toContainText("Next change · 99999.000000000001 s");
  await button("Stop timer").click();
  await button("Delayer").click();
  await spin("Group 0 delay").fill("99999");
  await spin("Group 1 delay").fill("0.000000000001");
  await expect(panel).toContainText("Page · 99999.000000000001 s");
  await button("Apply delay").click();
  await expect.poll(() => host.settings.delays?.[0]?.groups.map(g => g.seconds)).toEqual([99999, 1e-12]);
  await button("Trigger").click();
  await expect(panel).toContainText("Last transition · 9007.199254740992 s");
  await expect(panel.locator(".power-clock b")).toHaveText("9007.199254740992 s");
  await expect(panel).toContainText("Next · 9007.199254740993 s");
  await expect(panel.locator('svg[aria-label="Digital transitions"] path')).toHaveAttribute("d", "M0 8 H195 V40 H400");
  await button("Recorder").click();
  await spin("Period (s)").fill("99999");
  await button("Start recorder").click();
  await expect(panel).toContainText("2 / 2048 samples · 199998 s");
  await button("Stop recorder").click();
  const cursor = panel.getByRole("slider", { name: "Current sample" });
  await expect(panel).toContainText("t = 99999.000000000001 s");
  await cursor.press("ArrowRight");
  await expect(panel).toContainText("t = 199998.000000000001 s");
  await expect(panel.locator(".power-clock b")).toHaveText("199998.000000000001 s");
  await panel.screenshot({ path: info.outputPath("supply-clock.png") });
  const rows = await csv(page, button("Export record"));
  expect(rows[0]).toBe("elapsed_s,channel,volts,amperes,watts,time_ps,time_s");
  expect(rows[1]).toBe("99999,1,1,1,1,99999000000000001,99999.000000000001");
  expect(rows[6]).toBe("199998,3,3,1,3,199998000000000001,199998.000000000001");
});
