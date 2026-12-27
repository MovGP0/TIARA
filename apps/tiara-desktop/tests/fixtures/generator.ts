import { expect, type Page } from "@playwright/test";
import { join } from "node:path";
import { draftSymbols } from "../../src/draftSymbols";
import type { Generator, GeneratorControl, GeneratorSettings, Preview, Waveform } from "../../src/instruments/generatorTypes";
import { bench } from "./bench";
import { linkedSettings } from "./generatorCoupling";
import { counterInput } from "./generatorCounter";
import { modulationPreview } from "./generatorModulation";
import { syncChange, syncStatus } from "./generatorSync";
import { armed, timingPreview, triggerEvent } from "./generatorTiming";

export async function delayEntry(page: Page,
  command: "entry" | "settings" | "couple" | "counterSettings" | "counter" | "syncOutput" = "entry")
{
  // Hold the acknowledgement until the test releases it, independently of browser speed.
  let release!: () => void;
  const pending = new Promise<void>(resolve => { release = resolve; });
  let waiting = false;
  await page.exposeFunction("waitForEntry", () => { waiting = true; return pending; });
  await page.evaluate(command =>
  {
    type Request = { type: string; control?: unknown };
    const port = window as unknown as { instrument: (request: Request) => Promise<unknown>; waitForEntry: () => Promise<void> };
    const send = port.instrument;
    port.instrument = async request =>
    {
      const response = await send(request);
      if (request.type === "generator" && typeof request.control === "object" && request.control && command in request.control)
      { await port.waitForEntry(); }
      return response;
    };
  }, command);
  return { release, waiting: () => waiting };
}

export function sine(noiseSeed: number): Waveform
{
  return {
    shape: "sine", frequencyHz: 1000, amplitudeVpp: 1, offsetVolts: 0, phaseDegrees: 0, dutyPercent: 50,
    loadOhms: null, mode: "continuous", stopHz: 2000, sweepSeconds: 1, burstCycles: 1, burstPeriodSeconds: 0.01,
    sweep: { kind: "linear", points: 2, startHoldSeconds: 0, stopHoldSeconds: 0, returnSeconds: 0,
      markerHz: null, trigger: "internal", falling: false },
    burst: { kind: "finite", trigger: "internal", falling: false, delaySeconds: 0, idle: "center", idlePoint: 0 },
    samples: [0, 0.5, 1, 0.5, 0, -0.5, -1, -0.5], riseSeconds: 1e-8, fallSeconds: 1e-8, sampleRateHz: null, noiseSeed,
    harmonics: { selection: "even", orders: Array.from({ length: 7 }, (_, i) =>
      ({ enabled: i === 0, amplitudeVpp: 0.1, phaseDegrees: 0 })) },
    modulation: { kind: "am", source: "internal", waveform: "sine", rateHz: 100, depthPercent: 100, suppressed: false,
      deviationHz: 1000, deviationDegrees: 90, widthDeviationSeconds: 0.0002, alternateVpp: 2, hopHz: 10000,
      alternateDegrees: 180, inverted: false, externalRateHz: 1000, externalVolts: [-5, 0, 5, 0], bits: [false, true] },
    sum: { enabled: false, source: "sine", frequencyHz: 1000, ratioPercent: 10 },
  };
}

function activeOrders(wave: Waveform)
{
  const { selection, orders } = wave.harmonics!;
  return orders.map((o, i) => ({ ...o, order: i + 2 })).filter(o => selection === "custom" ? o.enabled :
    selection === "all" || o.order % 2 === (selection === "even" ? 0 : 1));
}

