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
    sourceRanges: channels.map(() => [-amplitude, amplitude * 2]),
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
          scope = { mode: "stop", capture: null, stored: null, settings: action.settings,
            frames: { recording: false, segmented: false, selected: null, reason: null, settings: null,
              times: [], previews: [], limit: 0, capacity: 16 } };
        }
        scope.capture = null;
        leads = action.channels;
        status.devices = [{ instance: "1", scope,
          channels: leads.map(c => ({ number: c.number, kind: c.port.type, frequencyHz: null, units: ["V"] })) }];
        break;
      case "scope":
        if (typeof action.control === "object" && "monitor" in action.control)
        {
          const sources = action.control.monitor;
          scope.monitor = sources.some(Boolean) ? { sources, atPs: [], channels: [] } : undefined;
          break;
        }
        if (typeof action.control === "object" && "selectFrame" in action.control && scope.frames)
        {
          const index = action.control.selectFrame;
          scope.mode = "stop";
          scope.frames.selected = index;
          scope.capture = sweep(leads, index + 1, index * 0.002);
          break;
        }
        if (action.control === "recordFrames" && scope.frames)
        {
          Object.assign(scope.frames, { times: [0.001, 0.003, 0.005], limit: 3, reason: "Frame limit" });
          break;
        }
        if (action.control === "liveFrame" && scope.frames) { scope.frames.selected = null; break; }
        if (action.control === "clearFrames" && scope.frames) { scope.frames.times = []; break; }
        if (typeof action.control === "object") { if ("settings" in action.control) { scope.settings = action.control.settings; } }
        else if (action.control === "store") { scope.stored = scope.capture; }
        else if (action.control === "clearStorage") { scope.stored = null; }
        else if (action.control === "reset") { scope.capture = null; }
        else if (action.control === "autoSetup") { scope.settings = { ...scope.settings, secondsPerDiv: 0.0005 }; }
        else if (action.control === "run" || action.control === "single" || action.control === "stop") { scope.mode = action.control; }
        break;
      case "acquire":
        if (scope.monitor)
        {
          scope.monitor.atPs = Array.from({ length: 500 }, (_, i) => Math.round(time * 1e12) + i * 4e6);
          scope.monitor.channels = scope.monitor.sources.map((active, i) => active && leads.some(c => c.number === i + 1) ?
            Array.from({ length: 500 }, (_, n) => 1 + amplitude * Math.sin(n * Math.PI / 125)) : null);
        }
        else { expect(scope.mode).not.toBe("stop"); }
        if (scope.mode !== "stop") { scope.capture = sweep(leads, amplitude, time); }
        if (scope.capture?.channels[0] && scope.settings.acquisition?.mode === "peak") {
          scope.capture.channels[0].peaks = time === 0 ? [null, [-2, 1], null] : [[0, 0]];
        }
        if (scope.frames && scope.settings.acquisition?.mode === "segments") {
          scope.mode = "stop";
          Object.assign(scope.frames, { times: [0.001, 0.003], segmented: true, reason: "Frame limit",
            limit: 2, previews: [[[0, 1, 0]], [[0, -1, 0]]] });
        }
        if (scope.capture && scope.settings.trigger.condition?.kind === "bus") {
          scope.capture.decoded = [{ kind: "Parallel", startSeconds: time, endSeconds: time+0.001,
            value: 3, bytes: [], id: null, extended: false, ack: null, error: null }];
        }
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

