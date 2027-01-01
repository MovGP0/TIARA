import { expect, test, type Page } from "@playwright/test";
import { bench } from "./fixtures/bench";
import type { Signal, SignalBand, SignalInspection, SignalSettings } from "../src/instruments/signalTypes";

const defaults: SignalSettings = {
  sampleRateHz: 1e6, samples: 1024, fftSize: 128, trigger: "auto", levelVolts: 0, pretriggerPercent: 25,
  window: "rectangular", centerHz: null, spanHz: null, rbw: null, persistenceSeconds: null,
};

function band(settings: SignalSettings): SignalBand
{
  const { sampleRateHz, samples, window, centerHz, spanHz, rbw } = settings;
  const fftSize = rbw ? samples / (2 ** (rbw - 1)) : settings.fftSize;
  const binHz = sampleRateHz / fftSize;
  const nyquistHz = sampleRateHz / 2;
  const center = centerHz ?? nyquistHz / 2;
  const half = (spanHz ?? nyquistHz) / 2;
  if (center - half < 0 || center + half > nyquistHz || half <= 0) { throw new Error("Outside Nyquist"); }
  return { fftSize, binHz, nyquistHz, rbwHz: binHz * (window === "hann" ? 1.5 : 1), firstHz: center - half, lastHz: center + half };
}

function memory(): SignalInspection
{
  return { history: [], selected: 1, markerTrace: 1, markerBin: 0, coupled: true, density: [], floorDbv: -120, bucketDb: 2, height: 80 };
}

// Independent direct DFT of a stationary carrier plus a shorter swept burst.
// Only rectangular and Hann windows are exercised by the browser fixture.
function acquire(device: Signal)
{
  const { samples, window, trigger, mask } = device.settings;
  const { fftSize, binHz, firstHz, lastHz } = device.band!;
  const stepPs = 1e6;
  const volts = Array.from({ length: samples }, (_, n) =>
    Math.SQRT2 * (0.25 * Math.sin(Math.PI * n / 4) + (n >= 256 && n < 768
      ? 0.6 * Math.sin(2 * Math.PI * n * (0.145 + n * 0.00008)) : 0)));
  const weights = Array.from({ length: fftSize }, (_, n) => window === "hann" ? (1 - Math.cos(2 * Math.PI * n / fftSize)) / 2 : 1);
  const sum = weights.reduce((s, w) => s + w, 0);
  const rows = [];
  for (let start = 0; start + fftSize <= samples; start += fftSize / 2)
  {
    const bins = [];
    for (let i = firstHz / binHz; i <= lastHz / binHz; i++)
    {
      let real = 0; let imag = 0;
      weights.forEach((weight, n) =>
      {
        const angle = 2 * Math.PI * n * i / fftSize;
        real += Math.cos(angle) * weight * volts[start + n];
        imag += Math.sin(angle) * weight * volts[start + n];
      });
      bins.push(Math.hypot(real, imag) * (i === 0 || i === fftSize / 2 ? 1 : Math.SQRT2) / sum);
    }
    const raw = volts.slice(start, start + fftSize);
    const row = { atPs: (start + fftSize / 2) * stepPs, rmsVolts: bins, durationPs: fftSize * stepPs,
      windowRmsVolts: Math.sqrt(raw.reduce((sum, v) => sum + v * v, 0) / fftSize) };
    if (trigger === "mask" && mask)
    {
      if (!bins.some((v, j) => firstHz + j * binHz >= mask.startHz && firstHz + j * binHz <= mask.stopHz && v >= mask.upper![0])) { continue; }
      rows.push(row);
      break;
    }
    rows.push(row);
  }
  if (!rows.length) { return; }
  const inspection = memory();
  inspection.history = [...rows].reverse();
  inspection.power = rows.slice().reverse().map(({ atPs, windowRmsVolts, durationPs }) =>
  {
    const watts = windowRmsVolts ** 2 / (device.settings.impedanceOhms ?? 50);
    return { atPs, watts, joules: watts * durationPs * 1e-12, dbm: watts ? 10 * Math.log10(watts * 1000) : null };
  });
  inspection.markerBin = Math.round((125e3 - firstHz) / binHz);
  rows.forEach(row => row.rmsVolts.forEach((v, bin) =>
  {
    const bucket = Math.max(0, Math.floor((20 * Math.log10(v) + 120) / 2));
    const cell = inspection.density.find(c => c.bin === bin && c.bucket === bucket);
    if (cell) { cell.hits++; }
    else { inspection.density.push({ bucket, bin, hits: 1, opacity: 1 }); }
  }));
  const startPs = rows[0].atPs - fftSize / 2 * stepPs;
  const region = trigger === "mask" ? volts.slice(startPs / stepPs, startPs / stepPs + fftSize) : volts;
  device.inspection = inspection;
  device.capture = { startPs, stepPs, triggerPs: trigger === "mask" ? rows[0].atPs : null, volts: region,
    minVolts: Math.min(...region), maxVolts: Math.max(...region), meanVolts: region.reduce((s, v) => s + v, 0) / region.length,
    rmsVolts: Math.sqrt(region.reduce((s, v) => s + v * v, 0) / region.length), binHz, spectrogram: rows };
  device.mode = "stop";
}