// Synthetic replies for testing how the placed controls consume native data.
// Electrical accuracy and measured spectra are covered by the Rust tests.
function preview(w: Waveform): Preview
{
  const period = 1 / w.frequencyHz;
  const durationSeconds = w.shape === "noise" ? 256 / 50e6 : period * 2;
  if (w.shape === "dc") { return { volts: [w.offsetVolts, w.offsetVolts], durationSeconds, clipped: false }; }
  const half = w.amplitudeVpp / 2;
  if (w.shape === "arbitrary" && w.sampleRateHz)
  {
    // Both sides of a sample change share one timestamp in native replies.
    const holds = Math.min(128, w.samples.length * 2);
    const rate = w.sampleRateHz;
    const timesSeconds = Array.from({ length: 2 * holds + 1 }, (_, i) => Math.ceil(i / 2) / rate);
    const volts = timesSeconds.map((_, i) => w.offsetVolts + half * w.samples[Math.floor(i / 2) % w.samples.length]);
    return { volts, timesSeconds, durationSeconds: holds / rate, clipped: false };
  }
  if (w.shape === "pulse")
  {
    // Deliberately non-uniform sample times to expose index-based plotting.
    const rise = 1.25 * w.riseSeconds!;
    const fall = 1.25 * w.fallSeconds!;
    const end = period * w.dutyPercent / 100 + (rise - fall) / 2;
    const cycle = [0, rise, end, end + fall];
    const timesSeconds = [...cycle, ...cycle.map(t => t + period), durationSeconds];
    const volts = [-1, 1, 1, -1, -1, 1, 1, -1, -1].map(level => w.offsetVolts + level * half);
    return { volts, timesSeconds, durationSeconds, clipped: false };
  }
  let seed = w.noiseSeed!;
  const orders = w.shape === "harmonic" ? activeOrders(w) : [];
  const volts = Array.from({ length: 257 }, (_, i) =>
  {
    const phase = (i / 128 + w.phaseDegrees / 360 + 1) % 1;
    const angle = phase * Math.PI * 2;
    if (w.shape === "noise")
    {
      seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
      return w.offsetVolts + (seed / 2 ** 32 - 0.5) * w.amplitudeVpp;
    }
    if (w.shape === "square") { return w.offsetVolts + (phase < w.dutyPercent / 100 ? half : -half); }
    if (w.shape === "arbitrary")
    {
      const cursor = phase * w.samples.length;
      const start = Math.floor(cursor);
      const delta = w.samples[(start + 1) % w.samples.length] - w.samples[start];
      return w.offsetVolts + half * (w.samples[start] + delta * (cursor - start));
    }
    const harmonics = orders.reduce((v, o) => v + o.amplitudeVpp / 2 * Math.sin(angle * o.order + o.phaseDegrees * Math.PI / 180), 0);
    return w.offsetVolts + half * Math.sin(angle) + harmonics;
  });
  return { volts, durationSeconds, clipped: false };
}

function report(settings: GeneratorSettings, enabled: Generator["enabled"]): Generator
{
  function levels(w: Waveform, rendered: Preview)
  {
    if (w.shape === "noise" || w.shape === "dc") { return { rms: null, dbm: null }; }
    const arbitrary = w.shape === "arbitrary";
    const volts = arbitrary ? w.samples.map(v => v * w.amplitudeVpp / 2) : rendered.volts.slice(0, -1);
    const mean = volts.reduce((sum, v) => sum + v, 0) / volts.length;
    const duty = w.dutyPercent / 100;
    const rms = w.shape === "pulse" ?
      w.amplitudeVpp * Math.sqrt(duty * (1 - duty) - (w.riseSeconds! + w.fallSeconds!) * w.frequencyHz / 4.8) :
      Math.sqrt(volts.reduce((sum, v, i) =>
      {
        const a = v - mean;
        if (!arbitrary || w.sampleRateHz) { return sum + a * a; }
        // Integrate the square between knots, including the wrap to the first sample.
        const b = volts[(i + 1) % volts.length] - mean;
        return sum + (a * a + a * b + b * b) / 3;
      }, 0) / volts.length);
    return { rms, dbm: w.loadOhms && rms ? 10 * Math.log10(rms ** 2 * 1000 / w.loadOhms) : null };
  }
  const [a, b] = settings.channels;
  function display(w: Waveform)
  {
    const nominal = preview(w);
    const trace = w.mode === "modulation" || w.sum?.enabled ? modulationPreview(w) : timingPreview(w, nominal);
    return { trace, ...levels(w, nominal) };
  }
  const x = display(a);
  const y = display(b);
  if (settings.track === "invert") { y.trace.volts = y.trace.volts.map(value => -value); }
  const traces: Generator["preview"] = [x.trace, y.trace];
  return { settings, enabled, preview: traces, rmsVolts: [x.rms, y.rms], dbm: [x.dbm, y.dbm],
    timing: [armed(a, enabled[0]), armed(b, enabled[1])] };
}

type Entry = Extract<GeneratorControl, { entry: unknown }>["entry"];

function entered(settings: GeneratorSettings, { channel, value }: Entry)
{
  const next = structuredClone(settings);
  const w = next.channels[channel - 1];
  if ("periodSeconds" in value) { w.frequencyHz = 1 / value.periodSeconds; }
  else if ("widthSeconds" in value)
  {
    w.dutyPercent = value.widthSeconds * w.frequencyHz * 100;
    w.riseSeconds = Math.min(w.riseSeconds!, 0.625 * value.widthSeconds);
    w.fallSeconds = Math.min(w.fallSeconds!, 0.625 * value.widthSeconds);
  }
  else if ("highVolts" in value || "lowVolts" in value)
  {
    const high = "highVolts" in value ? value.highVolts : w.offsetVolts + w.amplitudeVpp / 2;
    const low = "lowVolts" in value ? value.lowVolts : w.offsetVolts - w.amplitudeVpp / 2;
    if (high < low) { throw new Error("High level must be above low level."); }
    w.amplitudeVpp = high - low;
    w.offsetVolts = (high + low) / 2;
  }
  else
  {
    const rms = "dbm" in value ? Math.sqrt(0.001 * w.loadOhms! * 10 ** (value.dbm / 10)) : value.rmsVolts;
    w.amplitudeVpp = rms * (w.shape === "square" ? 2 : Math.sqrt(8));
  }
  return next;
}

