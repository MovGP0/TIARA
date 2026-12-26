import { test, expect, type Page } from "@playwright/test";
import { placedLoad, reading, testSample } from "./fixtures/load";

declare global
{
  interface Window { factoryBeeps: number[] }
}

async function observeSound(page: Page)
{
  await page.addInitScript(() =>
  {
    window.factoryBeeps = [];
    const play = OscillatorNode.prototype.start;
    OscillatorNode.prototype.start = function (at)
    {
      window.factoryBeeps.push(this.frequency.value);
      play.call(this, at);
    };
  });
  return () => page.evaluate(() => window.factoryBeeps);
}

test("placed factory CC checks a live voltage window and prompts once per result", async ({ page }, info) =>
{
  await page.setViewportSize({ width: 1440, height: 1280 });
  const beeps = await observeSound(page);
  const { host, panel, menu, check, edit, input, field, button, capture } = await placedLoad(page, info);
  await menu("Source test").selectOption("factory");
  await menu("Range").selectOption("low");
  await edit("Working current", "4.1 A");
  await expect(field("Working current")).toHaveAttribute("aria-invalid", "true");
  await edit("Working current", "200 mA");
  await edit("Window minimum", "5.5 V");
  await expect(field("Window minimum")).toHaveAttribute("aria-invalid", "true");
  await edit("Window minimum", "4.9 V");
  await edit("Window maximum", "5.1 V");
  await check("Fail prompt").click();
  await check("Fail sound").click();
  await input(true);
  await expect(menu("Range")).toBeDisabled();
  await expect(menu("Factory mode")).toBeDisabled();
  await expect(field("Working current")).toBeDisabled();
  expect(host.settings).toMatchObject({ mode: "cc", range: "low", test: {
    kind: "factory", value: 0.2, mode: "cc", minimum: 4.9, maximum: 5.1,
    passTip: true, failTip: false, passSound: false, failSound: true,
  } });
  const sample = (reason: "pass" | "below" | "above", volts: number) =>
  {
    host.readings = [reading("cc", volts, 0.2)];
    host.test = testSample({ target: 0.2, reason, measured: volts });
  };
  sample("pass", 5);
  await expect(panel).toContainText("Reading within limits");
  await expect(panel).toContainText("PASS");
  expect(await beeps()).toEqual([]);
  await capture("factory");
  await button("Dismiss").click();
  sample("pass", 5.05);
  await expect(panel).toContainText("5.05 V");
  await expect(button("Dismiss")).toHaveCount(0);
  sample("below", 4.8);
  await expect(panel).toContainText("FAIL");
  await expect.poll(beeps).toEqual([220]);
  await expect(button("Dismiss")).toHaveCount(0);
  sample("below", 4.7);
  await expect(panel).toContainText("4.7 V");
  expect(await beeps()).toEqual([220]);
  sample("above", 5.2);
  await expect.poll(beeps).toEqual([220, 220]);
  await input(false);
});

test("factory CV checks current and reports load protection separately", async ({ page }, info) =>
{
  const beeps = await observeSound(page);
  const { host, panel, menu, check, edit, input, field, button } = await placedLoad(page, info);
  await menu("Source test").selectOption("factory");
  await menu("Factory mode").selectOption("cv");
  await menu("Range").selectOption("low");
  await edit("Working voltage", "16 V");
  await expect(field("Working voltage")).toHaveAttribute("aria-invalid", "true");
  await edit("Working voltage", "5 V");
  await edit("Window minimum", "800 mA");
  await edit("Window maximum", "1.2 A");
  await check("Pass prompt").click();
  await check("Pass sound").click();
  await input(true);
  expect(host.settings).toMatchObject({ mode: "cv", range: "low", test: {
    kind: "factory", value: 5, mode: "cv", minimum: 0.8, maximum: 1.2,
    passTip: false, failTip: true, passSound: true, failSound: false,
  } });
  host.readings = [reading("cv", 5, 1)];
  host.test = testSample({ target: 5, reason: "pass", measured: 1 });
  await expect.poll(beeps).toEqual([880]);
  await expect(button("Dismiss")).toHaveCount(0);
  host.readings = [reading("cv", 5, 1.4)];
  host.test = testSample({ target: 5, reason: "above", measured: 1.4 });
  await expect(panel.getByRole("alert")).toContainText("above maximum");
  expect(await beeps()).toEqual([880]);
  host.test = testSample({ phase: "stopped", target: 5, reason: "protection" });
  host.readings = [{ ...reading("tripped", 5, 1.5), trip: "ocp" }];
  host.enabled[0] = false;
  await expect(panel).toContainText("Load protection tripped");
  await expect(panel).toContainText("OCP trip");
  await expect(button("Input")).toHaveAttribute("aria-pressed", "false");
  await expect(menu("Range")).toBeEnabled();
  expect(await beeps()).toEqual([880]);
});
