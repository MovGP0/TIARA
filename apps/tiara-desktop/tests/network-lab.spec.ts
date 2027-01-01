import { expect, test, type Page } from "@playwright/test";
import { bench } from "./fixtures/bench";
import type { Network, NetworkSettings, NetworkPoint, NetworkTrace } from "../src/instruments/networkTypes";

const defaults: NetworkSettings = {
  startHz: 1e5, stopHz: 5e7, points: 201, logarithmic: true, referenceOhms: 50, aperture: 11,
  parameter: "s21", format: "magnitude", markersHz: [1e6, 1e7],
  segments: [
    { startHz: 1e5, stopHz: 2e6, points: 81, enabled: true },
    { startHz: 6e6, stopHz: 5e7, points: 81, enabled: true },
  ],
};

function response(settings: NetworkSettings): NetworkTrace
{
  const reflection = settings.parameter === "s11";
  const points = (settings.segments ?? []).flatMap((s, band) =>
    !s.enabled ? [] : Array.from({ length: s.points }, (_, i): NetworkPoint =>
    {
      const frequencyHz = s.startHz * (s.stopHz / s.startHz) ** (i / (s.points - 1));
      // 50 Ω series, 1 nF shunt and two 50 Ω ports. S11 = 1/(3+jω·100 ns), S21 = 2 S11.
      const x = 2 * Math.PI * frequencyHz * 1e-7;
      const scale = reflection ? 1 : 2;
      const real = scale * 3 / (9 + x * x);
      const imaginary = -x * real / 3;
      const magnitude = Math.hypot(real, imaginary);
      const phaseDegrees = -Math.atan(x / 3) * 180 / Math.PI;
      const re = 50 + 50 / (1 + x * x / 4);
      const im = -25 * x / (1 + x * x / 4);
      return { frequencyHz, band, real, imaginary, magnitude, db: 20 * Math.log10(magnitude),
        phaseDegrees, unwrappedDegrees: phaseDegrees, delaySeconds: 3e-7 / (9 + x * x),
        matching: reflection ? { swr: (1 + magnitude) / (1 - magnitude), impedance: [re, im],
          admittance: [re / (re * re + im * im), -im / (re * re + im * im)] } : null };
    }));
  const nearest = (hz: number) => points.reduce((a, b) => Math.abs(a.frequencyHz - hz) < Math.abs(b.frequencyHz - hz) ? a : b);
  return { calibrated: false, markers: [nearest(settings.markersHz[0]), nearest(settings.markersHz[1])], points };
}

async function setup(page: Page)
{
  let analyzer: Network;
  const { launch, calls } = await bench<"network">(page, { network: defaults }, (action, status) =>
  {
    switch (action.type)
    {
      case "addNetwork":
        analyzer = { settings: action.settings as NetworkSettings, trace: null, markers: ["normal", "normal"],
          processing: { memory: null, math: "off", extensions: [
            { enabled: false, delaySeconds: 0, lossDb: 0 }, { enabled: false, delaySeconds: 0, lossDb: 0 },
          ] },
          calibration: { standards: [[], []], active: null } };
        status.devices.push({ instance: "1", channels: [], network: analyzer });
        return "1";
      case "update":
        status.devices[0].channels = action.channels.map(c => ({ number: c.number, kind: c.port.type, frequencyHz: null, units: [] }));
        break;
      case "network":
      {
        const c = action.control;
        const proc = analyzer.processing;
        if (c === "storeMemory" && proc && analyzer.trace)
        {
          proc.memory = structuredClone(analyzer.trace.points);
          break;
        }
        if (typeof c !== "object") { throw new Error("Unexpected control"); }
        if ("settings" in c)
        {
          const next = c.settings as NetworkSettings;
          if (analyzer.settings.parameter !== next.parameter || !!analyzer.settings.fixture !== !!next.fixture) { analyzer.trace = null; }
          analyzer.settings = next;
        }
        else if ("extensions" in c && proc)
        {
          proc.extensions = c.extensions;
          // A port-one adjustment on the forward trace applies once.
          const extension = c.extensions[0];
          const trace = response(analyzer.settings);
          if (extension.enabled)
          {
            for (const point of trace.points)
            {
              if (point.db != null) { point.db += extension.lossDb; }
              if (point.phaseDegrees != null) { point.phaseDegrees += 360 * point.frequencyHz * extension.delaySeconds; }
            }
          }
          analyzer.trace = trace;
        }
        else if ("traceMath" in c && proc) { proc.math = c.traceMath; }
        else if ("collect" in c) { analyzer.calibration?.standards[c.collect.port].push(c.collect.standard); }
        else if ("apply" in c && analyzer.calibration) { analyzer.calibration.active = c.apply; }
        else if ("fixMarker" in c && analyzer.markers && analyzer.trace)
        {
          const p = analyzer.trace.markers[c.fixMarker.marker];
          if (p) { analyzer.markers[c.fixMarker.marker] = c.fixMarker.fixed ? { fixed: p } : "normal"; }
        }
        break;
      }
      case "acquire": analyzer.trace = response(analyzer.settings); break;
      default: throw new Error(action.type);
    }
    return null;
  }, { parts: ["R", "C"].map((kind, i) => ({
    id: i + 1, hidden: false, locked: false, mirrored: false, rotation: "None", kind,
    label: kind + "1", value: i ? "1n" : "50", at: { x: 8 + i * 12, y: 12 },
    pins: [{ name: "1", offset: { x: 0, y: -2 } }, { name: "2", offset: { x: 0, y: 2 } }],
  })) });
  await launch("NetworkAnalyzer", "Virtual1");
  const panel = page.getByRole("region", { name: "Simulated Network analyzer" });
  const button = (name: string) => panel.getByRole("button", { name, exact: true });
  await panel.getByLabel("CH1 port 1").selectOption({ label: "R1 · 1" });
  await panel.getByLabel("CH2 port 2").selectOption({ label: "C1 · 1" });
  return { panel, button, calls };
}

