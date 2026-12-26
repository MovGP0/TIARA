import { readFile } from "node:fs/promises";
import { expect, test } from "@playwright/test";
import { placedLoad, reading } from "./fixtures/load";

test("placed load Roll data and time selectors preserve undefined resistance and gaps in CSV", async ({ page }, info) =>
{
  const { host, panel, button, field, menu, edit, input } = await placedLoad(page, info);
  await button("Waveform").press("Enter");
  await expect(menu("Display mode")).toBeDisabled();
  await expect(button("Capture CSV")).toBeDisabled();
  await menu("Waveform data").selectOption("power");
  await edit("Time range", "7 s");
  await expect(field("Time range")).toHaveAttribute("aria-invalid", "true");
  await edit("Time range", "10 s");
  await input(true);
  await expect.poll(() => host.waveform?.seconds).toBe(10);
  host.waveform!.samples = [
    { atPs: 0, volts: 5, amperes: 0, gap: false },
    { atPs: 1e12, volts: 5, amperes: 1, gap: false },
    { atPs: 9e12, volts: 4, amperes: 2, gap: true },
  ];
  await expect(panel.getByRole("img", { name: "Load power over 10 s" })).toBeVisible();
  await menu("Waveform data").selectOption("resistance");
  await expect(panel.getByRole("img", { name: "Load resistance over 10 s" }).locator("path")).toHaveAttribute("d", /^M[^L]* M/);
  await expect(panel.getByRole("img", { name: "Load resistance over 10 s" }).locator("circle")).toHaveCount(2);
  const pending = page.waitForEvent("download");
  await button("Capture CSV").click();
  const csv = await pending;
  expect(csv.suggestedFilename()).toBe("load-waveform.csv");
  expect((await readFile(await csv.path(), "utf8")).trim().split("\n")).toEqual([
    "time_ps,time_s,volts,amperes,watts,ohms,gap",
    "0,0,5,0,0,,0", "1000000000000,1,5,1,5,5,0", "9000000000000,9,4,2,8,2,1",
  ]);
  await button("Waveform").click();
  await expect(panel.locator(".load-wave-display")).toHaveCount(0);
  await expect(button("Input")).toHaveAttribute("aria-pressed", "true");
});

test("placed dynamic load Fast pause leaves numerical readings and the independent CSV log live", async ({ page }, info) =>
{
  const { host, panel, calls, button, menu, edit, input, capture } = await placedLoad(page, info);
  await button("Dynamic").press("Enter");
  await edit("Slew rate", "2 kA/s");
  await input(true);
  await button("Waveform").press("Enter");
  await menu("Display mode").selectOption("fast");
  await expect(menu("Waveform data").locator("option")).toHaveCount(2);
  await menu("Time range").selectOption({ label: "2 ms" });
  await expect.poll(() => host.waveform?.seconds).toBe(0.002);
  await menu("Time range").selectOption({ label: "5 ms" });
  await expect.poll(() => host.waveform?.seconds).toBe(0.005);
  // 1 A ↔ 2 A at 2 kA/s, 1 ms per level, sampled every 100 µs.
  host.waveform!.samples = Array.from({ length: 51 }, (_, i) =>
  {
    const n = i + 6;
    const phase = n % 20;
    const amperes = phase >= 10 ? Math.min(2, 1 + (phase - 10) / 5) : Math.max(1, 2 - phase / 5);
    return { atPs: n * 100_000_000, volts: 5, amperes, gap: false };
  });
  host.program = { state: "running", step: null, level: "a", cycle: 3, value: 2 };
  host.readings = [reading("cc", 5, 2)];
  const trace = panel.getByRole("img", { name: "Load current over 5 ms" }).locator("path");
  await expect(trace).toBeVisible();
  await expect(panel).toContainText("51 points");
  await button("Pause display").click();
  await expect(button("Resume display")).toBeVisible();
  const path = await trace.getAttribute("d");
  await capture("waveform");
  await button("Log data").click();
  host.readings = [reading("cc", 5, 1)];
  await expect(panel.locator(".power-monitor")).toContainText("CC5 V1 A");
  await expect(trace).toHaveAttribute("d", path!);
  await button("Stop log").click();
  const pending = page.waitForEvent("download");
  await button("CSV").click();
  const log = await pending;
  expect(await readFile(await log.path(), "utf8")).toContain(",1,1,A");
  await button("Resume display").press("Enter");
  await expect(button("Pause display")).toBeVisible();
  expect(calls.filter(action => action.type === "load" && action.instance === "8" &&
    typeof action.control === "object" && "display" in action.control)).toHaveLength(6);
  await page.setViewportSize({ width: 360, height: 640 });
  expect(await panel.locator(".load-waveform").evaluate(node => node.scrollWidth <= node.clientWidth)).toBe(true);
});