test("Trigger tab sends channel, timing, protocol and masked word settings and exports decoded intervals", async ({ page }) =>
{
  const { calls, region, connect, button } = await open(page);
  await connect(1);
  await connect(2);
  await button("Single").click();
  await expect(region).toContainText("Triggered");
  await button("Trigger").click();
  await expect(button("Trigger")).toHaveAttribute("aria-pressed","true");
  const field = (name: string) => region.getByLabel(name, { exact:true });
  await field("Slope").selectOption("either");
  await button("Set 50%").click();
  await expect(field("Trigger level (V)")).toHaveValue("0.5");
  await field("Trigger coupling").selectOption("lowReject");
  await field("Noise reject").check();
  for (const kind of ["pulse","slope","video","pattern","timeout","runt","window","delay","setupHold","nth","bus"]) {
    await field("Trigger type").selectOption(kind);
    await expect(field("Trigger type")).toHaveValue(kind);
    if (kind === "pulse") { await field("Time comparison").selectOption("inside"); }
    if (kind === "slope") { await button("Set 10% / 90%").click(); }
    if (kind === "window") { await field("Window event").selectOption("dwell"); }
  }
  for (const protocol of ["uart","spi","i2c","can","parallel"]) {
    await field("Protocol").selectOption(protocol);
    await field("Bus trigger").selectOption("data");
    await expect(field("Bus trigger")).toHaveValue("data");
  }
  await field("Word (decimal)").fill("3");
  await field("Word (decimal)").press("Enter");
  await expect.poll(() => calls.some(action => action.type === "scope" && typeof action.control === "object"
    && "settings" in action.control && action.control.settings.trigger.condition?.kind === "bus"
    && action.control.settings.trigger.condition.on.value === 3)).toBe(true);
  await button("Single").click();
  await expect(region.getByRole("table", { name:"Decoded events" })).toContainText("Parallel 3");
  await field("Radix").selectOption("binary");
  await expect(region.getByRole("table", { name:"Decoded events" })).toContainText("Parallel 11");
  const download = page.waitForEvent("download");
  await button("Export events").click();
  expect((await download).suggestedFilename()).toBe("scope-bus.csv");
});

test("Acquire draws sparse extrema and browses all five segment layouts", async ({ page }) =>
{
  const { region, connect, button } = await open(page);
  await connect(1);
  await button("Acquire").click();
  const controls = region.locator(".scope-acquisition");
  await controls.getByLabel("Acquisition").selectOption("peak");
  await button("Single").click();
  await expect(region.locator(".scope-samples path")).toHaveAttribute("d", "M500.00,600.00V300.00");
  await button("Single").click();
  await expect(region.locator(".scope-samples path")).toHaveAttribute("d", /^M-?0\.00,400\.00V400\.00$/);
  await controls.getByLabel("Acquisition").selectOption("segments");
  await expect(button("Single")).toBeDisabled();
  await button("Run").click();
  await expect(controls).toContainText("2/2 frames");
  for (const name of ["Adjacent", "Overlay", "Waterfall", "Perspective", "Mosaic"]) {
    await controls.getByLabel("Segment view").selectOption(name);
    await expect(controls.getByRole("img", { name: name + " segment overview" }).locator("polyline")).toHaveCount(2);
  }
  await button("First").click();
  await expect(controls.getByRole("slider")).toHaveValue("0");
});