async function setup(page: Page)
{
  const device: Signal = { settings: defaults, mode: "stop", capture: null, band: band(defaults), inspection: memory() };
  const { launch, calls, saved } = await bench<"signal">(page, { signal: defaults }, (action, status) =>
  {
    switch (action.type)
    {
      case "addSignal": status.devices.push({ instance: "1", channels: [], signal: device }); return "1";
      case "update":
        status.devices[0].channels = action.channels.map(c => ({ number: c.number, kind: c.port.type, frequencyHz: null, units: [] }));
        break;
      case "signal":
      {
        const memoryState = device.inspection!;
        const control = action.control;
        if (typeof control === "object" && "settings" in control)
        {
          const next = control.settings as SignalSettings;
          device.band = band(next);
          if (device.settings.impedanceOhms !== next.impedanceOhms)
          {
            const ratio = (device.settings.impedanceOhms ?? 50) / next.impedanceOhms!;
            memoryState.power?.forEach(power =>
            {
              power.watts = power.watts! * ratio;
              power.joules = power.joules! * ratio;
              power.dbm = 10 * Math.log10(1000 * power.watts);
            });
          }
          else if (device.settings.persistenceSeconds !== next.persistenceSeconds) { memoryState.density = []; }
          else { device.capture = null; device.inspection = memory(); }
          device.settings = next;
        }
        else if (typeof control === "object" && "inspect" in control)
        {
          const command = control.inspect;
          if ("trace" in command) { memoryState.selected = command.trace; }
          if ("timePs" in command)
          {
            const distances = memoryState.history.map(row => Math.abs(row.atPs - command.timePs));
            memoryState.selected = distances.indexOf(Math.min(...distances)) + 1;
          }
          if ("markerBin" in command) { memoryState.markerBin = command.markerBin; }
          if ("couple" in command) { memoryState.coupled = command.couple; }
          if ("markerTrace" in command) { memoryState.coupled = false; memoryState.markerTrace = command.markerTrace; }
          if (memoryState.coupled) { memoryState.markerTrace = memoryState.selected; }
        }
        else if (control === "clear") { memoryState.density = []; }
        else if (control === "reset") { device.capture = null; device.inspection = memory(); device.mode = "stop"; }
        else if (control === "single" || control === "stop") { device.mode = control; }
        else { throw new Error("Unexpected control"); }
        break;
      }
      case "acquire": acquire(device); break;
      default: throw new Error(action.type);
    }
    return null;
  });
  await launch("SignalAnalyzer", "mnSAVirtual");
  const panel = page.getByRole("region", { name: "Simulated Signal analyzer" });
  await panel.getByLabel("Signal input").selectOption({ label: "R1 · 1" });
  const button = (name: string) => panel.getByRole("button", { name, exact: true });
  const field = (label: string) => ["Trigger", "FFT size", "FFT window", "RBW preset", "Criterion"].includes(label)
    ? panel.getByRole("combobox", { name: label, exact: true })
    : panel.getByLabel(label, { exact: true });
  const edit = async (label: string, value: string) =>
  {
    await field(label).fill(value);
    await field(label).press("Enter");
  };
  await field("FFT window").selectOption("hann");
  await field("RBW preset").selectOption("4");
  await field("Center (Hz)").fill("156250");
  await field("Span (Hz)").fill("250000");
  await button("Set band").click();
  await expect(field("FFT size")).toBeDisabled();
  await expect(panel).toContainText("11.7188 kHz");
  return { panel, field, button, calls, saved, edit };
}