export async function placedGenerator(page: Page, generator: GeneratorSettings = { channels: [sine(1), sine(2)] },
  wiring: "connected" | "open" | "legacy" | "counter" | "partialSync" = "connected")
{
  await page.setViewportSize({ width: 1440, height: 1720 });
  const symbol = draftSymbols.FunctionGenerator;
  const count = wiring === "legacy" ? 4 : wiring === "counter" || wiring === "open" ? 6 : 10;
  const pins = symbol.pins.slice(0, count).map(({ name, x, y }) => ({ name, offset: { x, y } }));
  const disconnected = wiring === "open" ? "CNT-" : wiring === "partialSync" ? "SY1-" : undefined;
  const counter = counterInput();
  let source = report(generator, [false, false]);
  const { calls, saved } = await bench(page, { generator }, (action, status) =>
  {
    if (action.type === "addGenerator")
    {
      source = report(action.settings, [false, false]);
      counter.attach(source, action.channels.some(c => c.number === 3));
      syncStatus(source, action.channels);
      status.devices.push({ instance: "1", generator: source, channels: action.channels.map(c =>
        ({ number: c.number, kind: c.port.type, frequencyHz: null, units: ["V"] })) });
      return "1";
    }
    if (action.type === "acquire" && action.instance === "1") { counter.acquire(source, status); return null; }
    if (action.type !== "generator" || action.instance !== "1") { throw new Error("Unexpected generator control"); }
    const control = action.control;
    if (typeof control === "string")
    {
      if (control === "reset") { source.enabled = [false, false]; }
      if (control === "reset") { counter.control(source, { counter: "off" }); }
      source = { ...report(source.settings, source.enabled), counter: source.counter };
      status.devices[0].generator = source;
    }
    else
    {
      if ("output" in control)
      {
        const i = control.output.channel - 1;
        source.enabled[i] = control.output.enabled;
        source.timing![i] = armed(source.settings.channels[i], source.enabled[i]);
      }
      else if ("trigger" in control || "external" in control) { triggerEvent(source, control); }
      else if ("counter" in control || "counterSettings" in control) { counter.control(source, control); }
      else if ("syncOutput" in control) { syncChange(source, control.syncOutput); }
      else
      {
        const request = "entry" in control ? entered(source.settings, control.entry) :
          "settings" in control ? control.settings : control;
        const next = linkedSettings(source.settings, request);
        for (const w of next.channels)
        {
          if (w.shape === "harmonic" && activeOrders(w).some(o => o.amplitudeVpp && o.order * w.frequencyHz > 25e6))
          { throw new Error("An active harmonic exceeds 25 MHz."); }
          if (w.shape === "pulse" && Math.max(w.riseSeconds!, w.fallSeconds!) > 0.625 * w.dutyPercent / 100 / w.frequencyHz)
          { throw new Error("Pulse edges cannot exceed 0.625 times the width."); }
        }
        const result = report(next, source.enabled);
        result.counter = source.counter;
        for (const i of [0, 1])
        {
          if (JSON.stringify(next.channels[i]) === JSON.stringify(source.settings.channels[i]))
          { result.timing![i] = source.timing![i]; }
        }
        source = result;
        status.devices[0].generator = source;
      }
    }
    syncStatus(source, status.devices[0].channels);
    return null;
  }, {
    parts: [{ id: 1, kind: "FunctionGenerator", label: "FG1", value: "", at: { x: 16, y: 13 }, pins,
      rotation: "None", mirrored: false, hidden: false, locked: false }],
    selected: [1], instrumentTerminals: { 1: pins.map(pin => pin.name !== disconnected) },
  });
  await page.getByRole("button", { name: "Open FG1 · Function generator" }).click();
  const panel = page.getByRole("region", { name: "FG1 · Simulated function generator", exact: true });
  const button = (name: string) => panel.getByRole("button", { name, exact: true });
  const field = (name: string) => panel.getByRole("textbox", { name, exact: true });
  const select = (name: string) => panel.getByRole("combobox", { name, exact: true });
  const channel = (n: number) => panel.getByRole("tab", { name: "CH" + n, exact: true }).click();
  const edit = async (name: string, value: string) =>
  {
    await field(name).fill(value);
    await field(name).press("Enter");
  };
  const capture = async (name: string) =>
  {
    const directory = process.env.TIARA_DG_SCREENSHOTS;
    if (!directory) { return; }
    await panel.focus();
    await page.mouse.move(0, 0);
    await panel.screenshot({ path: join(directory, name + ".png") });
  };
  await expect(button("Output 1")).toBeEnabled();
  await expect(button("Output 2")).toBeEnabled();
  return { calls, panel, button, field, select, channel, edit, capture, saved, pulse: counter.pulse,
    source: () => source, wave: (n = 1) => source.settings.channels[n - 1] };
}