test("Acquire changes just one input and replays bounded frames without extra sweeps", async ({ page }) =>
{
  const { calls, region, connect, button } = await open(page);
  await connect(1);
  await button("Acquire").click();
  const acquire = region.locator(".scope-acquisition");
  await acquire.getByLabel("Coupling").selectOption("ac");
  await acquire.getByLabel("Input load").selectOption("loaded");
  await acquire.getByRole("combobox", { name: "Unit", exact: true }).selectOption("A");
  await acquire.getByLabel("Channel label").fill("Motor");
  await acquire.getByLabel("Channel label").press("Enter");
  await expect(region.locator(".scope-channels .vi-key").first()).toContainText("Motor");
  await region.locator(".scope-channels .vi-key").nth(1).click();
  await expect(acquire.getByLabel("Coupling")).toHaveValue("dc");
  await expect(acquire.getByLabel("Input load")).toHaveValue("ideal");
  await region.locator(".scope-channels .vi-key").first().click();
  await acquire.getByLabel("Acquisition").selectOption("average");
  await acquire.getByRole("combobox", { name: "Averages", exact: true }).selectOption("65536");
  await acquire.getByLabel("Record depth").selectOption("4097");
  await acquire.getByLabel("Acquisition").selectOption("roll");
  await expect(button("Single")).toBeDisabled();
  await acquire.getByLabel("Acquisition").selectOption("normal");
  await button("Record frames").click();
  await expect(acquire).toContainText("3/3 frames");
  await button("Reverse").click();
  await expect(acquire.getByRole("slider")).toHaveValue("0");
  await expect(region.locator(".scope-samples polyline")).toHaveCount(1);
  await button("Forward").click();
  await expect(acquire.getByRole("slider")).toHaveValue("2");
  await button("Pause").click();
  await button("Loop").click();
  await button("Reverse").click();
  await expect.poll(() => calls.filter(c => c.type === "scope" && typeof c.control === "object" && "selectFrame" in c.control).length).toBeGreaterThan(7);
  await button("Pause").click();
  await button("Exit replay").click();
  await expect(button("Run")).toBeEnabled();
  expect(calls.filter(c => c.type === "acquire")).toHaveLength(0);
});

test("scope analysis navigates first and last hits and copies compatible trigger settings", async ({ page }) =>
{
  const { calls, region, connect, button } = await open(page);
  await connect(1);
  await connect(4);
  await button("Single").click();
  await expect(region.locator(".scope-samples polyline")).toHaveCount(2);
  await button("Analyze").click();
  const tools = region.getByRole("region", { name: "Waveform analysis" });
  await tools.getByLabel("Analysis tool").selectOption("Search");
  await tools.getByLabel("Search source").selectOption("3");
  await tools.getByLabel("Search level").fill("1.5 V");
  await tools.getByLabel("Search level").press("Enter");
  await expect(tools).toContainText("Match 1 of 2");
  await expect(button("Previous hit")).toBeDisabled();
  await expect(tools).toContainText("-2 µs");
  await button("Next hit").click();
  await expect(tools).toContainText("998 µs");
  await expect(button("Next hit")).toBeDisabled();
  await button("Previous hit").click();
  await expect(tools).toContainText("Match 1 of 2");
  await expect(region.locator(".sa-hits path")).toHaveCount(2);
  await tools.getByLabel("Find").selectOption("pulse");
  await expect(button("To trigger")).toBeDisabled();
  await expect(button("From trigger")).toBeDisabled();
  await tools.getByLabel("Max width").fill("600 us");
  await tools.getByLabel("Max width").press("Enter");
  await expect(tools).toContainText("Match 1 of 1");
  await expect(tools).toContainText("Width 500 µs");
  expect(calls.filter(c => c.type === "scope")).toHaveLength(1);
  await tools.getByLabel("Find").selectOption("edge");
  await button("To trigger").click();
  await expect.poll(() => calls.filter(c => c.type === "scope").at(-1)?.control)
    .toMatchObject({ settings: { trigger: { source: 3, levelVolts: 1.5, condition: { kind: "edge" } } } });
  await tools.getByLabel("Search source").selectOption("0");
  await button("From trigger").click();
  await expect(tools.getByLabel("Search source")).toHaveValue("3");
  expect(calls.filter(c => c.type === "acquire")).toHaveLength(1);
});