test("signal analyzer separates window bandwidth from FFT spacing and rejects a bad span", async ({ page }, info) =>
{
  const { panel, field, button, saved } = await setup(page);
  await button("Single").click();
  await expect(panel).toContainText("31.25 kHz to 281.25 kHz");
  await expect(panel).toContainText("7.8125 kHz/bin");
  await panel.screenshot({ path: info.outputPath("windows.png") });
  await field("Center (Hz)").fill("490000");
  await button("Set band").click();
  await expect(panel.getByRole("alert")).toContainText("Nyquist");
  await expect(button("Export CSV")).toBeEnabled();
  await expect.poll(() => saved.get("signal")?.settings).toMatchObject({ centerHz: 156250, spanHz: 250000, window: "hann", rbw: 4 });
  await button("Full span").click();
  await field("FFT window").selectOption("rectangular");
  await expect(field("RBW preset").locator("option")).toHaveCount(2);
  await expect(field("RBW preset")).toHaveValue("1");
});

test("stopped signal history browses nearest time, uncouples Marker Z and clears independently", async ({ page }, info) =>
{
  const { panel, field, button, calls, edit } = await setup(page);
  await button("Single").click();
  await button("History").click();
  await expect(panel).toContainText("Trace 1 of 15");
  await edit("Trace number", "8");
  await expect(field("Marker Z")).toHaveValue("8");
  await field("Couple marker").click();
  await expect(field("Couple marker")).not.toBeChecked();
  await edit("Trace time (s)", "0.000640001");
  await expect(field("Trace number")).toHaveValue("6");
  await expect(field("Marker Z")).toHaveValue("8");
  await edit("Marker bin", "25");
  await expect(panel).toContainText("226.563 kHz");
  await panel.screenshot({ path: info.outputPath("history.png") });
  await edit("Marker Z", "4");
  await field("Couple marker").click();
  await expect(field("Couple marker")).toBeChecked();
  await expect(field("Marker Z")).toHaveValue("6");
  expect(calls.filter(action => action.type === "acquire")).toHaveLength(1);
  await button("Clear").click();
  await expect(panel).toContainText("Acquire a record");
});

