import { expect, test } from "@playwright/test";
import { bench } from "./fixtures/bench";
import type { Network, NetworkSettings, NetworkPoint } from "../src/instruments/networkTypes";

const defaults: NetworkSettings = {
  startHz: 1e3, stopHz: 1e6, points: 201, logarithmic: true, referenceOhms: 50,
  parameter: "s21", format: "magnitude", markersHz: [1e4, 1e5],
};

test("two-port sweep uses the measured complex data for Bode, Smith and reference normalization", async ({ page }, testInfo) =>
{
  let analyzer: Network;
  const { launch, calls, saved } = await bench<"network">(page, { network: defaults }, (action, status) =>
  {
    expect(status.mode?.type).toBe("waveform");
    function response(normalize: boolean)
    {
      const { points, startHz, stopHz, markersHz } = analyzer.settings;
      // H = 1 / (1 + j f / fc) with fc = 100 kHz.
      const values = Array.from({ length: points }, (_, i): NetworkPoint =>
      {
        const frequencyHz = startHz * (stopHz / startHz) ** (i / (points - 1));
        const x = normalize ? 0 : frequencyHz / 1e5;
        const real = 1 / (1 + x * x);
        return { frequencyHz, real, imaginary: -x * real, magnitude: Math.sqrt(real),
          db: 10 * Math.log10(real), phaseDegrees: -Math.atan(x) * 180 / Math.PI };
      });
      const nearest = (f: number) => values.reduce((a, b) => Math.abs(a.frequencyHz - f) < Math.abs(b.frequencyHz - f) ? a : b);
      analyzer.trace = { calibrated: normalize, points: values, markers: [nearest(markersHz[0]), nearest(markersHz[1])] };
    }
    switch (action.type)
    {
      case "addNetwork":
        analyzer = { settings: action.settings as NetworkSettings, trace: null };
        status.devices.push({ instance: "1", channels: [], network: analyzer });
        return "1";
      case "update":
        status.devices[0].channels = action.channels.map(c => ({ number: c.number, kind: c.port.type, frequencyHz: null, units: [] }));
        break;
      case "network":
        if (typeof action.control === "object" && "settings" in action.control)
        {
          analyzer.settings = action.control.settings as NetworkSettings;
        }
        else if (action.control === "calibrate") { response(true); }
        else if (action.control === "reset") { analyzer.trace = null; }
        break;
      case "acquire": response(false); break;
      default: throw new Error("Unexpected action " + action.type);
    }
    return null;
  });
  await launch("NetworkAnalyzer", "Virtual1");
  const panel = page.getByRole("region", { name: "Simulated Network analyzer" });
  const button = (name: string) => panel.getByRole("button", { name, exact: true });
  await panel.getByLabel("CH1 port 1").selectOption({ label: "R1 · 1" });
  await expect(button("Sweep")).toBeDisabled();
  await panel.getByLabel("CH2 port 2").selectOption({ label: "R2 · 1" });
  await panel.getByLabel("Parameter").selectOption("transfer");
  await panel.getByLabel("Points").fill("301");
  await panel.getByLabel("Points").press("Enter");
  await panel.getByLabel("Display").selectOption("bode");
  await button("Sweep").press("Space");
  await expect(panel).toContainText("100 kHz · -3.01 dB · -45°");
  await expect(panel.getByRole("img", { name: "Phase" })).toBeVisible();
  await panel.screenshot({ path: testInfo.outputPath("bode.png") });
  await panel.getByLabel("Display").selectOption("smith");
  await expect(panel.getByRole("img", { name: "Smith chart" })).toBeVisible();
  await expect(panel).toContainText("0.5 − j0.5");
  await panel.screenshot({ path: testInfo.outputPath("smith.png") });
  await button("Normalize").click();
  await expect(panel).toContainText("100 kHz · 0 dB · 0°");
  await expect(button("Normalize")).toBeDisabled();
  expect(calls.filter(action => action.type === "acquire")).toHaveLength(1);
  await expect.poll(() => saved.get("network")?.settings).toMatchObject({ parameter: "transfer", format: "smith" });
  await page.setViewportSize({ width: 360, height: 640 });
  expect(await panel.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
  await button("Reset").click();
  await expect(panel.getByRole("img")).toHaveCount(0);
});