test("scope analysis selects measurements, removes one result and tracks separate sources", async ({ page }) =>
{
  const { calls, region, connect, button } = await open(page);
  await connect(1);
  await connect(2);
  await button("Single").click();
  await expect(region.locator(".scope-samples polyline")).toHaveCount(2);
  await button("Analyze").click();
  const tools = region.getByRole("region", { name: "Waveform analysis" });
  const results = tools.locator(".sa-result");
  await button("Add result").click();
  await expect(results).toContainText("1 ms");
  await expect(results).toContainText("n 1");
  await tools.getByRole("combobox", { name: "Measurement", exact: true }).selectOption("phase");
  await button("Add result").click();
  await expect(results).toHaveCount(2);
  await expect(results.last()).toContainText("°");
  await button("Remove Period · CH1").click();
  await expect(results).toHaveCount(1);
  await button("Reset statistics").click();
  await expect(results).toContainText("No samples");
  await tools.getByLabel("Analysis tool").selectOption("Track cursors");
  await tools.getByLabel("Tracking").selectOption("seconds");
  await button("Link cursors").click();
  await tools.getByLabel("A time").fill("250 us");
  await tools.getByLabel("A time").press("Enter");
  await expect(tools.getByLabel("B time")).toHaveValue("250 µs");
  await expect(region.locator(".sa-overlay circle")).toHaveCount(2);
  // The peak is halfway between samples on a 4 µs grid. Interpolate both
  // neighbours, then apply the second source’s 60° phase displacement.
  const peak = 1000 * Math.cos(2 * Math.PI * 1000 * 2e-6);
  await expect(results.first().locator("output")).toContainText(peak.toPrecision(6) + " mV");
  await expect(results.last().locator("output")).toContainText((peak / 2).toPrecision(6) + " mV");
  await button("Display").click();
  await region.getByRole("combobox", { name: "Zoom" }).selectOption("2");
  await button("Analyze").click();
  await expect(results.first().locator("output")).toContainText(peak.toPrecision(6) + " mV");
  await tools.getByLabel("Analysis tool").selectOption("Measurements");
  await tools.getByLabel("Measure region").selectOption("zoom");
  await expect(results).toContainText("No samples");
  await button("Math").click();
  await button("Math1").click();
  await button("Analyze").click();
  await tools.getByLabel("Measure region").selectOption("main");
  await tools.getByLabel("Source A").selectOption("4");
  await tools.getByRole("combobox", { name: "Measurement", exact: true }).selectOption("rms");
  await button("Add result").click();
  await expect(results.last()).toContainText("RMS · Math1");
  await expect(results.last().locator("output")).toContainText("mV");
  expect(calls.filter(c => c.type === "acquire")).toHaveLength(1);
});

test("scope analysis runs the DVM and gated counter while the main trace stays stopped", async ({ page }) =>
{
  const { region, connect, button, setAmplitude } = await open(page);
  await connect(1);
  await button("Analyze").click();
  const tools = region.getByRole("region", { name: "Waveform analysis" });
  await tools.getByLabel("Analysis tool").selectOption("DVM & counter");
  await button("DVM").click();
  await expect(tools.locator("output")).toHaveText("1 V");
  await tools.getByRole("combobox", { name: "Voltage", exact: true }).selectOption("ac");
  await expect(tools.locator("output")).toHaveText("707.107 mV");
  setAmplitude(2);
  await expect(tools.locator("output")).toHaveText("1.41421 V");
  await tools.getByLabel("Alert when").selectOption("outside");
  await expect(tools.locator("output")).toContainText("Limit alert");
  await button("Counter").click();
  await expect(tools.locator("output").last()).toHaveText("1 kHz");
  await expect(region.locator(".scope-samples polyline")).toHaveCount(0);
  await expect(button("Run")).toBeEnabled();
});

