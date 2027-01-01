import { expect, test } from "@playwright/test";
import { readFile } from "node:fs/promises";
import { bench } from "./fixtures/bench";
import { draftSymbols } from "../src/draftSymbols";
import { Recording } from "../src/instruments/recording";
import { DeviceBank, DeviceRuntime } from "../src/instruments/deviceRuntime";
import type { InstrumentStream } from "../src/instruments/stream";
import type { View } from "../src/instruments/types";
import type { ScopeSettings } from "../src/instruments/scopeTypes";
import type { Part } from "../src/types";

const settings: ScopeSettings = {
  channels: Array.from({ length: 4 }, () => ({ enabled: true, voltsPerDiv: 1, offsetVolts: 0 })),
  secondsPerDiv: 0.0002, positionDiv: 0,
  trigger: { source: 0, slope: "rising", levelVolts: 0, auto: true },
  cursors: { enabled: false, source: 0, timeDiv: [-1, 1], voltageDiv: [-1, 1] },
};

test("a hidden scope keeps its frame archive and shunt without a CSV logger", () =>
{
  const runtime = new DeviceRuntime(7, "Oscilloscope", "oscilloscope", 3, () => {});
  let publish!: (value: View) => void;
  let removed = 0;
  const stream = {
    set: (_key: symbol, _settings: unknown, receive: (value: View) => void) => { publish = receive; },
    remove: () => { removed++; },
  } as unknown as InstrumentStream;
  runtime.attach(stream, { channels: [], mode: { type: "waveform" }, stepPs: 1, frames: 1 }, () => {});
  const emit = (recording: boolean, times: number[], loaded = false) => publish({
    state: "live", frames: [], measurements: [], ended: false, device: { instance: "7", channels: [], scope: {
      mode: recording ? "run" : "stop", capture: null, stored: null,
      settings: { ...settings, channels: settings.channels.map((c, i) => ({ ...c, loaded: loaded && i === 0 })) },
      frames: { recording, segmented: false, selected: null, reason: null, settings: null, times,
        previews: [], limit: 2, capacity: 16 },
    } },
  });
  emit(true, []);
  runtime.detach();
  emit(false, [0.1, 0.2]);
  expect(runtime.inRack).toBe(true);
  expect(runtime.scopeStatus).toContain("2 frames");
  expect(runtime.log.length).toBe(0);
  expect(removed).toBe(0);
  emit(false, [], true);
  runtime.detach();
  expect(runtime.scopeStatus).toContain("1 MΩ");
  expect(removed).toBe(0);
  runtime.disconnect();
  expect(removed).toBe(1);
});

test("roll logs only new timestamps and replay leaves CSV history unchanged", () =>
{
  const log = new Recording();
  const push = (times: number[], selected: number | null = null) => log.append({
    state: "live", frames: [], measurements: [], ended: false, device: { instance: "1", channels: [], scope: {
      settings: { ...settings, channels: settings.channels.map(c => ({ ...c, unit: "A" })) },
      mode: "stop", stored: null, capture: { startSeconds: 0, timesSeconds: times, stepSeconds: 1, triggerSeconds: null,
        channels: [{ volts: times.map(t => 2 * t), measurements: { minVolts: 0, maxVolts: 8, peakToPeakVolts: 8,
          meanVolts: 4, rmsVolts: 5, frequencyHz: null } }] },
      frames: { recording: false, segmented: false, selected, reason: null, settings: null, times: [1, 2],
        previews: [], limit: 2, capacity: 16 },
    } },
  });
  push([1, 2]); push([2, 4]);
  expect(log.length).toBe(3);
  const csv = log.csv();
  expect(csv).toContain("seconds,4,1,8,A");
  expect(push([0, 1], 0)).toBe(false);
  expect(log.csv()).toBe(csv);
});

