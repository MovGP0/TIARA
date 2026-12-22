import { readFile } from "node:fs/promises";
import { expect, test } from "@playwright/test";
import { bench } from "./fixtures/bench";
import type { XY, XYSettings } from "../src/instruments/xyTypes";

const defaults: XYSettings = {
  axis: "signal", mode: "momentary", sampleRateHz: 1e6, window: 16,
  xPerDiv: 1, yPerDiv: 1, xOffset: 0, yOffset: 0, cursors: { enabled: false, xDiv: [-1, 1], yDiv: [-1, 1] },
};

test("record synchronized XY data, fit, inspect with cursors, export and reconnect by time", async ({ page }, testInfo) =>
{
  let recorder: XY;
  const { launch, calls, saved } = await bench<"xy">(page, { xy: defaults }, (action, status) =>
  {
    expect(status.mode?.type).toBe("waveform");
    switch (action.type)
    {
      case "addXy":
        recorder = { settings: action.settings as XYSettings, points: [], paused: true };
        status.devices.push({ instance: "1", channels: [], xy: recorder });
        return "1";
      case "update":
        recorder.points = [];
        recorder.paused = true;
        status.devices[0].channels = action.channels.map(c => ({ number: c.number, kind: c.port.type, frequencyHz: null, units: [] }));
        break;
      case "xy":
        if (typeof action.control === "object" && "settings" in action.control)
        {
          recorder.settings = action.control.settings as XYSettings;
        }
        else if (typeof action.control === "object" && "pause" in action.control) { recorder.paused = action.control.pause; }
        else if (action.control === "clear") { recorder.points = []; }
        break;
      case "acquire":
        expect(recorder.paused).toBe(false);
        recorder.points = Array.from({ length: 65 }, (_, i) =>
        {
          const atPs = i * 1e12 / recorder.settings.sampleRateHz;
          const t = i / 32 * Math.PI;
          return { atPs, x: recorder.settings.axis === "time" ? atPs / 1e12 : Math.cos(t), y: 2 * Math.sin(t) };
        });
        break;
      default: throw new Error("Unexpected action " + action.type);
    }
    return null;
  });
  await launch("XYRecorder", "mnXYRecVirtual");
  const panel = page.getByRole("region", { name: "Simulated XY recorder" });
  const button = (name: string) => panel.getByRole("button", { name, exact: true });
  await panel.getByLabel("CH1 x input").selectOption({ label: "R1 · 1" });
  await expect(button("Record")).toBeDisabled();
  await panel.getByLabel("CH2 y input").selectOption({ label: "R2 · 1" });
  await button("Record").press("Space");
  await expect(panel).toContainText("65 points");
  await button("Pause").click();
  await expect(panel.locator("polyline")).toHaveAttribute("points", /^600,400 .*500,200 .*400,400 .*500,600 /);
  await button("Cursors").click();
  await expect(panel).toContainText("ΔX 2 V · ΔY 2 V");
  await button("Fit").click();
  await expect.poll(async () =>
    Number((await panel.locator("polyline").getAttribute("points"))?.split(",")[0])).toBeCloseTo(500 + 4.5 * 100, -1);
  await panel.screenshot({ path: testInfo.outputPath("xy.png") });
  const pending = page.waitForEvent("download");
  await button("Export CSV").click();
  const csv = await pending;
  expect(await readFile(await csv.path(), "utf8")).toContain("time_ps,x_volts,y_volts\n0,1,0\n");
  await button("Clear").click();
  await expect(button("Export CSV")).toBeDisabled();
  await panel.getByLabel("Horizontal").selectOption("time");
  await expect.poll(() => calls.filter(a => a.type === "update").at(-1)?.channels.map(c => c.number)).toEqual([2]);
  await button("Record").click();
  await expect(panel).toContainText("X 64 µs");
  await button("Pause").click();
  await panel.getByLabel("Mode").selectOption("rms");
  await expect(panel.getByLabel("Window (samples)")).toBeVisible();
  await expect.poll(() => saved.get("xy")?.settings).toMatchObject({ axis: "time", mode: "rms" });
  await page.setViewportSize({ width: 360, height: 640 });
  expect(await panel.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
});