test("scope analysis accumulates one histogram per capture and stops a failed mask", async ({ page }) =>
{
  const { region, connect, button, setAmplitude } = await open(page);
  await connect(1);
  await button("Single").click();
  await expect(region.locator(".scope-samples polyline")).toHaveCount(1);
  await button("Analyze").click();
  const tools = region.getByRole("region", { name: "Waveform analysis" });
  await tools.getByLabel("Analysis tool").selectOption("Histogram");
  await button("Histogram").click();
  await expect(tools.locator("output")).toContainText("501 hits");
  await tools.getByLabel("Bins").selectOption("16");
  await expect(tools.locator("output")).toContainText("501 hits");
  await button("Reset histogram").click();
  await expect(tools.locator("output")).toContainText("0 hits");
  await tools.getByLabel("Analysis tool").selectOption("Mask test");
  await button("Build mask").click();
  await button("Stop on failure").click();
  await button("Start test").click();
  await button("Run").click();
  await expect(tools.locator("output")).toHaveText("Pass");
  setAmplitude(2);
  await expect(tools.locator("output")).toHaveText("Fail");
  await expect(button("Run")).toBeEnabled();
  await button("Failed trace").click();
  await expect(region.locator(".sa-overlay path")).toHaveCount(3);
  await button("Reset test").click();
  await expect(tools).toContainText("Pass 0 · Fail 0");
});

test("XY and math reuse a stopped capture and restore time cursors", async ({ page }) =>
{
  const { calls, region, connect, button } = await open(page);
  for (const index of [1, 2, 4]) { await connect(index); }
  await button("Single").click();
  await expect(region.locator(".scope-samples polyline")).toHaveCount(3);
  await button("Cursors").click();
  const count = calls.filter(c => c.type === "acquire").length;
  await button("Display").click();
  await button("X/Y mode").click();
  await region.getByLabel("Z blanking").selectOption("3");
  await expect(region.locator(".scope-xy")).toHaveAttribute("d", /M.+M/);
  await expect(region).toContainText("ΔX 2 V");
  await button("X/Y mode").click();
  await expect(region).toContainText("Δt 400 µs");
  await button("Math").click();
  await button("Math1").click();
  await button("Fit trace").click();
  await expect(region.locator(".scope-math")).toHaveCount(1);
  await button("M2").click();
  await region.getByLabel("Input A").selectOption("8");
  await button("Math2").click();
  await expect(region.locator(".scope-math")).toHaveCount(2);
  expect(calls.filter(c => c.type === "acquire")).toHaveLength(count);
});

test("math operators and calibrated FFT on a frozen scope", async ({ page }) =>
{
  const { calls, region, connect, button } = await open(page);
  await connect(1);
  await connect(2);
  await button("Single").click();
  await expect(region.locator(".scope-samples polyline")).toHaveCount(2);
  const count = calls.filter(c => c.type === "acquire").length;
  await button("Math").click();
  await button("Math1").click();
  const operation = region.getByRole("combobox", { name: "Operation", exact: true });
  for (const name of ["A + B", "AND", "Low-pass", "Integral", "Derivative", "AX + B"])
  {
    await operation.selectOption(name);
    await expect(region.locator(".scope-math")).toHaveAttribute("d", /^M.+L/);
  }
  await operation.selectOption("FFT");
  await expect(region.locator(".scope-spectrum")).toContainText("998.004 Hz");
  await region.getByLabel("FFT window").selectOption("Blackman-Harris");
  await region.getByLabel("Peak count").fill("3");
  await region.getByLabel("Peak count").press("Enter");
  const peaks = region.getByRole("group", { name: "Spectrum peaks" }).getByRole("button");
  await peaks.nth(1).click();
  await expect(peaks.nth(1)).toHaveAttribute("aria-pressed", "true");
  await button("Log amplitude").click();
  await expect(region.locator(".scope-spectrum")).toContainText("dB");
  expect(calls.filter(c => c.type === "acquire")).toHaveLength(count);
});