test("XY logs only new pairs, keeps time and starts over on a new acquisition", () =>
{
  const log = new Recording();
  const sample = (instance: string, times: number[]): Extract<View, { state: "live" }> => ({
    state: "live", frames: [], measurements: [], ended: false, device: { instance, channels: [], xy: {
      paused: false, settings: { axis: "signal", mode: "momentary", sampleRateHz: 1e9, window: 1,
        xPerDiv: 1, yPerDiv: 1, xOffset: 0, yOffset: 0, cursors: { enabled: false, xDiv: [], yDiv: [] } },
      points: times.map(atPs => ({ atPs, x: atPs / 1000, y: -atPs / 1000 })),
    } },
  });
  log.append(sample("1", [1000, 2000]));
  expect(log.append(sample("1", [1000, 2000]))).toBe(false);
  log.append(sample("1", [2000, 3000]));
  log.append(sample("2", [1000]));
  expect(log.length).toBe(8);
  expect(log.csv().trim().split("\n").slice(-4)).toEqual([
    "1,ps,3000,1,3,V", "1,ps,3000,2,-3,V", "2,ps,1000,1,1,V", "2,ps,1000,2,-1,V",
  ]);
});

test("a full log drops the oldest values and clears independently", () =>
{
  const log = new Recording();
  for (let i = 0; i < 65538; i++)
  {
    log.append({ state: "live", device: { instance: "1", channels: [] }, frames: [], ended: false,
      measurements: [{ type: "ammeter", reading: { type: "value", amperes: i }, held: false, channel: 0, instance: "1" }] });
  }
  expect(log.wrapped).toBe(true);
  expect(log.length).toBe(65536);
  const rows = log.csv().trim().split("\n");
  expect(rows[1]).toBe("2,sample,2,1,2,A");
  expect(rows.at(-1)).toBe("65537,sample,65537,1,65537,A");
  log.clear();
  expect(log.wrapped).toBe(false);
  expect(log.length).toBe(0);
});

test("a running scope updates the quick voltage panel on its own sample clock", async ({ page }) =>
{
  const parts: Part[] = ["Oscilloscope", "Voltmeter"].map((kind, index) => ({
    id: index + 1, kind, label: index ? "VM1" : "OSC1", value: "", at: { x: 16 + index * 16, y: 13 },
    rotation: "None", mirrored: false, hidden: false, locked: false,
    pins: draftSymbols[kind].pins.map(({ name, x, y }) => ({ name, offset: { x, y } })),
  }));
  const { calls } = await bench(page, { oscilloscope: settings, voltmeter: { mode: "dc" } }, (action, status) =>
  {
    if (action.type === "addScope")
    {
      status.ports.push("schematicVoltmeter");
      status.devices.push({ instance: "1", channels: [{ number: 1, kind: "voltage", frequencyHz: null, units: ["V"] }],
        scope: { settings: action.settings, mode: "stop", capture: null, stored: null } });
      return "1";
    }
    if (action.type === "add")
    {
      status.devices.push({ instance: "2", channels: [{ number: 0, kind: "schematicVoltmeter", frequencyHz: null, units: ["V"] }] });
      return "2";
    }
    if (action.type === "scope" && action.control === "run") { status.devices[0].scope!.mode = "run"; }
    else if (action.type === "acquire" && action.instance === "1")
    {
      const meter = status.devices[1];
      if (meter)
      {
        meter.quick = [{ instance: meter.instance, channel: 0, type: "voltmeter", held: false,
          reading: { type: "value", volts: 10 / (2 + 1000 / 10e6) } }];
      }
    }
    else { throw new Error("Unexpected action " + action.type); }
    return null;
  }, { parts, selected: [1], instrumentTerminals: { 1: [true, true] },
    quickMeters: [{ id: 2, device: "voltmeter", positive: "IN", reference: "OUT", branch: null, error: null }] });
  await page.getByRole("button", { name: "Open OSC1 · Oscilloscope" }).click();
  const scope = page.getByRole("region", { name: "OSC1 · Simulated oscilloscope" });
  await scope.getByRole("button", { name: "Run", exact: true }).click();
  await expect.poll(() => calls.some(a => a.type === "acquire")).toBe(true);
  await page.getByRole("button", { name: "Open meter VM1" }).press("Enter");
  await expect(page.getByRole("region", { name: "Voltmeter VM1" }).locator("output")).toHaveText("4.99975 V");
  expect(calls.filter(a => a.type === "start")).toHaveLength(1);
  expect(calls.some(a => a.type === "acquire" && a.instance === "2")).toBe(false);
});

