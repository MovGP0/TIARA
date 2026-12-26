import { expect, test } from "@playwright/test";
import { restoreOutput } from "../src/instruments/powerTypes";
import { idle, placed } from "./fixtures/supply";

test("placed DP832 delayer previews switching intervals, locks execution and reports an early stop", async ({ page }, info) =>
{
  const { host, panel, monitor, calls, saved, button } = await placed(page, (device, action) =>
  {
    if (action === "reset" || !("delayer" in action)) { return; }
    const { channel, enabled } = action.delayer;
    device.delayers = [idle(), idle(), idle()];
    device.delayers[channel - 1] = { ...idle(), enabled, group: 0, cycle: 1 };
  });
  const field = (name: string) => panel.getByRole("spinbutton", { name, exact: true });
  const select = (name: string) => panel.getByRole("combobox", { name, exact: true });
  await button("Delayer").press("Enter");
  await field("Groups").fill("3");
  await field("Cycles").fill("2");
  await button("Off → On").click();
  await field("Group 1 delay").fill("2");
  await select("End state").selectOption("off");
  await select("Stop condition").selectOption("current-above");
  await field("Stop value (A)").fill("0.8");
  const path = panel.getByRole("img", { name: "Delayer output state versus time" }).locator("path");
  await expect(path).toHaveAttribute("d", "M0 84H100 V12H300 V84H400");
  await button("Apply delay").click();
  await expect.poll(() => saved.get("supply")?.settings.delays?.[0]).toEqual({
    groups: [{ enabled: false, seconds: 1 }, { enabled: true, seconds: 2 }, { enabled: false, seconds: 1 }],
    cycles: 2, end: "off", condition: { quantity: "current", comparison: "above", value: 0.8 },
  });
  await button("Enable delayer").press("Enter");
  await expect(field("Groups")).toBeDisabled();
  await expect(panel).toContainText("Cycle 1 · Group 0");
  expect(host.enabled[0]).toBe(false);
  host.enabled[0] = true;
  host.delayers![0] = { ...idle(), enabled: true, group: 1, cycle: 1, nextPs: 3e12 };
  await expect(panel).toContainText("Cycle 1 · Group 1");
  await expect(monitor).toContainText("500 mA");
  expect(restoreOutput(host, 0)).toBe(false);
  await page.mouse.move(0, 0);
  await panel.screenshot({ path: info.outputPath("delay.png") });
  await button("Timer").click();
  await button("Apply program").click();
  await expect(button("Enable timer")).toBeDisabled();
  await button("Delayer").click();
  host.delayers![0] = { ...idle(), stop: "condition", cycle: 1, group: 1 };
  host.enabled[0] = false;
  await expect(panel).toContainText("Stopped early");
  await expect(field("Cycles")).toBeEnabled();
  expect(calls.some(a => a.type === "supply" && a.instance === "1" && typeof a.control === "object" &&
    "delayer" in a.control && a.control.delayer.channel === 1 && a.control.delayer.enabled)).toBe(true);
});

test("placed delayer edits 2048 groups and rejects invalid durations and thresholds", async ({ page }) =>
{
  const { host, button, panel, select } = await placed(page, (device, action) =>
  {
    if (action === "reset" || !("delayer" in action)) { return; }
    const { channel, enabled } = action.delayer;
    device.delayers = [idle(), idle(), idle()];
    device.delayers[channel - 1] = { ...idle(), enabled, stop: enabled ? null : "interrupted" };
  });
  await select(3);
  await button("Delayer").click();
  const field = (name: string) => panel.getByRole("spinbutton", { name, exact: true });
  const choice = (name: string) => panel.getByRole("combobox", { name, exact: true });
  await field("Groups").fill("2049");
  await expect(panel.getByRole("alert")).toContainText("2048");
  await field("Groups").fill("2048");
  await button("On → Off").click();
  await choice("Delay page").selectOption({ label: "2046–2047" });
  await expect(choice("Group 2047 output")).toHaveValue("off");
  await choice("Group 2047 output").selectOption("on");
  await field("Group 2047 delay").fill("0");
  await expect(panel.getByRole("alert")).toContainText("2047");
  await field("Group 2047 delay").fill("0.00025");
  await field("Cycles").fill("100000");
  await expect(button("Apply delay")).toBeDisabled();
  await panel.getByRole("checkbox", { name: "Continuous" }).check();
  await choice("End state").selectOption("on");
  await choice("Stop condition").selectOption("power-below");
  await field("Stop value (W)").fill("16");
  await expect(panel.getByRole("alert")).toContainText("15 W");
  await field("Stop value (W)").fill("0.5");
  await button("Apply delay").click();
  await expect(button("Enable delayer")).toBeEnabled();
  expect(host.settings.delays?.[2]?.groups[2047]).toEqual({ enabled: true, seconds: 0.00025 });
  expect(host.settings.delays?.[2]).toMatchObject({ cycles: null, end: "on" });
  await button("Enable delayer").click();
  await button("Stop delayer").click();
  await expect(panel).toContainText("Delayer interrupted");
  await page.setViewportSize({ width: 360, height: 640 });
  expect(await panel.locator(".supply-delay").evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
});
