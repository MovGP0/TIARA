import { expect, test } from "@playwright/test";
import { bench } from "./fixtures/bench";
import type { Spectrum, SpectrumSettings } from "../src/instruments/spectrumTypes";

test("spectrum measures stopped FFT power, compares sidebands and highlights occupied width", async ({ page }, testInfo) =>
{
  const bin = 1e6 / 1024;
  const settings: SpectrumSettings = {
    startHz: 0, stopHz: 500e3, referenceDbm: 20, attenuationDb: 0, rbwHz: bin, vbwHz: bin,
    impedanceOhms: 50, detector: "peak", trace: "live", markersHz: [128 * bin, 388 * bin], tracking: false, trackingDbm: -10,
  };
  const receiver: Spectrum = { settings, mode: "stop", trace: null, measure: { kind: "off" } };
  // Match the domain fixture. The peak detector displays only the larger of two main tones.
  const dbm = (milliwatts: number) => 10 * Math.log10(milliwatts);
  const main = dbm(10 + 2.5);
  const low = dbm(0.625);
  const high = dbm(0.15625);
  const { launch, calls } = await bench<"spectrum">(page, { spectrum: settings }, (action, status) =>
  {
    if (action.type === "addSpectrum")
    {
      status.devices.push({ instance: "1", channels: [], spectrum: receiver });
      return "1";
    }
    if (action.type === "update")
    {
      status.devices[0].channels = action.channels.map(c => ({ number: c.number, kind: c.port.type, frequencyHz: null, units: [] }));
    }
    if (action.type === "acquire")
    {
      const bins = Array.from({ length: 129 }, (_, i) => ({
        frequencyHz: i * 4 * bin, dbm: i === 32 ? low : i === 64 ? 10 : i === 97 ? high : null,
      }));
      receiver.trace = { bins, resolutionHz: bin, peak: bins[64], markers: [bins[32], bins[97]],
        deltaDb: high - low, deltaHz: 260 * bin };
      receiver.mode = "stop";
    }
    if (action.type === "spectrum")
    {
      const control = action.control;
      if (control === "single") { receiver.mode = "single"; }
      if (control === "reset") { receiver.trace = null; receiver.measurement = null; }
      if (typeof control === "object" && "measure" in control)
      {
        const request = control.measure;
        if (request.kind === "adjacent" && request.spacingHz < 45e3) { throw new Error("Adjust spacing to fit three non-overlapping channels inside the span"); }
        receiver.measure = request;
        switch (request.kind)
        {
          case "off": receiver.measurement = null; break;
          case "channel":
            receiver.measurement = { kind: "channel", powerDbm: main, densityDbmHz: main - dbm(request.widthHz) };
            break;
          case "adjacent":
            receiver.measurement = { kind: "adjacent", powerDbm: main, lowerDbm: low, upperDbm: high,
              lowerDbc: low - main, upperDbc: high - main };
            break;
          case "occupied":
            receiver.measurement = request.percent === 99 ?
              { kind: "occupied", lowerHz: 128 * bin, upperHz: 388 * bin, widthHz: 260 * bin, errorHz: 2 * bin } :
              { kind: "unresolved", reason: "Occupied power falls in one FFT bin." };
            break;
        }
      }
    }
    return null;
  });
  await launch("SpectrumAnalyzer", "mnSPAVirtual");
  const panel = page.getByRole("region", { name: "Simulated Spectrum analyzer" });
  const button = (name: string) => panel.getByRole("button", { name, exact: true });
  const enter = async (label: string, value: string) =>
  {
    const field = panel.getByRole("textbox", { name: label, exact: true });
    await field.fill(value);
    await field.press("Enter");
  };
  const result = panel.getByRole("region", { name: "FFT measurement" });
  await panel.getByLabel("CH1 rf input").selectOption({ label: "R1 · 1" });
  await button("Single").click();
  await expect(panel).toContainText("Peak · 250 kHz · 10 dBm");
  await button("Measure").click();
  const mode = panel.getByRole("combobox", { name: "Measurement" });
  const apply = button("Apply measurement");
  await mode.selectOption("channel");
  await enter("Channel width", "50 kHz");
  await apply.click();
  await expect(result).toContainText("Power 10.969 dBm");
  await expect(result).toContainText("Density -36.021 dBm/Hz");
  await panel.screenshot({ path: testInfo.outputPath("channel-power.png") });
  await mode.selectOption("adjacent");
  await enter("Adjacent width", "40 kHz");
  await enter("Channel spacing", "20 kHz");
  await apply.click();
  await expect(panel.getByRole("alert")).toContainText("Adjust spacing");
  await expect(result).toContainText("Density");
  await enter("Channel spacing", "125 kHz");
  await apply.click();
  await expect(result).toContainText("Lower -2.041 dBm");
  await expect(result).toContainText("-13.01 dBc");
  await expect(result).toContainText("Upper -8.062 dBm");
  await expect(result).toContainText("-19.031 dBc");
  await expect(panel.locator(".receiver-grid rect")).toHaveCount(3);
  expect(receiver.measure).toEqual({ kind: "adjacent", widthHz: 50000, adjacentHz: 40000, spacingHz: 125000 });
  await panel.screenshot({ path: testInfo.outputPath("adjacent-power.png") });
  await mode.selectOption("occupied");
  await enter("Occupied power (%)", "1");
  await apply.click();
  await expect(result).toContainText("one FFT bin");
  await enter("Occupied power (%)", "99");
  await apply.click();
  await expect(result).toContainText("Width 253.906 kHz");
  await expect(result).toContainText("Frequency error 1.95313 kHz");
  await panel.screenshot({ path: testInfo.outputPath("occupied-width.png") });
  expect(calls.filter(action => action.type === "acquire")).toHaveLength(1);
  await page.setViewportSize({ width: 360, height: 640 });
  expect(await panel.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
  await button("Clear").click();
  await expect(result).toContainText("Awaiting sweep");
  await mode.selectOption("off");
  await apply.click();
  await expect(result).toHaveCount(0);
});
