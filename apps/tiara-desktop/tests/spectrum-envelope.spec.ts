import { expect, test } from "@playwright/test";
import { bench } from "./fixtures/bench";
import type { Envelope, Spectrum, SpectrumSettings } from "../src/instruments/spectrumTypes";

test("zero span keeps Single armed for video, reads timed bursts and restores swept controls", async ({ page }, testInfo) =>
{
  const settings: SpectrumSettings = {
    startHz: 0, stopHz: 2e6, referenceDbm: 0, attenuationDb: 0, rbwHz: 5000, vbwHz: 5000,
    impedanceOhms: 50, detector: "peak", trace: "live", markersHz: [8e5, 1e6], tracking: false, trackingDbm: -10,
  };
  const receiver: Spectrum = { settings, mode: "stop", trace: null, envelope: null };
  let gate = false;
  let captures = 0;
  function markers(envelope: Envelope)
  {
    const sweep = envelope.sweep;
    if (!sweep) { return; }
    const [a, b] = envelope.settings.markersSeconds;
    sweep.markers = [sweep.points[Math.round(a * 1e6)], sweep.points[Math.round(b * 1e6)]];
  }
  const { launch } = await bench<"spectrum">(page, { spectrum: settings }, (action, status) =>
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
    if (action.type === "spectrum")
    {
      const control = action.control;
      if (control === "single") { receiver.mode = "single"; }
      if (typeof control === "object" && "zeroSpan" in control)
      {
        const next = control.zeroSpan;
        if (!next) { receiver.envelope = null; receiver.mode = "stop"; }
        else
        {
          receiver.envelope = { settings: next, waiting: false, sweep: receiver.envelope?.sweep ?? null };
          markers(receiver.envelope);
        }
      }
    }
    if (action.type === "acquire" && receiver.envelope)
    {
      const env = receiver.envelope;
      if (!gate && env.settings.videoDbm !== null) { env.waiting = true; return null; }
      const points = Array.from({ length: 64 }, (_, i) =>
        ({ seconds: i * 1e-6, dbm: i < 12 || i >= 32 && i < 44 ? -10 : null }));
      env.sweep = { startPs: 80_000_000, durationSeconds: 64e-6, points, markers: [points[0], points[32]] };
      markers(env);
      captures++;
      env.waiting = false;
      receiver.mode = "stop";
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
  await panel.getByLabel("CH1 rf input").selectOption({ label: "R1 · 1" });
  await button("Zero span").click();
  await expect(panel.getByRole("img", { name: "Carrier envelope over time" })).toBeVisible();
  await expect(button("Tracking generator")).toHaveCount(0);
  const detector = panel.getByLabel("Detector");
  const trigger = panel.getByRole("combobox", { name: "Trigger" });
  await detector.selectOption("rms");
  await expect(trigger.locator('[value="video"]')).toHaveJSProperty("disabled", true);
  await detector.selectOption("peak");
  await trigger.selectOption("video");
  await expect(detector.locator('[value="voltageAverage"]')).toHaveJSProperty("disabled", true);
  await enter("Trigger level (dBm)", "-30");
  await button("Single").click();
  await expect(panel).toContainText("Waiting for video trigger");
  expect(captures).toBe(0);
  expect(receiver.mode).toBe("single");
  gate = true;
  await expect(panel).toContainText("Sweep complete");
  await expect(panel).toContainText("Sweep start 80 µs");
  await expect(panel).toContainText("Δt 32 µs · Δ 0 dB");
  await enter("Time marker 1", "5 us");
  await enter("Time marker 2", "37 us");
  await expect(panel).toContainText("2 · 37 µs · -10 dBm");
  await panel.screenshot({ path: testInfo.outputPath("zero-span.png") });
  expect(captures).toBe(1);
  await page.setViewportSize({ width: 360, height: 640 });
  expect(await panel.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
  await button("Zero span").click();
  await expect(panel.getByRole("textbox", { name: "Span", exact: true })).toHaveValue("2 MHz");
  await expect(button("Tracking generator")).toBeVisible();
  await expect(panel).toContainText("Awaiting sweep");
});
