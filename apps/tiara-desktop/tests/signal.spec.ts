import { readFile } from "node:fs/promises";
import { expect, test } from "@playwright/test";
import { bench } from "./fixtures/bench";
import type { Signal, SignalSettings } from "../src/instruments/signalTypes";

const defaults: SignalSettings = {
  sampleRateHz: 1e6, samples: 1024, fftSize: 128, trigger: "auto", levelVolts: 0, pretriggerPercent: 25,
};

test("signal analyzer displays a frequency change, trigger, RMS and exact captured CSV samples", async ({ page }, testInfo) =>
{
  let analyzer: Signal;
  const { launch, calls, saved } = await bench<"signal">(page, { signal: defaults }, (action, status) =>
  {
    expect(status.mode?.type).toBe("waveform");
    switch (action.type)
    {
      case "addSignal":
        analyzer = { settings: action.settings as SignalSettings, mode: "stop", capture: null };
        status.devices.push({ instance: "1", channels: [], signal: analyzer });
        return "1";
      case "update":
        status.devices[0].channels = action.channels.map(c => ({ number: c.number, kind: c.port.type, frequencyHz: null, units: [] }));
        break;
      case "signal":
        if (typeof action.control === "object" && "settings" in action.control)
        {
          analyzer.settings = action.control.settings as SignalSettings;
        }
        else if (action.control === "single" || action.control === "run" || action.control === "stop") { analyzer.mode = action.control; }
        else if (action.control === "reset") { analyzer.mode = "stop"; analyzer.capture = null; }
        break;
      case "acquire":
      {
        const { sampleRateHz, samples, fftSize, pretriggerPercent } = analyzer.settings;
        const stepPs = 1e12 / sampleRateHz;
        const startPs = 100;
        const frequency = (n: number) => n < samples / 2 ? 1 / 8 : 1 / 4;
        const volts = Array.from({ length: samples }, (_, n) => Math.sin(2 * Math.PI * n * frequency(n)));
        const spectrogram = Array.from({ length: samples / fftSize }, (_, row) => ({
          atPs: startPs + (row + 0.5) * fftSize * stepPs,
          rmsVolts: Array.from({ length: fftSize / 2 + 1 }, (_, bin) =>
            bin === fftSize * frequency(row * fftSize) ? Math.SQRT1_2 : 0),
        }));
        analyzer.capture = { startPs, stepPs, volts, minVolts: -1, maxVolts: 1, meanVolts: 0, rmsVolts: Math.SQRT1_2,
          triggerPs: startPs + Math.round((samples - 1) * pretriggerPercent / 100) * stepPs, binHz: sampleRateHz / fftSize, spectrogram };
        if (analyzer.mode === "single") { analyzer.mode = "stop"; }
        break;
      }
      default: throw new Error("Unexpected action " + action.type);
    }
    return null;
  });
  await launch("SignalAnalyzer", "mnSAVirtual");
  const panel = page.getByRole("region", { name: "Simulated Signal analyzer" });
  const button = (name: string) => panel.getByRole("button", { name, exact: true });
  await expect(button("Single")).toBeDisabled();
  await panel.getByLabel("Signal input").selectOption({ label: "R1 · 1" });
  await panel.getByLabel("Samples").fill("128");
  await panel.getByLabel("Samples").press("Enter");
  await panel.getByLabel("FFT size").selectOption("32");
  await panel.getByRole("combobox", { name: "Trigger" }).selectOption("rising");
  await button("Single").press("Space");
  await expect(panel).toContainText("707.107 mV RMS");
  await expect(panel).toContainText("Trigger 32.0001 µs");
  await expect(panel.locator("svg title").filter({ hasText: "125 kHz · 707.107 mV" })).toHaveCount(2);
  await expect(panel.locator("svg title").filter({ hasText: "250 kHz · 707.107 mV" })).toHaveCount(2);
  await panel.screenshot({ path: testInfo.outputPath("signal.png") });
  const pending = page.waitForEvent("download");
  await button("Export CSV").click();
  const file = await pending;
  expect(file.suggestedFilename()).toBe("signal.csv");
  const rows = (await readFile(await file.path(), "utf8")).trim().split("\n");
  expect(rows).toHaveLength(129);
  expect(rows.slice(0, 3)).toEqual(["time_ps,volts", "100,0", "1000100," + Math.sin(Math.PI / 4)]);
  expect(calls.filter(action => action.type === "acquire")).toHaveLength(1);
  await expect.poll(() => saved.get("signal")?.settings).toMatchObject({ trigger: "rising", samples: 128, fftSize: 32 });
  await page.setViewportSize({ width: 360, height: 640 });
  expect(await panel.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
  await button("Clear").click();
  await expect(button("Export CSV")).toBeDisabled();
});
