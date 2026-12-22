import { expect, test } from "@playwright/test";
import { bench } from "./fixtures/bench";
import type { RFSource, RFSettings } from "../src/instruments/rfTypes";

const rf: RFSettings = {
  frequencyHz: 1e6, levelDbm: -10, modulation: "am", modulationEnabled: false, modulationHz: 10000,
  depthPercent: 50, deviationHz: 5000, phaseDegrees: 90, sweep: false, stopHz: 2e6, sweepSeconds: 0.01,
};

test("carrier calibration, independent RF and modulation, sweep and circuit ownership", async ({ page }, testInfo) =>
{
  let source: RFSource;
  const { calls, launch, saved } = await bench<"rf">(page, { rf }, (action, status) =>
  {
    expect(status.mode?.type).toBe("waveform");
    switch (action.type)
    {
      case "addRf":
      {
        const settings = action.settings as RFSettings;
        source = { settings, enabled: false, frequencyHz: settings.frequencyHz };
        status.devices.push({ instance: "1", channels: [], rf: source });
        return "1";
      }
      case "update":
        source.enabled = false;
        status.devices[0].channels = action.channels.map(c => ({ number: c.number, kind: c.port.type, frequencyHz: null, units: [] }));
        break;
      case "rf":
        if (typeof action.control === "object")
        {
          if ("settings" in action.control) { source.settings = action.control.settings as RFSettings; }
          else if ("output" in action.control) { source.enabled = action.control.output; }
        }
        else if (action.control === "reset") { source.enabled = false; }
        source.frequencyHz = action.control === "sync" ? null : source.settings.frequencyHz;
        break;
      default: throw new Error("Unexpected action " + action.type);
    }
    return null;
  });
  await launch("draft-rf");
  const panel = page.getByRole("region", { name: "Simulated RF signal generator" });
  const button = (name: string) => panel.getByRole("button", { name, exact: true });
  const set = async (name: string, value: string) =>
  {
    const field = panel.getByRole("textbox", { name });
    await field.fill(value);
    await field.press("Enter");
  };
  await expect(button("RF output")).toBeDisabled();
  await panel.getByRole("combobox", { name: "RF out" }).selectOption({ label: "R1 · 1" });
  await set("Carrier", "1.25 MHz");
  await set("Level (dBm)", "10");
  await expect(panel).toContainText("10 dBm · 707.107 mV RMS");
  await button("FM").click();
  await button("Modulation").click();
  await expect(panel).toContainText("RF off · FM");
  await button("RF output").press("Space");
  await expect(panel).toContainText("RF on · FM");
  await button("Sweep").click();
  await set("Sweep time", "5 ms");
  await button("Restart").click();
  await expect.poll(() => calls.some(a => a.type === "rf" && a.control === "sync")).toBe(true);
  await expect(panel.locator("output")).toHaveText("Frequency unavailable");
  await expect.poll(() => saved.get("rf")?.settings).toMatchObject({ frequencyHz: 1.25e6, sweepSeconds: 0.005 });
  await page.screenshot({ path: testInfo.outputPath("rf.png") });
  await panel.getByRole("combobox", { name: "RF out" }).selectOption("");
  await expect(panel).toContainText("RF off");
  await button("Close RF signal generator").click();
  await launch("draft-rf");
  await expect(panel).toContainText("1.25 MHz");
  await expect(button("RF output")).toBeDisabled();
  await page.setViewportSize({ width: 360, height: 640 });
  expect(await panel.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
  await page.getByRole("tab", { name: "Other" }).press("Enter");
  await expect(panel).toHaveCount(0);
});