test("segmented traces, delay, reflection formats and marker commands inspect a stopped sweep", async ({ page }, info) =>
{
  const { panel, button, calls } = await setup(page);
  const display = panel.getByLabel("Display");
  await button("Bands").click();
  await panel.getByLabel("Band 2").uncheck();
  await expect(panel).toContainText("81 / 1601 points");
  await panel.getByLabel("Band 2").check();
  await button("Apply bands").click();
  await button("Sweep").click();
  await expect(panel).toContainText("162 points");
  await expect(panel.getByRole("img", { name: "Magnitude" }).locator("path")).toHaveAttribute("d", /^M[^M]+M[^M]+$/);
  await panel.screenshot({ path: info.outputPath("bands.png") });
  await expect(display.locator('option[value="swr"]')).toHaveJSProperty("disabled", true);
  await display.selectOption("delay");
  await expect(panel).toContainText("ns");
  await panel.screenshot({ path: info.outputPath("delay.png") });
  await panel.getByLabel("Aperture").fill("5");
  await panel.getByLabel("Aperture").press("Enter");
  await display.selectOption("unwrapped");
  await expect(panel.getByRole("img", { name: "Unwrapped phase" })).toBeVisible();
  await panel.screenshot({ path: info.outputPath("unwrapped.png") });
  await button("Markers").click();
  await panel.getByLabel("Delta ref").selectOption("0");
  await button("Fixed").click();
  await panel.getByLabel("Active").selectOption("1");
  await expect(panel).toContainText("Δ M2 − M1");
  await expect(panel).toContainText("M1 Ref Fixed");
  await panel.getByRole("combobox", { name: "Search", exact: true }).selectOption("target");
  await panel.getByRole("spinbutton", { name: "Target dB" }).fill("-8");
  await panel.getByLabel("Slope").selectOption("falling");
  await panel.getByRole("checkbox", { name: "Track", exact: true }).check();
  await button("Find").click();
  await expect.poll(() => calls.filter(c => c.type === "network").at(-1)).toMatchObject({
    control: { searchMarker: { marker: 1, search: { direction: "all", slope: "falling", targetDb: -8, tracking: true } } },
  });
  expect(calls.filter(c => c.type === "acquire")).toHaveLength(1);
  await panel.screenshot({ path: info.outputPath("markers.png") });
  await button("Stimulus").click();
  await panel.getByLabel("Parameter").selectOption("s11");
  await display.selectOption("swr");
  await button("Sweep").click();
  await expect(panel).toContainText("SWR 1.97");
  await expect(panel).toContainText("· Y");
  await panel.screenshot({ path: info.outputPath("matching.png") });
  await display.selectOption("polar");
  await expect(panel.getByRole("img", { name: "Polar plot" })).toBeVisible();
  await panel.screenshot({ path: info.outputPath("polar.png") });
  await page.setViewportSize({ width: 360, height: 640 });
  expect(await panel.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
});

test("collect separate directional standards before applying a simulated fixture correction", async ({ page }, info) =>
{
  const { panel, button, calls } = await setup(page);
  await button("Calibration").click();
  await button("Simulate fixture").click();
  await expect(button("OSL1")).toBeDisabled();
  for (const port of [1, 2])
  {
    const group = panel.getByRole("group", { name: "Standards port " + port });
    for (const name of ["Open", "Short", "Load", "Thru"])
    {
      const key = group.getByRole("button", { name });
      await key.click();
      await expect(key).toHaveAttribute("aria-pressed", "true");
    }
  }
  await button("SOLT").click();
  await expect(button("SOLT")).toHaveAttribute("aria-pressed", "true");
  expect(calls.filter(c => c.type === "acquire")).toHaveLength(0);
  await button("Sweep").click();
  await expect(panel).toContainText("162 points");
  await panel.screenshot({ path: info.outputPath("solt.png") });
  await panel.getByLabel("Parameter").selectOption("s11");
  await button("OSL1").click();
  await button("Sweep").click();
  await expect(panel).toContainText("SWR 1.97");
  await panel.screenshot({ path: info.outputPath("osl.png") });
});

test("store and compare data while compensating one RF port without another acquisition", async ({ page }, info) =>
{
  const { panel, button, calls } = await setup(page);
  await button("Sweep").click();
  await button("Trace").click();
  await button("Store data in memory").click();
  await panel.getByLabel("Show trace").selectOption("both");
  const port = panel.getByRole("group", { name: "Extension 1" });
  await port.getByLabel("Delay ns").fill("5");
  await port.getByLabel("Delay ns").press("Enter");
  await port.getByLabel("Loss dB").fill("3");
  await port.getByLabel("Loss dB").press("Enter");
  await port.getByRole("checkbox").click();
  await expect(port.getByRole("checkbox")).toBeChecked();
  await expect.poll(() => calls.filter(c => c.type === "network").at(-1)).toMatchObject({
    control: { extensions: [{ delaySeconds: 5e-9, lossDb: 3, enabled: true }, { enabled: false }] },
  });
  const paths = panel.getByRole("img", { name: "Magnitude" }).locator("path");
  await expect(paths).toHaveCount(2);
  expect(await paths.nth(1).getAttribute("d")).not.toBe(await paths.first().getAttribute("d"));
  await panel.screenshot({ path: info.outputPath("extension.png") });
  await panel.getByLabel("Show trace").selectOption("memory");
  await expect(paths).toHaveCount(1);
  await expect(panel.locator(".network-marker")).toHaveCount(0);
  await panel.getByLabel("Show trace").selectOption("data");
  await panel.getByLabel("Data math").selectOption("ratio");
  await expect(button("Store data in memory")).toBeDisabled();
  await expect(button("Normalize")).toBeDisabled();
  await panel.getByLabel("Data math").selectOption("off");
  await panel.getByLabel("Show trace").selectOption("both");
  await panel.getByLabel("Display").selectOption("bode");
  await expect(panel.getByRole("img", { name: "Phase" }).locator("path")).toHaveCount(2);
  await panel.screenshot({ path: info.outputPath("memory.png") });
  expect(calls.filter(action => action.type === "acquire")).toHaveLength(1);
});

test("band edits stay local and reject overlapping ranges and excess points", async ({ page }) =>
{
  const { panel, button } = await setup(page);
  await button("Bands").click();
  const second = panel.getByRole("group", { name: "Segment 2" });
  const edit = async (label: string, value: string) => {
    const field = second.getByLabel(label);
    await field.fill(value);
    await field.press("Enter");
  };
  await edit("Start Hz", "2000000");
  await expect(button("Apply bands")).toBeDisabled();
  await expect(panel.getByRole("alert")).toContainText("separate bands");
  await edit("Start Hz", "2000001");
  await edit("Points", "1521");
  await expect(button("Apply bands")).toBeDisabled();
  await edit("Points", "1520");
  await expect(button("Apply bands")).toBeEnabled();
  await button("Stimulus").click();
  await button("Bands").click();
  await expect(second.getByLabel("Points")).toHaveValue("81");
});