test("power windows follow the spectrogram in both directions and retain raw voltage readings", async ({ page }, info) =>
{
  const { panel, field, button, calls, edit, saved } = await setup(page);
  await button("Single").click();
  await button("Power").click();
  const spectrum = panel.getByRole("img", { name: "RMS voltage spectrum" });
  const map = panel.getByRole("img", { name: "Spectrogram history, newest at top" });
  const timeline = panel.getByRole("img", { name: "Average power by acquisition time" });
  await expect(panel).toContainText("1.25 mW");
  await expect(panel).toContainText("160 nJ");
  await expect(panel).toContainText("250 mV RMS");
  await expect(panel).toContainText("Window 128 µs");
  await expect.poll(() => map.evaluate((canvas: HTMLCanvasElement) =>
    canvas.getContext("2d")?.getImageData(0, 0, 1, 1).data[3])).toBe(255);
  await timeline.click();
  await expect(field("Trace number")).toHaveValue("8");
  await expect(panel).toContainText("Trace 8 · 512 µs");
  await expect(panel).toContainText("Peak 226.563 kHz");
  await panel.screenshot({ path: info.outputPath("power.png") });
  await map.click({ position: { x: 10, y: 1 } });
  await expect(field("Trace number")).toHaveValue("1");
  await expect(panel).toContainText("Peak 125 kHz");
  await edit("Reference impedance (Ω)", "100");
  await expect(panel).toContainText("625 µW");
  await expect(panel).toContainText("80 nJ");
  await expect(panel).toContainText("250 mV RMS");
  await expect.poll(() => saved.get("signal")?.settings.impedanceOhms).toBe(100);
  const view = panel.getByRole("combobox", { name: "Power view" });
  await view.selectOption("spectrum");
  await expect(map).toHaveCount(0);
  await expect(spectrum).toBeVisible();
  await view.selectOption("power");
  await expect(spectrum).toHaveCount(0);
  await edit("Trace number", "8");
  await button("History").click();
  await expect(field("Trace number")).toHaveValue("8");
  await edit("Trace time (s)", "0.000064");
  await button("Power").click();
  await expect(panel).toContainText("Trace 15 · 64 µs");
  await button("Time").click();
  await expect(panel.getByRole("img", { name: "Input voltage over time" })).toBeVisible();
  await expect(button("Export CSV")).toBeEnabled();
  expect(calls.filter(action => action.type === "acquire")).toHaveLength(1);
});

test("signal density retains a spectrum overlay and clears only its histogram", async ({ page }, info) =>
{
  const { panel, field, button, edit, saved } = await setup(page);
  await button("Single").click();
  await button("Density").click();
  await expect(panel).toContainText("Max 15 hits");
  const density = panel.getByRole("img", { name: "Density by frequency and amplitude" });
  const painted = () => density.evaluate((canvas: HTMLCanvasElement) =>
    canvas.getContext("2d")?.getImageData(0, 0, canvas.width, canvas.height).data.some(value => value !== 0));
  await expect.poll(painted).toBe(true);
  await expect(panel.getByRole("img", { name: "RMS voltage spectrum" })).toBeVisible();
  await panel.screenshot({ path: info.outputPath("density.png") });
  await button("Clear density").click();
  await expect(panel).toContainText("0 cells");
  await expect.poll(painted).toBe(false);
  await expect(button("Export CSV")).toBeEnabled();
  await field("Infinite").uncheck();
  await edit("Persistence (s)", "0.002");
  await expect.poll(() => saved.get("signal")?.settings.persistenceSeconds).toBe(0.002);
  await button("History").click();
  await expect(panel).toContainText("Trace 1 of 15");
});

test("signal frequency mask arms Single and holds only the first matching burst", async ({ page }, info) =>
{
  const { panel, field, button, saved } = await setup(page);
  await field("Trigger").selectOption("mask");
  await expect(button("Run")).toBeDisabled();
  await field("Start (Hz)").fill("180000");
  await field("Stop (Hz)").fill("260000");
  await field("Upper start").fill("0.3");
  await field("Upper stop").fill("0.3");
  await field("Lower mask (V RMS)").check();
  await field("Lower start").fill("0.000001");
  await field("Lower stop").fill("0.000002");
  await field("Criterion").selectOption("enterLeave");
  await button("Apply mask").click();
  await expect.poll(() => saved.get("signal")?.settings.mask).toMatchObject({ lower: [1e-6, 2e-6], criterion: "enterLeave" });
  await field("Criterion").selectOption("inside");
  await field("Lower mask (V RMS)").uncheck();
  await button("Apply mask").click();
  await button("Single").click();
  await expect(panel).toContainText("Matched");
  await expect(button("Export CSV")).toBeEnabled();
  await panel.screenshot({ path: info.outputPath("mask.png") });
  await button("History").click();
  await expect(panel).toContainText("Trace 1 of 1");
  await page.setViewportSize({ width: 360, height: 640 });
  expect(await panel.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
});
