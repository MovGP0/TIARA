import { expect, test, type Page } from "@playwright/test";
import { join } from "node:path";
import { isDeepStrictEqual } from "node:util";
import { emptySnapshot } from "../src/types";
import { emptyAnalysis } from "../src/analysis";
import type { Action, Status } from "../src/instruments/types";
import type { Scope } from "../src/instruments/scopeTypes";
import type { Generator, GeneratorSettings, Waveform } from "../src/instruments/generatorTypes";
import type { PreferenceAction } from "../src/instruments/preferenceTypes";
import { mockTauri } from "./fixtures/tauri";
import { linkedSettings } from "./fixtures/generatorCoupling";
import { counterInput } from "./fixtures/generatorCounter";
import { syncChange, syncStatus } from "./fixtures/generatorSync";

const sine: Waveform = {
  shape: "sine", frequencyHz: 1000, amplitudeVpp: 1, offsetVolts: 0, phaseDegrees: 0, dutyPercent: 50,
  loadOhms: null, mode: "continuous", stopHz: 2000, sweepSeconds: 1, burstCycles: 1, burstPeriodSeconds: 0.01,
  samples: [0, 0.5, 1, 0.5, 0, -0.5, -1, -0.5],
};

// Exercise preview routing with signals computed from the current settings.
// Native tests cover actual waveform generation and output impedance.
function preview(wave: Waveform)
{
  const { amplitudeVpp, frequencyHz, loadOhms, offsetVolts, phaseDegrees } = wave;
  const gain = loadOhms ? 1 + 50 / loadOhms : 1;
  const volts = Array.from({ length: 129 }, (_, n) =>
  {
    const t = (n / 64 + phaseDegrees / 360) % 1;
    const value = wave.shape === "arbitrary" ? wave.samples[Math.floor(t * wave.samples.length)] :
      wave.shape === "dc" ? 0 : wave.shape === "sine" ? Math.sin(t * Math.PI * 2) :
        t < wave.dutyPercent / 100 ? 1 : -1;
    return Math.max(-10, Math.min(10, (offsetVolts + value * amplitudeVpp / 2) * gain)) / gain;
  });
  return { volts, durationSeconds: 2 / frequencyHz, clipped: (Math.abs(offsetVolts) + amplitudeVpp / 2) * gain > 10 };
}