test("scope files restore references and settings without changing wiring or logs", async ({ page }) =>
{
  const { calls, region, connect, button } = await open(page);
  await connect(1);
  await button("Single").click();
  await expect(region.locator(".scope-samples polyline")).toHaveCount(1);
  const count = calls.filter(c => c.type === "acquire").length;
  await button("Files").click();
  const save = async (label: string) =>
  {
    const saved = page.waitForEvent("download");
    await button(label).click();
    return (await saved).path();
  };
  await region.getByLabel("File name").fill("Rail");
  await button("Store Ref1").click();
  await region.getByLabel("Reference label").fill("Golden");
  const ref = await save("Save ref");
  const setup = await save("Save setup");
  await save("Plot SVG");
  await save("Memory CSV");
  await save("Screen CSV");
  await region.getByLabel("Reference slot").selectOption("9");
  await region.getByLabel("Load reference").setInputFiles(ref);
  await expect(region.locator(".scope-display path.scope-reference")).toHaveCount(2);
  await region.getByLabel("Load reference").setInputFiles(setup);
  await expect(region.getByRole("alert")).toContainText("Invalid TIARA reference");
  await expect(region.getByLabel("Reference label")).toHaveValue("Golden");
  await button("Clear Ref10").click();
  await button("Channels").click();
  await region.getByLabel("Slope").selectOption("falling");
  await button("Files").click();
  await region.getByLabel("Load setup").setInputFiles(setup);
  await expect(region.locator(".scope-display path.scope-reference")).toHaveCount(1);
  await button("Channels").click();
  await expect(region.getByLabel("Slope")).toHaveValue("rising");
  expect(calls.filter(c => c.type === "acquire")).toHaveLength(count);
});

test("linked panes and display controls leave a stopped acquisition intact", async ({ page }) =>
{
  const { calls, region, connect, button } = await open(page);
  await connect(1);
  await connect(2);
  await button("Single").click();
  await expect(region.locator(".scope-samples polyline")).toHaveCount(2);
  const count = calls.filter(c => c.type === "acquire").length;
  await button("Math").click();
  await button("Math1").click();
  await button("Display").click();
  await region.getByRole("combobox", { name: "Zoom", exact: true }).selectOption("5");
  await region.getByLabel("Expand around").selectOption("Trigger");
  await expect(region.getByRole("img", { name: "Enlarged interval" })).toBeVisible();
  await region.getByText("Panes", { exact: true }).click();
  for (const name of ["X/Y pane", "Math pane", "Result table", "Main view"]) { await button(name).click(); }
  await expect(region.locator(".scope-display")).toHaveCount(0);
  await expect(region.getByRole("img", { name: "Linked X/Y" })).toBeVisible();
  await expect(region.getByRole("img", { name: "Linked math" })).toBeVisible();
  await expect(region.getByRole("table", { name: "Channel results" })).toContainText("1 kHz");
  await button("Restore layout").click();
  await region.getByText("Trace appearance", { exact: true }).click();
  await button("Dots").click();
  await expect(region.locator(".scope-samples path")).toHaveCount(2);
  await region.getByLabel("Persistence").selectOption("-1");
  await button("Clear trails").click();
  expect(calls.filter(c => c.type === "acquire")).toHaveLength(count);
});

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

test("bounded replay cancels its frame timer on pause and close", async ({ page }) =>
{
  const { calls, region, connect, button } = await open(page);
  const frames = () => calls.flatMap(c => c.type === "scope" && typeof c.control === "object" &&
    "selectFrame" in c.control ? [c.control.selectFrame] : []);
  await connect(1);
  await button("Acquire").click();
  await button("Record frames").click();
  const first = region.getByLabel("First frame");
  await first.fill("2");
  await first.press("Enter");
  await button("Loop").click();
  await button("Forward").click();
  await expect.poll(() => frames().slice(0, 3)).toEqual([1, 2, 1]);
  await button("Pause").click();
  const paused = frames();
  // Observe two full 250 ms playback intervals to catch a timer left running.
  await page.waitForTimeout(600);
  expect(frames()).toEqual(paused);
  await button("Reverse").click();
  await expect.poll(() => frames().length).toBeGreaterThan(paused.length);
  await button("Close oscilloscope").click();
  await expect(region).toHaveCount(0);
  const closed = frames();
  await page.waitForTimeout(600);
  expect(frames()).toEqual(closed);
});