test("two placed scopes keep separate logs when their panels close", async ({ page }) =>
{
  const parts: Part[] = [1, 2].map(id => ({
    id, kind: "Oscilloscope", label: "OSC" + id, value: "", at: { x: 16 * id, y: 13 },
    rotation: "None", mirrored: false, hidden: false, locked: false,
    pins: draftSymbols.Oscilloscope.pins.map(({ name, x, y }) => ({ name, offset: { x, y } })),
  }));
  let clock = 0;
  let next = 0;
  const { calls } = await bench(page, { oscilloscope: settings }, (action, status) =>
  {
    if (action.type === "addScope")
    {
      const instance = String(++next);
      status.devices.push({ instance, channels: [{ number: 1, kind: "voltage", frequencyHz: null, units: ["V"] }],
        scope: { settings: action.settings, mode: "stop", capture: null, stored: null } });
      return instance;
    }
    if (action.type === "scope" && action.control === "run")
    {
      status.devices.find(d => d.instance === action.instance)!.scope!.mode = "run";
    }
    else if (action.type === "acquire")
    {
      clock++;
      for (const { instance, scope } of status.devices)
      {
        if (scope?.mode !== "run") { continue; }
        const v = Number(instance);
        scope.capture = { startSeconds: clock, stepSeconds: 1e-6, triggerSeconds: null,
          channels: [{ volts: [v, v], measurements: { meanVolts: v, minVolts: v, maxVolts: v,
            rmsVolts: v, peakToPeakVolts: 0, frequencyHz: null } }, null, null, null] };
      }
    }
    else { throw new Error("Unexpected action " + action.type); }
    return null;
  }, { parts, selected: [1], instrumentTerminals: { 1: [true, true], 2: [true, true] } });
  for (const id of [1, 2])
  {
    if (id === 2) { await page.locator('[data-part-id="2"] .part-hit').click(); }
    await page.getByRole("button", { name: "Open OSC" + id + " · Oscilloscope" }).click();
    const scope = page.getByRole("region", { name: "OSC" + id + " · Simulated oscilloscope" });
    await expect(scope).toContainText("CH1+ · Connected");
    await scope.getByRole("button", { name: "Run", exact: true }).click();
    await scope.getByRole("button", { name: "Math", exact: true }).click();
    await expect(scope.getByLabel("Trace label")).toHaveValue("Math1");
    await scope.getByLabel("Trace label").fill("Unit " + id);
    await scope.getByRole("button", { name: "Math1", exact: true }).click();
    await expect(scope.locator(".scope-math")).toHaveCount(1);
    await scope.getByRole("button", { name: "Display", exact: true }).click();
    await expect(scope.getByRole("button", { name: "X/Y mode" })).toHaveAttribute("aria-pressed", "false");
    if (id === 1) { await scope.getByRole("button", { name: "X/Y mode" }).click(); }
    await scope.getByRole("button", { name: "Log data" }).click();
    await expect(scope.locator(".vi-record span")).not.toHaveText("0");
    await scope.getByRole("button", { name: "Close oscilloscope" }).click();
    await expect(scope).toHaveCount(0);
  }
  const first = page.getByRole("group", { name: "OSC1 data log" });
  const second = page.getByRole("group", { name: "OSC2 data log" });
  const initial = Number(await first.locator("span").textContent());
  await expect.poll(async () => Number(await first.locator("span").textContent())).toBeGreaterThan(initial);
  await page.getByRole("button", { name: "Show OSC1" }).click();
  const reopened = page.getByRole("region", { name: "OSC1 · Simulated oscilloscope" });
  await expect(reopened.getByRole("button", { name: "Stop log" })).toBeVisible();
  await reopened.getByRole("button", { name: "Math", exact: true }).click();
  await expect(reopened.getByLabel("Trace label")).toHaveValue("Unit 1");
  await expect(reopened.getByRole("img", { name: "X/Y voltage plot" })).toBeVisible();
  await expect(first).toHaveCount(1);
  const resumed = Number(await first.locator("span").textContent());
  await expect.poll(async () => Number(await first.locator("span").textContent())).toBeGreaterThan(resumed);
  await reopened.getByRole("button", { name: "Close oscilloscope" }).click();
  await expect(reopened).toHaveCount(0);
  await first.getByRole("button", { name: "Stop log" }).click();
  const stopped = await first.locator("span").textContent();
  const stillRunning = Number(await second.locator("span").textContent());
  await expect.poll(async () => Number(await second.locator("span").textContent())).toBeGreaterThan(stillRunning);
  await expect(first.locator("span")).toHaveText(stopped!);
  await second.getByRole("button", { name: "Stop log" }).click();
  await page.getByRole("tab", { name: "Other" }).press("Enter");
  await expect(first).toHaveCount(0);
  await page.getByRole("tab", { name: "Test", exact: true }).press("Enter");
  await expect(first.locator("span")).toHaveText(stopped!);
  for (const [i, log] of [first, second].entries())
  {
    const download = page.waitForEvent("download");
    await log.getByRole("button", { name: "CSV" }).click();
    const csv = await readFile(await (await download).path(), "utf8");
    const rows = csv.trim().split("\n").slice(1);
    expect(rows.length).toBeGreaterThan(0);
    expect(rows.every(line => line.endsWith("," + (i + 1) + ",V"))).toBe(true);
  }
  expect(calls.filter(a => a.type === "addScope").map(a => a.channels)).toEqual(parts.map(({ id }) =>
    [{ number: 1, port: { type: "voltage", leads: ["CH1+", "CH1-"].map(name => ({ type: "pin", value: { part: id, name } })) } }]));
});

