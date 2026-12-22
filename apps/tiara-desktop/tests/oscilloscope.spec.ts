import { expect, test, type Page } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import { emptyAnalysis } from "../src/analysis";
import type { Action, Channel, Status } from "../src/instruments/types";
import type { Capture, Scope, ScopeSettings } from "../src/instruments/scopeTypes";
import type { PreferenceAction } from "../src/instruments/preferenceTypes";
import { mockTauri } from "./fixtures/tauri";

const initial: ScopeSettings = {
  channels: Array.from({ length: 4 }, () => ({ enabled: true, voltsPerDiv: 1, offsetVolts: 0 })),
  secondsPerDiv: 0.0002, positionDiv: 0,
  trigger: { source: 0, slope: "rising", levelVolts: 0, auto: true },
  cursors: { enabled: false, source: 0, timeDiv: [-1, 1], voltageDiv: [-1, 1] },
};

// Only the browser test supplies an analytical source. The panel must draw the
// returned samples, including changes in amplitude and phase between sweeps.
function sweep(channels: Channel[], amplitude: number, startSeconds: number): Capture
{
  const stepSeconds = 4e-6;
  return { startSeconds, stepSeconds, triggerSeconds: startSeconds + 1e-3,
    channels: initial.channels.map((_, i) =>
    {
      if (!channels.some(c => c.number === i + 1)) { return null; }
      const volts = Array.from({ length: 501 }, (_, n) =>
      {
        const angle = 2 * Math.PI * 1000 * n * stepSeconds;
        return i === 3 ? (n % 250 < 125 ? 3 : 0) : amplitude * Math.sin(angle + i * Math.PI / 3);
      });
      const minVolts = Math.min(...volts);
      const maxVolts = Math.max(...volts);
      return { volts, measurements: { minVolts, maxVolts, peakToPeakVolts: maxVolts - minVolts,
        meanVolts: i === 3 ? 1.5 : 0, rmsVolts: (i === 3 ? 3 : amplitude) / Math.SQRT2, frequencyHz: 1000 } };
    }) };
}

