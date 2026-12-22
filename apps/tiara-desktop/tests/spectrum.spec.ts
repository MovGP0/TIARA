import { expect, test } from "@playwright/test";
import { bench } from "./fixtures/bench";
import type { Spectrum, SpectrumSettings } from "../src/instruments/spectrumTypes";

const defaults: SpectrumSettings = {
  startHz: 0, stopHz: 2e6, referenceDbm: 0, attenuationDb: 0, rbwHz: 5000, vbwHz: 5000,
  impedanceOhms: 50, detector: "sample", trace: "live", markersHz: [1e6, 1.1e6], tracking: false, trackingDbm: -10,
};

test("two tones, frozen marker inspection, tracking leads and trace persistence", async ({ page }, testInfo) =>
{
  let receiver: Spectrum;
  const { launch, calls, saved } = await bench<"spectrum">(page, { spectrum: defaults }, (action, status) =>
  {
    expect(status.mode?.type).toBe("waveform");
    switch (action.type)
    {
      case "addSpectrum":
        receiver = { settings: action.settings as SpectrumSettings, mode: "stop", trace: null };
        status.devices.push({ instance: "1", channels: [], spectrum: receiver });
        return "1";
      case "update":
        status.devices[0].channels = action.channels.map(c => ({ number: c.number, kind: c.port.type, frequencyHz: null, units: [] }));
        break;
      case "spectrum":
        if (typeof action.control === "object" && "settings" in action.control)
        {
          receiver.settings = action.control.settings as SpectrumSettings;
        }
        else if (action.control === "run" || action.control === "single" || action.control === "stop") { receiver.mode = action.control; }
        else if (action.control === "reset") { receiver.mode = "stop"; receiver.trace = null; }
        break;
      case "acquire":
      {
        const { startHz, stopHz, rbwHz, markersHz, impedanceOhms } = receiver.settings;
        const bins = Array.from({ length: Math.floor((stopHz - startHz) / rbwHz) + 1 }, (_, i) =>
        {
          const frequencyHz = startHz + i * rbwHz;
          const rms = frequencyHz === 1e6 ? 0.1 : frequencyHz === 1.1e6 ? 0.05 : 0;
          return { frequencyHz, dbm: rms ? 10 * Math.log10(rms ** 2 / impedanceOhms * 1000) : null };
        });
        const at = (out: number) => bins[Math.round((out - startHz) / rbwHz)];
        const a = at(markersHz[0]);
        const b = at(markersHz[1]);
        receiver.trace = { bins, peak: at(1e6), markers: [a, b], deltaHz: b.frequencyHz - a.frequencyHz,
          deltaDb: a.dbm !== null && b.dbm !== null ? b.dbm - a.dbm : null, resolutionHz: rbwHz };
        if (receiver.mode === "single") { receiver.mode = "stop"; }
        break;
      }
      default: throw new Error("Unexpected action " + action.type);
    }
    return null;
  });
  await launch("SpectrumAnalyzer", "mnSPAVirtual");
  const panel = page.getByRole("region", { name: "Simulated Spectrum analyzer" });
  const button = (name: string) => panel.getByRole("button", { name, exact: true });
  const set = async (name: string, value: string) =>
  {
    const field = panel.getByRole("textbox", { name });
    await field.fill(value);
    await field.press("Enter");
  };
  await expect(button("Run")).toBeDisabled();
  await panel.getByLabel("CH1 rf input").selectOption({ label: "R1 · 1" });
  await button("Single").press("Space");
  await expect(panel).toContainText("Δ 100 kHz · -6.021 dB");
  await page.screenshot({ path: testInfo.outputPath("spectrum.png") });
  await button("Peak → 1").click();
  await set("Marker 2", "1 MHz");
  await expect(panel).toContainText("Δ 0 Hz · 0 dB");
  expect(calls.filter(action => action.type === "acquire")).toHaveLength(1);
  await button("Trace").click();
  await button("Max hold").click();
  await panel.getByRole("combobox", { name: "Detector" }).selectOption("rms");
  await button("Frequency").click();
  await set("Start", "10 kHz");
  await button("Tracking generator").click();
  await expect(button("Run")).toBeDisabled();
  await panel.getByLabel("CH2 tracking output").selectOption({ label: "R2 · 1" });
  await expect(button("Run")).toBeEnabled();
  await expect.poll(() => saved.get("spectrum")?.settings).toMatchObject({ detector: "rms", trace: "maxHold", tracking: true });
  await page.setViewportSize({ width: 360, height: 640 });
  expect(await panel.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
  await button("Clear").click();
  await expect(panel).toContainText("Awaiting sweep");
});