test("meter CSV counts completed conversions once and identifies alternating readings", () =>
{
  const log = new Recording();
  const push = (at: number | null, secondary = false) => log.append({
    state: "live", frames: [], measurements: [], ended: false, device: { instance: "1", channels: [], meter: {
      settings: { mode: "dcVolts", secondary: "acVolts" }, held: false,
      schedule: { armed: true, completed: 1, nextPs: 100, lastReadingPs: at, secondary },
      reading: { type: "value", value: 5, unit: "V" }, secondary: { type: "value", value: 1.5, unit: "V" },
    } },
  });
  expect(push(null)).toBe(false);
  expect(push(0)).toBe(true);
  expect(push(0)).toBe(false);
  expect(push(10, true)).toBe(true);
  expect(push(10, true)).toBe(false);
  expect(log.csv()).toContain("ps,0,1,5,V");
  expect(log.csv()).toContain("ps,10,2,1.5,V");
  expect(log.length).toBe(2);
});

test("placed devices keep stable preference slots until their part is replaced", () => {
  const bank = new DeviceBank();
  const first = bank.get(7, "Scope", "oscilloscope");
  const second = bank.get(8, "Scope", "oscilloscope", 3);
  const meter = bank.get(9, "Meter", "multimeter");
  expect([first.slot, second.slot, meter.slot]).toEqual([3, 4, 3]);
  expect(bank.get(7, "Scope", "oscilloscope", 5)).toBe(first);
  first.toggle();
  expect(bank.recordings()).toEqual([first]);
  const hide = first.show();
  expect(bank.recordings()).toHaveLength(0);
  hide();
  expect(bank.recordings()).toEqual([first]);

  bank.reconcile([{ id: 7, kind: "Meter" }, { id: 8, kind: "Scope" }]);
  expect(first.recording).toBe(false);
  expect(bank.recordings()).toHaveLength(0);
  expect(bank.get(8, "Scope", "oscilloscope")).toBe(second);
  expect(bank.get(10, "Scope", "oscilloscope").slot).toBe(3);
  bank.dispose();
});