async function open(page: Page)
{
  const calls: Action[] = [];
  let amplitude = 1;
  let revision = 0;
  let settings = initial;
  let leads: Channel[] = [];
  let scope: Scope;
  let time = 0;
  const status: Status = { owner: "Test:[]", devices: [], session: null, revision: "0", lastPs: null,
    ready: false, mode: null, ports: ["voltage"], maxFrames: 2000, maxReadings: 8000 };
  await page.exposeFunction("preferences", (action: PreferenceAction<"oscilloscope">) =>
  {
    expect(action.key).toEqual({ device: "oscilloscope", slot: 1 });
    if (action.type === "save")
    {
      expect(action.revision).toBe(revision++);
      settings = action.profile.settings;
    }
    return { version: 1, slot: 1, revision, profile: { device: "oscilloscope", settings } };
  });
  await page.exposeFunction("instrument", (action: Action) =>
  {
    calls.push(action);
    if ("target" in action)
    {
      expect(action.target).toEqual({ session: status.session, revision: status.revision });
    }
    let added = null;
    switch (action.type)
    {
      case "status": break;
      case "start":
        expect(action.mode.type).toBe("waveform");
        status.ready = true;
        status.mode = action.mode;
        status.session = "Test/" + status.revision;
        break;
      case "addScope": case "update":
        if (action.type === "addScope")
        {
          added = "1";
          scope = { mode: "stop", capture: null, stored: null, settings: action.settings };
        }
        scope.capture = null;
        leads = action.channels;
        status.devices = [{ instance: "1", scope,
          channels: leads.map(c => ({ number: c.number, kind: c.port.type, frequencyHz: null, units: ["V"] })) }];
        break;
      case "scope":
        if (typeof action.control === "object") { scope.settings = action.control.settings; }
        else if (action.control === "store") { scope.stored = scope.capture; }
        else if (action.control === "clearStorage") { scope.stored = null; }
        else if (action.control === "reset") { scope.capture = null; }
        else if (action.control === "autoSetup") { scope.settings = { ...scope.settings, secondsPerDiv: 0.0005 }; }
        else { scope.mode = action.control; }
        break;
      case "acquire":
        expect(scope.mode).not.toBe("stop");
        scope.capture = sweep(leads, amplitude, time);
        time += 0.002;
        if (scope.mode === "single") { scope.mode = "stop"; }
        break;
      case "stop": status.ready = false; status.session = null; status.devices = []; break;
      default: throw new Error("Unexpected action " + action.type);
    }
    if (action.type !== "status" && action.type !== "acquire") { status.revision = String(Number(status.revision) + 1); }
    return { type: "status", status, added };
  });
  await mockTauri(page, ({ empty, analysis }) =>
  {
    const parts = [1, 2, 3, 4].map(id => ({
      id, hidden: false, locked: false, mirrored: false, rotation: "None", kind: "V",
      label: "V" + id, value: "1", at: { x: 8 + (id - 1) * 12, y: 12 }, pins: [{ name: "+", offset: { x: 0, y: -2 } }],
    }));
    const documents = ["Test", "Other"].map(name => ({ name, id: name, modified: false }));
    const sheet = { ...empty, documentId: "Test", interactiveOwner: "Test:[]", parts, documents,
      wires: [{ id: 8, from: { x: 8, y: 10 }, to: { x: 10, y: 10 }, kind: "Wire" }] };
    const ports = window as unknown as { instrument: (a: unknown) => unknown; preferences: (a: unknown) => unknown };
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: { invoke: (command: string, args: Record<string, unknown> = {}) =>
    {
      switch (command)
      {
        case "instrument_preferences": return ports.preferences(args.action);
        case "instrument_action": return ports.instrument(args.action);
        case "analysis_status": return analysis;
        case "library_snapshot": return { installed: true, totalModels: 0, categories: [], groups: [] };
        case "interactive_status": return { owner: sheet.interactiveOwner, epoch: "1", mode: "dc", running: false, busy: false, analysis };
        case "activate_document": sheet.documentId = String(args.id); sheet.interactiveOwner = args.id + ":[]"; break;
      }
      return structuredClone(sheet);
    } } });
  }, { empty: emptySnapshot, analysis: emptyAnalysis });
  await page.goto("/");
  const launch = async () =>
  {
    for (const id of ["mnTM", "Oscilloscope", "mnSCPVirtual"])
    {
      await page.locator('[data-command-id="' + id + '"]').press("Enter");
    }
  };
  await launch();
  const region = page.getByRole("region", { name: "Simulated oscilloscope" });
  const button = (name: string) => region.getByRole("button", { name, exact: true });
  const connect = async (index: number) =>
  {
    await region.locator(".scope-channels .vi-key").nth(index - 1).press("Space");
    await region.getByLabel("CH" + index + " probe").selectOption({ label: "V" + index + " · +" });
    await expect(button("Run")).toBeEnabled();
  };
  await expect(region).toContainText("disconnected");
  return { calls, region, launch, connect, button, setAmplitude: (value: number) => { amplitude = value; } };
}

test("four channels, cursor readings, storage and single-shot freeze", async ({ page }, info) =>
{
  const { calls, region, connect, button, setAmplitude } = await open(page);
  await expect(button("Run")).toBeDisabled();
  for (const index of [1, 2, 3, 4]) { await connect(index); }
  await region.locator(".scope-channels .vi-key").first().press("Space");
  await button("Run").press("Enter");
  await expect(region.locator(".scope-samples polyline")).toHaveCount(4);
  await expect(region).toContainText("707.107 mV");
  await expect(region).toContainText("1 kHz");
  await expect(region.getByLabel("Range")).toHaveCount(0);
  await page.setViewportSize({ width: 1366, height: 768 });
  expect(await region.evaluate(element => element.getBoundingClientRect().bottom <= innerHeight)).toBe(true);
  await region.screenshot({ path: info.outputPath("live.png") });
  await button("Store").press("Space");
  const stored = region.locator(".scope-reference polyline").first();
  await expect(stored).toBeVisible();
  const prior = await stored.getAttribute("points");
  setAmplitude(2);
  await expect(region).toContainText("1.41421 V");
  await expect(stored).toHaveAttribute("points", prior!);
  await button("Single").press("Enter");
  await expect(region).toContainText("stopped");
  const reads = calls.filter(c => c.type === "acquire").length;
  await button("Cursors").press("Enter");
  await expect(region).toContainText("Δt 400 µs");
  await region.getByRole("slider", { name: "Voltage B" }).press("ArrowUp");
  await expect(region).toContainText("ΔV 2.2 V");
  await expect(region.locator(".scope-cursor")).toHaveCount(2);
  await button("Cursors").press("Enter");
  await button("Clear stored").press("Enter");
  await expect(stored).toHaveCount(0);
  await button("Auto setup").press("Enter");
  await expect(region).toContainText("500 µs/div");
  await region.getByRole("slider", { name: "Time/div" }).press("ArrowUp");
  await expect(region).toContainText("1 ms/div");
  expect(calls.filter(c => c.type === "acquire")).toHaveLength(reads);
});

