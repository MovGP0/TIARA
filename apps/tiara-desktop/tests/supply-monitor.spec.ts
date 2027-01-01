import { expect, test } from "@playwright/test";
import { placed } from "./fixtures/supply";
import type { MonitorStatus } from "../src/instruments/power_supply/SupplyMonitor";

const idle = (): MonitorStatus => ({ reading: null, outputOff: false, warning: false, beeper: false });

test("placed DP832 edits mixed monitor comparisons and preserves per-channel limits", async ({ page }, info) =>
{
  await page.setViewportSize({ width: 1440, height: 1280 });
  const { host, panel, button, field, select, edit } = await placed(page);
  const menu = (name: string) => panel.getByRole("combobox", { name, exact: true });
  const check = (name: string) => panel.getByRole("checkbox", { name, exact: true });
  await button("Monitor").click();
  await expect(field("Voltage threshold")).toHaveValue("15 V");
  await edit("Voltage threshold", "4 V");
  await menu("Current comparison").selectOption("above");
  await edit("Current threshold", "300 mA");
  await menu("Power comparison").selectOption("below");
  await edit("Power threshold", "3 W");
  await menu("After current").selectOption("or");
  await expect(panel).toContainText("(Voltage > 4 V AND Current > 300 mA) OR Power < 3 W");
  await menu("After current").selectOption("and");
  await check("Output off").click();
  await expect(panel.locator(".power-monitor").getByRole("button").first()).toHaveAttribute("aria-pressed", "true");
  await check("Beeper").click();
  await button("Monitor on").click();
  await expect(field("Voltage threshold")).toBeDisabled();
  await expect.poll(() => host.settings.monitors?.[0]).toMatchObject({
    enabled: true, voltage: { value: 4, comparison: "above" }, current: { value: 0.3, comparison: "above" },
    power: { value: 3, comparison: "below" }, afterVoltage: "and", afterCurrent: "and",
    response: { warning: true, beeper: false, outputOff: false },
  });
  await button("Out 1").click();
  await expect.poll(() => host.enabled[0]).toBe(true);
  host.monitors = [{ ...idle(), warning: true, reading: host.readings[0] }, idle(), idle()];
  await expect(panel.getByRole("alert")).toContainText("CH1 monitor · Warning");
  await expect(panel.getByRole("alert")).toContainText("5 V · 500 mA · 2.5 W");
  await page.mouse.move(0, 0);
  await panel.screenshot({ path: info.outputPath("conditions.png") });
  await select(3);
  await button("Monitor").click();
  await expect(field("Voltage threshold")).toHaveValue("2.5 V");
  await expect(panel.getByRole("alert")).toContainText("CH1 monitor");
  await edit("Voltage threshold", "5.01 V");
  await expect(field("Voltage threshold")).toHaveAttribute("aria-invalid", "true");
  await edit("Voltage threshold", "5 V");
  await menu("Voltage comparison").selectOption("off");
  await expect(button("Monitor on")).toBeDisabled();
  await menu("Power comparison").selectOption("above");
  await edit("Power threshold", "16 W");
  await expect(field("Power threshold")).toHaveAttribute("aria-invalid", "true");
  await edit("Power threshold", "500 mW");
  for (const name of ["Output off", "Warning", "Beeper"]) { await check(name).click(); }
  await expect(button("Monitor on")).toBeDisabled();
  await check("Output off").click();
  await button("Monitor on").click();
  await expect.poll(() => host.settings.monitors?.[2]).toMatchObject({
    enabled: true, voltage: { comparison: "off" }, power: { value: 0.5, comparison: "above" },
    response: { outputOff: true, warning: false, beeper: false },
  });
  await select(1);
  await button("Monitor").click();
  await expect(field("Voltage threshold")).toHaveValue("4 V");
  await expect(field("Voltage threshold")).toBeDisabled();
  await button("Monitor on").click();
  await expect(field("Voltage threshold")).toBeEnabled();
});

test("DP832 monitor beeps only on entry and keeps the measured shutdown reading", async ({ page }) =>
{
  await page.addInitScript(() =>
  {
    const play = OscillatorNode.prototype.start;
    OscillatorNode.prototype.start = function (at)
    {
      const data = document.documentElement.dataset;
      data.monitorBeeps = String(Number(data.monitorBeeps ?? "0") + 1);
      play.call(this, at);
    };
  });
  const { host, panel, button, edit } = await placed(page);
  const beeps = () => page.evaluate(() => Number(document.documentElement.dataset.monitorBeeps ?? "0"));
  await button("Monitor").click();
  await edit("Voltage threshold", "4 V");
  await panel.getByRole("checkbox", { name: "Warning", exact: true }).click();
  await button("Monitor on").click();
  await button("Out 1").click();
  await expect.poll(() => host.enabled[0]).toBe(true);
  const shutdown = { reading: host.readings[0], warning: false, outputOff: true, beeper: true };
  host.enabled[0] = false;
  host.monitors = [shutdown, idle(), idle()];
  await expect(panel).toContainText("CH1 monitor · Output off");
  await expect(panel).toContainText("5 V · 500 mA · 2.5 W");
  await expect(button("Out 1")).toHaveAttribute("aria-pressed", "false");
  await expect.poll(beeps).toBe(1);
  await button("Setpoints").click();
  await expect(panel).toContainText("CH1 monitor · Output off");
  expect(await beeps()).toBe(1);
  host.monitors = [idle(), idle(), idle()];
  // The host no longer polls a completely idle power supply. Keep CH2
  // active while replaying the next settled CH1 monitor status.
  await button("Out 2").click();
  await expect(panel).not.toContainText("CH1 monitor · Output off");
  host.monitors = [{ ...shutdown, reading: { ...shutdown.reading, state: "tripped", trip: "ocp" },
    outputOff: false, warning: true }, idle(), idle()];
  await expect(panel.getByRole("alert")).toContainText("CH1 monitor · OCP trip");
  await expect.poll(beeps).toBe(2);
});
