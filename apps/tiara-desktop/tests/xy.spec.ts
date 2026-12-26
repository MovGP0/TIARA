import { readFile } from "node:fs/promises";
import { expect, test, type Page } from "@playwright/test";
import { bench } from "./fixtures/bench";
import type { XY, XYSettings } from "../src/instruments/xyTypes";

const defaults: XYSettings = {
  axis: "signal", mode: "momentary", sampleRateHz: 1e6, window: 16,
  xPerDiv: 1, yPerDiv: 1, xOffset: 0, yOffset: 0, cursors: { enabled: false, xDiv: [-1, 1], yDiv: [-1, 1] },
};

async function launchRecorder(page: Page, settings = defaults)
{
  let recorder: XY;
  const { launch, calls, saved } = await bench<"xy">(page, { xy: settings }, (action, status) =>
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
  return { panel, button, calls, saved };
}

test("record synchronized XY data, fit, inspect with cursors, export and reconnect by time", async ({ page }, testInfo) =>
{
  const { panel, button, calls, saved } = await launchRecorder(page);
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

test("linked XY dials move as a pair and selected polar crossings follow scaled voltages", async ({ page }, testInfo) =>
{
  await page.setViewportSize({ width: 1440, height: 1100 });
  const { panel, button, saved } = await launchRecorder(page, {
    ...defaults, xPerDiv: 0.25, yPerDiv: 0.5, xOffset: 0.125, yOffset: -0.25,
    cursors: { enabled: true, xDiv: [3, -3], yDiv: [1, -3] },
  });
  const turn = (name: string, key: string) => panel.getByRole("slider", { name, exact: true }).press(key);
  const input = (name: string) => panel.getByRole("textbox", { name, exact: true });
  const polar = (name: string) => panel.getByLabel(name + " polar");
  await button("ABX").click();
  await button("ABY").click();
  for (let i = 0; i < 2; i++)
  {
    await turn("X A", "ArrowRight");
    await turn("Y B", "ArrowUp");
  }
  await expect(input("X B")).toHaveValue("-750 mV");
  await expect(input("Y A")).toHaveValue("1 V");
  await expect(panel).toContainText("ΔX -1.5 V · ΔY -2 V");
  await panel.screenshot({ path: testInfo.outputPath("linked.png") });
  await button("AB").click();
  await expect(polar("AB")).toHaveText("AB 1.25 V ∠ -53.13°");
  await expect(polar("BA")).toHaveCount(0);
  for (const name of ["AA", "BB", "BA"]) { await button(name).click(); }
  await expect(polar("AA")).toHaveText("AA 1.25 V ∠ 53.13°");
  await expect(polar("BA")).toHaveText("BA 1.25 V ∠ 126.87°");
  await expect(polar("BB")).toHaveText("BB 1.25 V ∠ -126.87°");
  await panel.screenshot({ path: testInfo.outputPath("polar.png") });
  await button("AB").click();
  await expect(polar("AB")).toHaveCount(0);
  await expect(polar("BA")).toBeVisible();
  await turn("X B", "End");
  await turn("Y A", "Home");
  await expect.poll(() => saved.get("xy")?.settings.cursors).toEqual({ enabled: true, xDiv: [5, -1], yDiv: [0, -4] });
  await expect(panel).toContainText("ΔX -1.5 V · ΔY -2 V");
  await button("ABX").click();
  await button("ABY").click();
  for (const name of ["X A", "Y A"])
  {
    await input(name).fill("0");
    await input(name).press("Enter");
  }
  await expect(polar("AA")).toHaveText("AA 0 V ∠ —");
  await button("Cursors").click();
  await expect(polar("AA")).toHaveCount(0);
  await button("Cursors").click();
  await button("ABX").click();
  await panel.getByLabel("Horizontal").selectOption("time");
  await expect(button("ABX")).toHaveCount(0);
  await expect(polar("AA")).toHaveCount(0);
  await turn("X A", "End");
  await expect(input("X B")).toHaveValue("192 µs");
  await panel.getByLabel("Horizontal").selectOption("signal");
  await expect(button("ABX")).toHaveAttribute("aria-pressed", "true");
  await expect(polar("AA")).toHaveText("AA 5 V ∠ 0°");
  await page.setViewportSize({ width: 360, height: 640 });
  expect(await panel.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
});

test("Lissajous guide compares manual peaks with intercepts only for matching frequencies", async ({ page }, testInfo) =>
{
  await page.setViewportSize({ width: 1440, height: 1280 });
  const { panel, button } = await launchRecorder(page, {
    ...defaults, xPerDiv: 0.25, yPerDiv: 0.625,
    cursors: { enabled: true, xDiv: [0, 4], yDiv: [3.2, 3.2] },
  });
  await button("Lissajous").click();
  const guide = panel.getByRole("region", { name: "Lissajous guide" });
  const phase = guide.getByLabel("Possible phase differences");
  const ratio = guide.getByLabel("Frequency ratio Y:X");
  await expect(guide.getByRole("img")).toHaveCount(8);
  await expect(phase).toHaveText("|Y A / Y B| = 1 · ±90°");
  await panel.screenshot({ path: testInfo.outputPath("lissajous.png") });
  await ratio.selectOption("3:2");
  await expect(guide.getByRole("img", { name: "3:2 at 45°" })).toBeVisible();
  await expect(guide).toContainText("phase difference changes with time");
  await expect(phase).toHaveCount(0);
  await ratio.selectOption("1:1");
  const enter = async (name: string, value: string) =>
  {
    const field = panel.getByRole("textbox", { name, exact: true });
    await field.fill(value);
    await field.press("Enter");
  };
  await enter("Y A", "-1");
  await expect(phase).toContainText("Rising tilt 30° · Falling tilt 150°");
  await enter("Y B", "0");
  await expect(guide).toContainText("Both peak amplitudes must be nonzero");
  await expect(phase).toHaveCount(0);
  await button("Cursors").click();
  await expect(guide).toContainText("Turn on Cursors");
  await page.setViewportSize({ width: 360, height: 640 });
  expect(await panel.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
  await panel.getByLabel("Horizontal").selectOption("time");
  await expect(guide).toHaveCount(0);
  await expect(button("Lissajous")).toHaveCount(0);
});

test("XY keeps its input binding until the axis change is accepted", async ({ page }) =>
{
  const { panel, calls, saved, button } = await launchRecorder(page);
  const x = panel.getByLabel("CH1 x input");
  const horizontal = panel.getByLabel("Horizontal");
  await page.evaluate(() =>
  {
    const host = window as unknown as { instrument: (action: { type: string }) => Promise<unknown> };
    const send = host.instrument;
    let reject = true;
    host.instrument = async action =>
    {
      if (action.type === "xy")
      {
        if (reject) { reject = false; throw new Error("Axis unavailable"); }
        await new Promise<void>(resolve =>
        {
          window.addEventListener("release-axis", () => resolve(), { once: true });
          document.body.dataset.axisPending = "true";
        });
      }
      return send(action);
    };
  });
  await horizontal.selectOption("time");
  await expect(panel.getByRole("alert")).toContainText("Axis unavailable");
  await expect(horizontal).toHaveValue("signal");
  await expect(x).toBeVisible();
  const updates = () => calls.filter(c => c.type === "update").map(c => c.channels.map(ch => ch.number));
  const before = updates();
  await horizontal.selectOption("time");
  await expect(horizontal).toHaveValue("time");
  await expect(page.locator("body")).toHaveAttribute("data-axis-pending", "true");
  await expect(x).toBeVisible();
  expect(updates()).toEqual(before);
  await page.evaluate(() => window.dispatchEvent(new Event("release-axis")));
  await expect.poll(updates).toEqual([...before, [2]]);
  await expect(x).toHaveCount(0);
  await expect.poll(() => saved.get("xy")?.settings.axis).toBe("time");
  await expect(button("Record")).toBeEnabled();
});