test("losing a required trigger pauses acquisition and reconnecting resumes the sweep", async ({ page }) =>
{
  const { calls, region, connect, button } = await open(page);
  await connect(1);
  await connect(2);
  await region.getByRole("combobox", { name: "Trigger", exact: true }).selectOption("normal");
  await button("Run").click();
  await expect(region.locator(".scope-samples polyline")).toHaveCount(2);
  await region.locator(".scope-channels .vi-key").first().press("Space");
  const probe = region.getByLabel("CH1 probe");
  await probe.selectOption("");
  await expect(region).toContainText("disconnected");
  await expect(region.locator(".scope-samples")).toHaveCount(0);
  await expect(button("Single")).toBeDisabled();
  expect(calls.at(-1)?.type).toBe("update");
  await probe.selectOption({ label: "V1 · +" });
  await expect(region.locator(".scope-samples polyline")).toHaveCount(2);
});

test("differential probes, keyboard viewport, disconnect, narrow layout and ownership", async ({ page }, info) =>
{
  const { calls, region, launch, connect, button } = await open(page);
  await connect(1);
  await region.getByLabel("CH1 reference").selectOption({ label: "Wire 8" });
  await expect.poll(() => calls.filter(c => c.type === "update").at(-1)?.channels).toEqual([
    { number: 1, port: { type: "voltage", leads: [{ type: "pin", value: { part: 1, name: "+" } }, { type: "wire", value: 8 }] } },
  ]);
  const edit = async (name: string, text: string) =>
  {
    const field = region.getByRole("textbox", { name, exact: true });
    await field.fill(text);
    await field.press("Enter");
    await expect(field).toHaveValue(text);
  };
  await edit("Volts/div", "500 mV");
  await edit("Vertical offset", "-1 V");
  await edit("Time/div", "100 µs");
  await edit("Horizontal position", "200 µs");
  await region.getByLabel("Slope").selectOption("falling");
  await button("Run").click();
  await expect(region.locator(".scope-samples polyline")).toHaveCount(1);
  await button("Stop").click();
  await expect(region).toContainText("stopped");
  await page.setViewportSize({ width: 380, height: 740 });
  await expect(region.getByRole("img")).toBeVisible();
  expect(await region.evaluate(element => element.scrollWidth <= element.clientWidth)).toBe(true);
  await region.screenshot({ path: info.outputPath("narrow.png") });
  await region.getByLabel("CH1 probe").selectOption("");
  await expect(region).toContainText("disconnected");
  await expect(region.locator(".scope-samples")).toHaveCount(0);
  await button("Close oscilloscope").press("Space");
  await expect.poll(() => calls.at(-1)?.type).toBe("stop");
  await page.setViewportSize({ width: 1440, height: 960 });
  await launch();
  await expect(region.getByRole("textbox", { name: "Vertical offset" })).toHaveValue("-1 V");
  await expect(region.getByLabel("Slope")).toHaveValue("falling");
  await expect(button("Run")).toBeDisabled();
  await page.getByRole("tab", { name: "Other" }).press("Enter");
  await expect(region).toHaveCount(0);
  await expect.poll(() => calls.filter(c => c.type === "stop")).toHaveLength(2);
});