async function open(page: Page)
{
  const initial: GeneratorSettings = { channels: [sine, sine] };
  let saved = initial;
  let revision = 0;
  let panel: Generator;
  let scope: Scope;
  const calls: Action[] = [];
  const counter = counterInput();
  const status: Status = { owner: "RC:[]", devices: [], session: null, revision: "0", lastPs: null,
    ready: false, mode: null, ports: ["voltage"], maxFrames: 2000, maxReadings: 8000 };
  await page.exposeFunction("preferences", (action: PreferenceAction<"generator"> | PreferenceAction<"oscilloscope">) =>
  {
    if (action.key.device === "oscilloscope")
    {
      return { version: 1, slot: 1, revision: 0, profile: { device: "oscilloscope", settings: {
        channels: Array.from({ length: 4 }, () => ({ enabled: true, voltsPerDiv: 1, offsetVolts: 0 })),
        secondsPerDiv: 0.0002, positionDiv: 0,
        trigger: { source: 0, slope: "rising", levelVolts: 0, auto: true },
        cursors: { enabled: false, source: 0, timeDiv: [-1, 1], voltageDiv: [-1, 1] },
      } } };
    }
    expect(action.key).toEqual({ device: "generator", slot: 1 });
    if (action.type === "save" && action.profile.device === "generator")
    {
      expect(action.revision).toBe(revision++);
      saved = action.profile.settings;
    }
    return { version: 1, slot: 1, revision, profile: { device: "generator", settings: saved } };
  });
  await page.exposeFunction("instrument", (action: Action) =>
  {
    calls.push(action);
    if ("target" in action) { expect(action.target).toEqual({ session: status.session, revision: status.revision }); }
    let added = null;
    switch (action.type)
    {
      case "status": break;
      case "start":
        expect(action.mode.type).toBe("waveform");
        status.ready = true;
        status.mode = action.mode;
        status.session = "RC/" + status.revision;
        break;
      case "addScope":
        added = "2";
        scope = { settings: action.settings, mode: "stop", capture: null, stored: null };
        status.devices.push({ instance: added, channels: [], scope });
        break;
      case "scope":
        if (action.control === "run" || action.control === "stop") { scope.mode = action.control; }
        break;
      case "acquire":
      {
        if (action.instance === "1") { counter.acquire(panel, status); break; }
        const source = status.devices.find(d => d.generator)?.generator;
        const volts = source?.enabled[0] ? source.preview[0].volts : [0, 0];
        const minVolts = Math.min(...volts);
        const maxVolts = Math.max(...volts);
        const rmsVolts = Math.sqrt(volts.reduce((sum, v) => sum + v * v, 0) / (volts.length - 1));
        scope.capture = { startSeconds: 0, triggerSeconds: null, stepSeconds: 0.002 / (volts.length - 1),
          channels: [{ volts, measurements: { minVolts, maxVolts, meanVolts: 0, rmsVolts,
            frequencyHz: source ? 1000 : null, peakToPeakVolts: maxVolts - minVolts } }, null, null, null] };
        break;
      }
      case "remove": status.devices = status.devices.filter(d => d.instance !== action.instance); break;
      case "addGenerator": case "update":
        if (action.type === "update" && action.instance === "2")
        {
          status.devices.find(d => d.instance === "2")!.channels =
            action.channels.map(c => ({ number: c.number, kind: c.port.type, frequencyHz: null, units: ["V"] }));
          break;
        }
        if (action.type === "addGenerator")
        {
          added = "1";
          panel = { settings: action.settings, enabled: [false, false], preview: [preview(sine), preview(sine)] };
        }
        for (const i of [0, 1])
        {
          if (!action.channels.some(c => c.number === i + 1)) { panel.enabled[i] = false; }
        }
        counter.attach(panel, action.channels.some(c => c.number === 3));
        syncStatus(panel, action.channels.filter(({ port }) =>
          port.type === "voltage" && !isDeepStrictEqual(port.leads[0], port.leads[1])));
        status.devices = [...status.devices.filter(d => d.instance !== "1"), { instance: "1", generator: panel,
          channels: action.channels.map(c => ({ number: c.number, kind: c.port.type, frequencyHz: null, units: ["V"] })) }];
        break;
      case "generator":
        if (typeof action.control === "object")
        {
          if ("output" in action.control)
          {
            panel.enabled[action.control.output.channel - 1] = action.control.output.enabled;
          }
          else if ("settings" in action.control)
          {
            if (action.control.settings.channels.some(w => w.mode === "burst" && w.burstPeriodSeconds <= w.burstCycles / w.frequencyHz))
            {
              throw new Error("Burst period is too short");
            }
            panel.settings = action.control.settings;
          }
          else if ("track" in action.control) { panel.settings = linkedSettings(panel.settings, action.control); }
          else if ("counter" in action.control || "counterSettings" in action.control) { counter.control(panel, action.control); }
          else if ("syncOutput" in action.control) { syncChange(panel, action.control.syncOutput); }
        }
        else if (action.control === "reset") { panel.settings = initial; panel.enabled = [false, false]; }
        syncStatus(panel);
        break;
      case "stop": status.ready = false; status.session = null; status.devices = []; break;
      default: throw new Error("Unexpected action " + action.type);
    }
    if (status.devices.length)
    {
      const [a, b] = panel.settings.channels;
      panel.preview = [preview(a), preview(b)];
      const rms = (wave: Waveform) => wave.shape === "sine" ? wave.amplitudeVpp / Math.sqrt(8) : null;
      panel.rmsVolts = [rms(a), rms(b)];
    }
    if (action.type !== "status" && action.type !== "acquire") { status.revision = String(Number(status.revision) + 1); }
    return { type: "status", status, added };
  });
  await mockTauri(page, ({ empty, analysis }) =>
  {
    const parts = [1, 2, 3, 4].map(id => ({
      id, hidden: false, locked: false, mirrored: false, rotation: "None", kind: "R",
      label: "R" + id, value: "1000", at: { x: 8 + (id - 1) * 12, y: 12 }, pins: [{ name: "1", offset: { x: 0, y: -2 } }],
    }));
    const documents = ["RC", "Other"].map(name => ({ name, id: name, modified: false }));
    const sheet = { ...empty, documentId: "RC", interactiveOwner: "RC:[]", parts, documents };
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
  const region = page.getByRole("region", { name: "Simulated function generator" });
  const button = (name: string) => region.getByRole("button", { name, exact: true });
  const launch = async () =>
  {
    for (const id of ["mnTM", "FunctionGenerator", "mnFGVirtual"])
    {
      await page.locator('[data-command-id="' + id + '"]').press("Enter");
    }
    await expect(region.getByRole("img")).toBeVisible();
  };
  await launch();
  const field = (name: string) => region.getByRole("textbox", { name, exact: true });
  const edit = async (name: string, text: string) =>
  {
    const input = field(name);
    await input.fill(text);
    await input.press("Enter");
  };
  return { calls, region, launch, button, field, edit, saved: () => saved, pulse: counter.pulse };
}

test("menu sync leads patch each pair independently and reopen disconnected with saved polarity", async ({ page }) =>
{
  const { region, button, calls, launch, saved } = await open(page);
  await page.setViewportSize({ width: 1440, height: 1280 });
  const channels = () => calls.filter(c => c.type === "update").at(-1)?.channels;
  const select = (name: string) => region.getByRole("combobox", { name, exact: true });
  const state = (n: number) => region.getByLabel("CH" + n + " sync state", { exact: true });
  await select("CH1 output").selectOption("pin/1/1");
  await button("Output 1").click();
  await button("CH1 sync").click();
  await expect(state(1)).toHaveText("Disconnected");
  await select("CH1 sync reference (−)").selectOption("pin/3/1");
  await select("CH1 sync output (+)").selectOption("pin/2/1");
  await expect(state(1)).toHaveText("Driving");
  await select("CH1 sync polarity").selectOption("invert");
  await expect.poll(() => saved().syncOutputs?.[0].inverted).toBe(true);
  const directory = process.env.TIARA_DG_SCREENSHOTS;
  if (directory)
  {
    await region.focus();
    await page.mouse.move(0, 0);
    await region.screenshot({ path: join(directory, "sync-menu.png") });
  }
  await button("CH2 sync").click();
  await select("CH2 sync output (+)").selectOption("pin/4/1");
  await expect(state(2)).toHaveText("Output off");
  const terminal = (part: number) => ({ type: "pin", value: { part, name: "1" } });
  expect(channels()).toEqual([
    { number: 1, port: { type: "voltage", leads: [terminal(1), { type: "ground" }] } },
    { number: 4, port: { type: "voltage", leads: [terminal(2), terminal(3)] } },
    { number: 5, port: { type: "voltage", leads: [terminal(4), { type: "ground" }] } },
  ]);
  await button("CH1 sync").click();
  await select("CH1 sync reference (−)").selectOption("pin/2/1");
  await expect(state(1)).toHaveText("Disconnected");
  await expect(region).toContainText("Connect both SY1 terminals to distinct nodes");
  await select("CH1 sync reference (−)").selectOption("");
  await expect.poll(() => channels()?.map(c => c.number)).toEqual([1, 5]);
  await expect(button("Output 1")).toHaveAttribute("aria-pressed", "true");
  await button("Close function generator").click();
  await expect(region).toHaveCount(0);
  await launch();
  await button("CH1 sync").click();
  await expect(select("CH1 sync polarity")).toHaveValue("invert");
  await expect(select("CH1 sync output (+)")).toHaveValue("");
  await expect(state(1)).toHaveText("Disconnected");
  await expect(button("Output 1")).toBeDisabled();
  await expect(region.getByRole("alert")).toHaveCount(0);
});

test("menu counter inputs can be connected and removed while the first output stays on", async ({ page }) =>
{
  const { region, button, calls, pulse } = await open(page);
  await region.getByLabel("CH1 output").selectOption({ label: "R1 · 1" });
  await button("Output 1").click();
  await button("Counter").click();
  await expect(button("Run")).toBeDisabled();
  const connected = region.getByLabel("Counter input", { exact: true });
  const terminal = region.getByLabel("Counter input (+)", { exact: true });
  const reference = region.getByLabel("Counter reference (−)", { exact: true });
  await expect(connected).toHaveText("Disconnected");
  await reference.selectOption({ label: "R1 · 1" });
  await terminal.selectOption({ label: "R2 · 1" });
  await expect(connected).toHaveText("Connected");
  const channels = () => calls.filter(c => c.type === "update").at(-1)?.channels;
  expect(channels()).toEqual([
    { number: 1, port: { type: "voltage", leads: [{ type: "pin", value: { part: 1, name: "1" } }, { type: "ground" }] } },
    { number: 3, port: { type: "voltage", leads: [2, 1].map(part => ({ type: "pin", value: { part, name: "1" } })) } },
  ]);
  await button("Run").click();
  pulse(4000);
  const reading = region.getByLabel("Counter reading");
  await expect(reading).toHaveText("4 kHz");
  await terminal.selectOption({ label: "Disconnected" });
  await expect(connected).toHaveText("Disconnected");
  await expect(reading).toHaveText("—");
  await expect(button("Run")).toBeDisabled();
  expect(channels()?.map(c => c.number)).toEqual([1]);
  await expect(button("Output 1")).toHaveAttribute("aria-pressed", "true");
  await expect(region.getByLabel("CH1 output")).toHaveValue("pin/1/1");
  await expect(region.getByRole("alert")).toHaveCount(0);
});

test("tracking still permits patching both menu-generator terminal pairs", async ({ page }) =>
{
  const { region, button, calls } = await open(page);
  await button("Channel links").click();
  await region.getByRole("combobox", { name: "Track", exact: true }).selectOption("normal");
  await expect(region.getByRole("tab", { name: "CH2" })).toHaveCount(0);
  await region.getByLabel("CH1 output").selectOption({ label: "R1 · 1" });
  await region.getByLabel("CH2 output").selectOption({ label: "R2 · 1" });
  await region.getByLabel("CH2 reference").selectOption({ label: "R1 · 1" });
  await expect(region.getByLabel("CH1 reference")).toHaveValue("ground");
  await expect.poll(() => calls.filter(c => c.type === "update").at(-1)?.channels).toEqual([
    { number: 1, port: { type: "voltage", leads: [{ type: "pin", value: { part: 1, name: "1" } }, { type: "ground" }] } },
    { number: 2, port: { type: "voltage", leads: [2, 1].map(part => ({ type: "pin", value: { part, name: "1" } })) } },
  ]);
  for (const n of [1, 2]) { await expect(button("Output " + n)).toBeEnabled(); }
});

test("independent generator channels, clipped preview and live output switching", async ({ page }, info) =>
{
  const { calls, region, button, edit, field, launch } = await open(page);
  await expect(button("Output 1")).toBeDisabled();
  await expect(region).toContainText("-500 mV to 500 mV");
  await region.getByLabel("CH1 output").selectOption({ label: "R1 · 1" });
  await button("Output 1").press("Space");
  await expect(button("Output 1")).toHaveAttribute("aria-pressed", "true");
  await edit("Frequency", "2500");
  await expect(region).toContainText("800 µs");
  await edit("Amplitude (Vpp)", "15");
  await region.getByLabel("Output load").selectOption("finite");
  await expect(region).toContainText("Clipped");
  await expect(region).toContainText("-5 V to 5 V");
  await region.screenshot({ path: info.outputPath("generator.png") });
  await region.getByRole("tab", { name: "CH1" }).press("ArrowRight");
  await expect(field("Frequency")).toHaveValue("1 kHz");
  await button("Pulse").press("Space");
  await expect(button("Sweep")).toBeDisabled();
  await edit("Duty", "20");
  await region.getByLabel("CH2 output").selectOption({ label: "R2 · 1" });
  await button("Output 2").click();
  await expect(button("Output 2")).toHaveAttribute("aria-pressed", "true");
  await button("Sync phase").click();
  await expect.poll(() => calls.some(a => a.type === "generator" && a.control === "sync")).toBe(true);
  await region.getByLabel("CH2 output").selectOption("");
  await expect(button("Output 2")).toBeDisabled();
  await expect(button("Output 1")).toHaveAttribute("aria-pressed", "true");
  await button("Close function generator").click();
  await expect.poll(() => calls.at(-1)?.type).toBe("stop");
  await launch();
  await expect(field("Frequency")).toHaveValue("2.5 kHz");
  await expect(button("Output 1")).toHaveAttribute("aria-pressed", "false");
  await page.getByRole("tab", { name: "Other" }).press("Enter");
  await expect(region).toHaveCount(0);
  await expect.poll(() => calls.filter(c => c.type === "stop")).toHaveLength(2);
});

test("the generator and scope share one clock and detach independently", async ({ page }, info) =>
{
  const { calls, region, button, edit } = await open(page);
  await region.getByLabel("CH1 output").selectOption({ label: "R1 · 1" });
  await button("Output 1").click();
  await expect(button("Output 1")).toHaveAttribute("aria-pressed", "true");
  for (const id of ["mnTM", "Oscilloscope", "mnSCPVirtual"])
  {
    await page.locator('[data-command-id="' + id + '"]').press("Enter");
  }
  const display = page.getByRole("region", { name: "Simulated oscilloscope" });
  await display.getByLabel("CH1 probe").selectOption({ label: "R1 · 1" });
  await display.getByRole("button", { name: "Run", exact: true }).click();
  await expect(display).toContainText("353.553 mV");
  await page.getByRole("tab", { name: "Function generator", exact: true }).click();
  await edit("Amplitude (Vpp)", "2");
  await page.getByRole("tab", { name: "Oscilloscope", exact: true }).click();
  await expect(display).toContainText("707.107 mV");
  await page.setViewportSize({ width: 1280, height: 768 });
  await expect(page.getByRole("tablist", { name: "Measurement devices" }).getByRole("tab", { name: /Generator|Oscilloscope/i })).toHaveCount(2);
  await page.screenshot({ path: info.outputPath("paired.png") });
  const reads = calls.filter(c => c.type === "acquire").length;
  await display.getByRole("button", { name: "Minimize oscilloscope" }).press("Enter");
  await page.getByRole("tab", { name: "Function generator", exact: true }).click();
  await button("Minimize function generator").press("Space");
  await page.getByRole("tab", { name: "Oscilloscope", exact: true }).click();
  await expect(display.getByRole("img")).not.toBeVisible();
  await expect(display).toContainText("live");
  await page.getByRole("tab", { name: "Function generator", exact: true }).click();
  await expect(region.getByRole("tab", { name: "CH1" })).toContainText("On");
  await expect.poll(() => calls.filter(c => c.type === "acquire").length).toBeGreaterThan(reads);
  expect(calls.some(c => c.type === "stop" || c.type === "remove")).toBe(false);
  await page.screenshot({ path: info.outputPath("minimized.png") });
  await page.setViewportSize({ width: 380, height: 720 });
  await expect(page.getByRole("tablist", { name: "Measurement devices" }).getByRole("tab", { name: /Generator|Oscilloscope/i })).toHaveCount(2);
  await page.setViewportSize({ width: 1280, height: 768 });
  await page.getByRole("tab", { name: "Oscilloscope", exact: true }).click();
  await display.getByRole("button", { name: "Restore oscilloscope" }).press("Space");
  await page.getByRole("tab", { name: "Function generator", exact: true }).click();
  await button("Restore function generator").press("Enter");
  await page.getByRole("tab", { name: "Oscilloscope", exact: true }).click();
  await expect(display).toContainText("707.107 mV");
  await page.getByRole("tab", { name: "Function generator", exact: true }).click();
  await expect(region.getByLabel("CH1 output")).toHaveValue("pin/1/1");
  await expect(button("Output 1")).toHaveAttribute("aria-pressed", "true");
  await button("Close function generator").click();
  await expect(display).toContainText("RMS0 V");
  expect(calls.filter(action => action.type === "start")).toHaveLength(1);
  expect(calls.some(action => action.type === "remove" && action.instance === "1")).toBe(true);
  await display.getByRole("button", { name: "Close oscilloscope" }).click();
  await expect.poll(() => calls.at(-1)?.type).toBe("stop");
});

test("sweep, burst, arbitrary editing and narrow layout", async ({ page }) =>
{
  const { region, button, edit, field, saved } = await open(page);
  await button("Sweep").click();
  await edit("Stop frequency", "5 kHz");
  await edit("Sweep time", "50 ms");
  await expect.poll(() => saved().channels[0].sweepSeconds).toBe(0.05);
  await button("Burst").click();
  await edit("Burst cycles", "20");
  await expect.poll(() => saved().channels[0].burstCycles).toBe(20);
  expect(saved().channels[0].burstPeriodSeconds).toBeGreaterThanOrEqual(20 / 1000 + 1e-6);
  await edit("Burst period", "20 ms");
  await expect(field("Burst period")).toHaveAttribute("aria-invalid", "true");
  await field("Burst period").press("Escape");
  await edit("Burst period", "100 ms");
  await expect.poll(() => saved().channels[0].burstPeriodSeconds).toBe(0.1);
  await button("Arbitrary").click();
  const samples = field("Arbitrary samples");
  await samples.fill("1,2");
  await expect(button("Apply samples")).toBeDisabled();
  await samples.fill("1,0,0,1,-1,1,1,-1");
  await button("Apply samples").click();
  await expect.poll(() => saved().channels[0].samples).toEqual([1, 0, 0, 1, -1, 1, 1, -1]);
  await page.setViewportSize({ width: 360, height: 740 });
  expect(await region.evaluate(element => element.scrollWidth <= element.clientWidth)).toBe(true);
  await button("Ramp").press("Space");
  await edit("Symmetry", "80");
  await button("Triangle · 50%").press("Enter");
  await expect(field("Symmetry")).toHaveValue("50 %");
  await button("DC").press("Enter");
  await expect(field("Frequency")).toHaveCount(0);
  await expect(button("Burst")).toBeDisabled();
  await button("Reset").click();
  await expect(field("Frequency")).toHaveValue("1 kHz");
});
