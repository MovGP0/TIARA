import { readFile } from "node:fs/promises";
import { expect, test } from "@playwright/test";
import { placed } from "./fixtures/supply";
import type { RecorderReport } from "../src/instruments/power_supply/SupplyRecorder";

// The Rust tests own settling, timing and statistics. Supply known channel
// snapshots here to verify the placed panel and the exact native commands.
const samples = [5, 5, 8, 8, 5, 5].map((step, index) => ({
  seconds: 2 * (index + 1),
  channels: [10, 20, 50].map((ohms, i) =>
  {
    const volts = i === 1 ? step : 5;
    return { volts, amperes: volts / ohms, watts: volts ** 2 / ohms };
  }),
}));
const blank = (): RecorderReport => ({ running: false, periodSeconds: 1, stop: null, samples: [], analysis: null });

test("placed DP832 captures three outputs at a locked period and analyzes the selected power window", async ({ page }, info) =>
{
  const { host, panel, button, calls } = await placed(page, (device, action) =>
  {
    if (typeof action !== "object" || !("recorder" in action)) { return; }
    const c = action.recorder;
    if (c === "clear") { device.recorder = blank(); }
    else if (c === "stop") { device.recorder = { ...device.recorder!, running: false, stop: "manual" }; }
    else if ("start" in c) { device.recorder = { ...blank(), running: true, periodSeconds: c.start }; }
    else
    {
      expect(c.analyze).toEqual({ channel: 2, quantity: "power", startSeconds: 4, endSeconds: 10 });
      const minimum = 5 ** 2 / 20;
      const maximum = 8 ** 2 / 20;
      const range = maximum - minimum;
      device.recorder!.analysis = { ...c.analyze, count: 4, minimum, maximum, range,
        mean: (minimum + maximum) / 2, variance: (range / 2) ** 2 };
    }
  });
  const number = (name: string) => panel.getByRole("spinbutton", { name, exact: true });
  const period = number("Period (s)");
  const menu = (name: string) => panel.getByRole("combobox", { name, exact: true });
  await button("Recorder").press("Enter");
  await expect(period).toHaveValue("1");
  for (const invalid of ["0", "100000", "1.5"])
  {
    await period.fill(invalid);
    await expect(button("Start recorder")).toBeDisabled();
  }
  await period.fill("99999");
  await expect(button("Start recorder")).toBeEnabled();
  await period.fill("2");
  await button("All on").click();
  await button("Start recorder").press("Enter");
  await expect(period).toBeDisabled();
  await expect(button("Clear record")).toBeDisabled();
  await expect(button("Export record")).toBeDisabled();
  expect(host.recorder?.periodSeconds).toBe(2);
  // One UI refresh can deliver several groups. Repeated polls must not
  // duplicate data in the graph or exported table.
  host.recorder!.samples = samples.slice(0, 2);
  await expect(panel).toContainText("2 / 2048 samples · 4 s");
  host.recorder!.samples = samples;
  await expect(panel).toContainText("6 / 2048 samples · 12 s");
  await button("Stop recorder").click();
  await expect(button("Analyze")).toBeEnabled();
  await menu("Channel").selectOption("2");
  await menu("Quantity").selectOption("power");
  await number("Start (s)").fill("3");
  await number("End (s)").fill("3");
  await expect(button("Analyze")).toBeDisabled();
  await number("Start (s)").fill("4");
  await number("End (s)").fill("10");
  await button("Analyze").press("Enter");
  await expect(panel).toContainText("Mean 2.225 W");
  await expect(panel).toContainText("Variance 0.950625 W²");
  await expect(panel).toContainText("Range 1.95 W");
  await expect(panel.getByRole("img", { name: "CH2 Power versus elapsed time" })).toBeVisible();
  await panel.getByRole("slider", { name: "Current sample" }).press("ArrowRight");
  await expect(panel).toContainText("6 s · 3.2 W");
  await page.mouse.move(0, 0);
  await panel.screenshot({ path: info.outputPath("recorder.png") });
  await button("Table").click();
  const table = panel.getByRole("table", { name: "Recorded samples" });
  await expect(table.getByRole("row")).toHaveCount(5);
  await expect(table.locator('[aria-current="true"] td')).toHaveText(["2", "6", "3.2"]);
  await page.mouse.move(0, 0);
  await panel.screenshot({ path: info.outputPath("recorder-table.png") });
  await menu("Quantity").selectOption("current");
  await expect(panel).not.toContainText("Variance");
  await expect(table.locator('[aria-current="true"] td')).toHaveText(["2", "6", "0.4"]);
  await menu("Channel").selectOption("3");
  await expect(table.locator('[aria-current="true"] td')).toHaveText(["2", "6", "0.1"]);
  const pending = page.waitForEvent("download");
  await button("Export record").click();
  const csv = await pending;
  expect(csv.suggestedFilename()).toBe("supply-record.csv");
  const rows = (await readFile(await csv.path(), "utf8")).trim().split("\n");
  expect(rows).toHaveLength(19);
  expect(rows[0]).toBe("elapsed_s,channel,volts,amperes,watts");
  expect(rows[8]).toBe("6,2,8,0.4,3.2");
  expect(rows.at(-1)).toBe("12,3,5,0.1,0.5");
  await page.setViewportSize({ width: 360, height: 640 });
  await expect.poll(() => panel.locator(".supply-recorder").evaluate(node => node.scrollWidth - node.clientWidth))
    .toBeLessThanOrEqual(1);
  await button("Clear record").click();
  await expect(period).toBeEnabled();
  await expect(table).toHaveCount(0);
  expect(calls.filter(a => a.type === "supply" && a.instance === "1" &&
    typeof a.control === "object" && "recorder" in a.control)).toHaveLength(4);
});

test("placed recorder polls with outputs off and shows when no further clock interval fits", async ({ page }) =>
{
  const { panel, button, calls, host } = await placed(page, (device, action) =>
  {
    if (typeof action === "object" && "recorder" in action)
    {
      device.recorder = { ...blank(), running: true };
    }
  });
  await button("Recorder").click();
  await button("Start recorder").click();
  await expect(button("Stop recorder")).toBeVisible();
  await expect.poll(() => calls.filter(c => c.type === "acquire" && c.instance === "1").length).toBeGreaterThan(1);
  host.recorder = { ...blank(), stop: "clockLimit" };
  await expect(panel).toContainText("The next sample exceeds the simulation clock");
  expect(host.enabled).toEqual([false, false, false]);
});
