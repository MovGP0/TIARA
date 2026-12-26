import { expect, test } from "@playwright/test";
import { bench } from "./fixtures/bench";
import type { Spectrum, SpectrumSettings, SpectrumTrace } from "../src/instruments/spectrumTypes";

function sweep(level: (i: number) => number): SpectrumTrace
{
  const bins = Array.from({ length: 201 }, (_, i) => ({ frequencyHz: i * 1e4, dbm: level(i) }));
  const peak = bins.reduce((a, b) => a.dbm >= b.dbm ? a : b);
  return { bins, peak, markers: [bins[80], bins[100]], deltaDb: bins[100].dbm - bins[80].dbm,
    deltaHz: 2e5, resolutionHz: 1e4 };
}

test("spectrum T2 stays frozen while T3 averages and math follows the chosen sources", async ({ page }, testInfo) =>
{
  const settings: SpectrumSettings = {
    startHz: 0, stopHz: 2e6, referenceDbm: 0, attenuationDb: 0, rbwHz: 1e4, vbwHz: 1e4, impedanceOhms: 50,
    detector: "peak", trace: "live", markersHz: [8e5, 1e6], tracking: false, trackingDbm: -10,
  };
  const receiver: Spectrum = { settings, mode: "stop", trace: null, secondary: [null, null], averageCounts: [0, 0, 0] };
  const original = (i: number) => -73 + 63 * Math.exp(-(((i - 100) / 30) ** 2));
  const loss = (i: number) => 8 + 12 * Math.exp(-(((i - 100) / 26) ** 2));
  const quiet = (i: number) => original(i) - loss(i);
  let captures = 0;
  const { launch, saved } = await bench<"spectrum">(page, { spectrum: settings }, (action, status) =>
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
      captures++;
      receiver.mode = "stop";
      receiver.trace = sweep(captures === 1 ? original : quiet);
      receiver.averageCounts = [0, 0, captures];
      receiver.secondary = [sweep(original), captures === 1 ? sweep(original) :
        sweep(i => 10 * Math.log10((10 ** (original(i) / 10) + 10 ** (quiet(i) / 10)) / 2))];
    }
    if (action.type === "spectrum")
    {
      const control = action.control;
      if (control === "single") { receiver.mode = "single"; }
      if (typeof control === "object" && "settings" in control)
      {
        const next = control.settings as SpectrumSettings;
        if (next.secondary?.[0] === "blank") { receiver.secondary = [null, receiver.secondary?.[1] ?? null]; }
        receiver.settings = next;
        const math = next.math;
        const sources = [receiver.trace, ...receiver.secondary ?? []];
        const a = math && math.kind !== "off" ? sources[math.a - 1] : null;
        const b = math?.kind === "difference" ? sources[math.b - 1] : null;
        receiver.mathTrace = a && b ? sweep(i => a.bins[i].dbm! - b.bins[i].dbm!) :
          a && math?.kind === "offset" ? sweep(i => a.bins[i].dbm! + math.db) : null;
      }
    }
    return null;
  });
  await launch("SpectrumAnalyzer", "mnSPAVirtual");
  const panel = page.getByRole("region", { name: "Simulated Spectrum analyzer" });
  const button = (name: string) => panel.getByRole("button", { name, exact: true });
  await panel.getByLabel("CH1 rf input").selectOption({ label: "R1 · 1" });
  await button("Trace").click();
  const mode = panel.getByLabel("Trace type");
  await button("T2").click();
  await mode.selectOption("live");
  await button("T3").click();
  await mode.selectOption("powerAverage");
  await panel.getByLabel("Average count").fill("2");
  await panel.getByLabel("Average count").press("Enter");
  await expect.poll(() => saved.get("spectrum")?.settings.averages).toEqual([100, 100, 2]);
  await button("Single").click();
  const levels = panel.getByRole("region", { name: "Trace levels" });
  await expect(levels).toContainText("Power average 1/2");
  const frozen = panel.locator('[data-trace="T2"]');
  const before = await frozen.getAttribute("points");
  await button("T2").click();
  await mode.selectOption("freeze");
  await button("Single").click();
  await expect(levels).toContainText("Power average 2/2");
  await expect(frozen).toHaveAttribute("points", before!);
  await expect(levels).toContainText("T2 · Freeze");
  await expect(levels).toContainText("-12.967 dBm");
  await button("T3").click();
  await panel.screenshot({ path: testInfo.outputPath("traces.png") });
  await button("Math").click();
  await panel.getByLabel("Operation").selectOption("difference");
  await expect(levels).toContainText("Math · T1 − T2");
  await expect(panel.locator("[data-trace]")).toHaveCount(4);
  await panel.screenshot({ path: testInfo.outputPath("trace-math.png") });
  await panel.getByRole("combobox", { name: "Trace A", exact: true }).selectOption("3");
  await panel.getByLabel("Operation").selectOption("offset");
  await panel.getByRole("textbox", { name: "Offset (dB)" }).fill("-6");
  await panel.getByRole("textbox", { name: "Offset (dB)" }).press("Enter");
  await expect(levels).toContainText("Math · T3 − 6 dB");
  await expect(levels).toContainText("-18.967 dBm");
  await button("T2").click();
  await mode.selectOption("blank");
  await expect(frozen).toHaveCount(0);
  await expect.poll(() => saved.get("spectrum")?.settings).toMatchObject({
    secondary: ["blank", "powerAverage"], math: { kind: "offset", a: 3, db: -6 },
  });
  expect(captures).toBe(2);
  await page.setViewportSize({ width: 360, height: 640 });
  expect(await panel.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
});
