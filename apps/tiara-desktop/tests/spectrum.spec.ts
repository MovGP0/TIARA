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
      case "update":
      {
        // A lead selected during session startup travels with the initial add.
        const channels = action.channels.map(c => ({ number: c.number, kind: c.port.type, frequencyHz: null, units: [] }));
        if (action.type === "update")
        {
          status.devices[0].channels = channels;
          break;
        }
        receiver = { settings: action.settings as SpectrumSettings, mode: "stop", trace: null };
        status.devices.push({ instance: "1", channels, spectrum: receiver });
        return "1";
      }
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
  for (const detector of ["negativePeak", "normal", "voltageAverage", "rms"])
  {
    await panel.getByRole("combobox", { name: "Detector" }).selectOption(detector);
    await expect.poll(() => saved.get("spectrum")?.settings.detector).toBe(detector);
  }
  await button("Frequency").click();
  await set("Start", "10 kHz");
  await button("Tracking generator").click();
  await set("Power range (dB)", "8");
  await set("TG level offset (dB)", "3");
  await button("Power sweep").click();
  await expect(panel).toContainText("TG readout -7 → 1 dBm");
  await expect.poll(() => saved.get("spectrum")?.settings).toMatchObject({
    trackingDbm: -10, trackingOffsetDb: 3, powerSweep: true, powerRangeDb: 8,
  });
  await expect(button("Run")).toBeDisabled();
  await panel.getByLabel("CH2 tracking output").selectOption({ label: "R2 · 1" });
  await expect(button("Run")).toBeEnabled();
  await expect.poll(() => saved.get("spectrum")?.settings).toMatchObject({ detector: "rms", trace: "maxHold", tracking: true });
  await page.setViewportSize({ width: 360, height: 640 });
  expect(await panel.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
  await button("Clear").click();
  await expect(panel).toContainText("Awaiting sweep");
});

test("stored reference, pad loss and marker navigation inspect the stopped sweep", async ({ page }) =>
{
  const settings = { ...defaults, startHz: 1e6, tracking: true };
  const receiver: Spectrum = { settings, mode: "stop", trace: null, hasReference: false, normalized: false };
  receiver.mask = { upper: { enabled: false, points: [] }, lower: { enabled: false, points: [] } };
  let reference: number | null = null;
  let captures = 0;
  const display = () =>
  {
    const attenuation = captures > 1 ? 20 * Math.log10(0.5) : 0;
    const dbm = settings.trackingDbm + attenuation - (receiver.normalized ? reference! : 0);
    const bins = [1e6, 1.1e6].map(frequencyHz => ({ frequencyHz, dbm }));
    receiver.trace = { bins, peak: bins[0], markers: [bins[0], bins[1]], deltaHz: 1e5, deltaDb: 0, resolutionHz: 1e5 };
  };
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
      captures++; display(); receiver.mode = "stop";
      if (receiver.mask?.upper.enabled) { receiver.statistics = { passed: 1, sweeps: 1, failure: null }; }
    }
    if (action.type === "spectrum")
    {
      const control = action.control;
      if (control === "single") { receiver.mode = "single"; }
      if (control === "clearStatistics") { receiver.statistics = { passed: 0, sweeps: 0, failure: null }; }
      if (control === "storeReference") { reference = settings.trackingDbm; receiver.hasReference = true; }
      if (typeof control === "object")
      {
        if ("normalize" in control) { receiver.normalized = control.normalize; display(); }
        if ("mask" in control) { receiver.mask = control.mask; }
        if ("selectPair" in control) { receiver.pair = control.selectPair; }
        if ("limits" in control) { receiver.limits = control.limits; }
        if ("search" in control)
        {
          if (control.search === "left") { throw new Error("No peak found"); }
          receiver.settings = { ...settings, markersHz: [1.1e6, 1.1e6] };
          receiver.bandwidth = { leftHz: 1.05e6, rightHz: 1.12e6, widthHz: 70000 };
        }
      }
    }
    return null;
  });
  await launch("SpectrumAnalyzer", "mnSPAVirtual");
  const panel = page.getByRole("region", { name: "Simulated Spectrum analyzer" });
  const button = (name: string) => panel.getByRole("button", { name, exact: true });
  await panel.getByLabel("CH1 rf input").selectOption({ label: "R1 · 1" });
  await panel.getByLabel("CH2 tracking output").selectOption({ label: "R2 · 1" });
  await expect(button("Normalize")).toBeDisabled();
  await button("Single").click();
  await button("Store Reference").click();
  await button("Normalize").click();
  await expect(panel.getByRole("img", { name: "Peak 1 MHz · 0 dB", exact: true })).toBeVisible();
  await button("Single").click();
  await expect(panel.getByRole("img", { name: "Peak 1 MHz · -6.021 dB", exact: true })).toBeVisible();
  await button("Normalize").click();
  await expect(panel).toContainText("-16.021 dBm");
  await button("Markers").click();
  await panel.getByLabel("Marker pair").selectOption("4");
  await expect(panel).toContainText("Pair 4 · -3 dB BW —");
  await button("Peak left").click();
  await expect(panel).toContainText("No peak found");
  await button("Peak right").click();
  await expect(panel).toContainText("BW 70 kHz");
  await button("Next peak").click();
  const field = panel.getByRole("textbox", { name: "N dB BW" });
  await field.fill("-6");
  await field.press("Enter");
  await expect(panel).toContainText("Pair 4 · -6 dB BW");
  expect(calls.filter(action => action.type === "acquire")).toHaveLength(2);
  await button("Limits").click();
  await panel.getByRole("checkbox", { name: "Upper limit" }).check();
  await panel.getByLabel("Upper limit points").fill("1000000 -10\n2000000 -12");
  await panel.getByLabel("Lower limit points").fill("bad");
  await button("Apply limits").click();
  await expect(panel).toContainText("Enter frequency and level");
  await panel.getByLabel("Lower limit points").fill("");
  await button("Apply limits").click();
  await expect(panel).toContainText("Limits active · awaiting sweep");
  expect(receiver.mask?.upper.points).toEqual([[1e6, -10], [2e6, -12]]);
  await button("Single").click();
  await expect(panel).toContainText("Pass · 1/1 passed (100.0%)");
  await button("Clear statistics").click();
  await expect(panel).toContainText("Limits active · awaiting sweep");
});
