import { expect, test } from "@playwright/test";
import type { PreferenceAction } from "../src/instruments/preferenceTypes";

const url = "/tests/fixtures/panel-controls.html";

test("the restored dial saves a rapid adjustment and reloads the last value", async ({ page }) =>
{
  let frequencyHz = 1500;
  let revision = 0;
  await page.exposeFunction("settings", async (action: PreferenceAction<"impedance">) =>
  {
    if (action.type === "save")
    {
      await new Promise(resolve => setTimeout(resolve, 75));
      if (action.revision !== revision || action.profile.settings.mode !== "impedance") { throw new Error("Bad save"); }
      frequencyHz = action.profile.settings.frequencyHz;
      revision++;
    }
    return { version: 1, revision, slot: 1, profile: { device: "impedance", settings: { mode: "impedance", frequencyHz } } };
  });
  await page.addInitScript(() =>
  {
    const client = window as Window & { settings?: (action: PreferenceAction<"impedance">) => Promise<unknown> };
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: {
      invoke: (cmd: string, args: { action: PreferenceAction<"impedance"> }) =>
      {
        if (cmd !== "instrument_preferences") { throw new Error(cmd); }
        return client.settings?.(args.action);
      },
    } });
  });
  await page.goto(url + "?restore");
  const dial = page.getByRole("slider");
  await expect(dial).toHaveAttribute("aria-valuenow", "1500");
  await dial.press("ArrowUp");
  await dial.press("ArrowUp");
  await dial.press("ArrowUp");
  await expect.poll(() => revision).toBe(3);
  await page.reload();
  await expect(dial).toHaveAttribute("aria-valuenow", "1800");
});

for (const scale of [1, 1.25, 1.5, 2])
{
  test("focus and content fit the resized panel at scale " + scale, async ({ browser }, info) =>
  {
    const page = await browser.newPage({ deviceScaleFactor: scale, viewport: { width: Math.round(600 / scale), height: 680 } });
    await page.goto(url);
    await expect(page.getByRole("slider")).toBeVisible();
    await page.keyboard.press("Tab");
    await page.keyboard.press("Tab");
    await expect(page.getByRole("slider")).toBeFocused();
    const overflow = () => page.evaluate(() => Array.from(document.querySelectorAll("article, article *"))
      .filter(el => el.clientWidth && el.scrollWidth > el.clientWidth + 1 && !el.classList.contains("vi-sr"))
      .map(el => el.tagName + "." + el.className));
    expect(await overflow()).toEqual([]);
    await page.screenshot({ path: info.outputPath("controls-" + scale + ".png") });
    await page.setViewportSize({ width: 280, height: 520 });
    await page.getByRole("button", { name: "COM Ground" }).click();
    await page.getByRole("button", { name: "Fault" }).click();
    expect(await overflow()).toEqual([]);
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(280);
    await page.close();
  });
}

test("direct SI entry keeps units, range limits and errors explicit", async ({ page }) =>
{
  await page.goto(url);
  const input = page.getByRole("textbox", { name: "Frequency" });
  const dial = page.getByRole("slider");
  for (const [typed, expected] of [["1.25 kHz", "1250"], ["1e-3", "0.001"], ["125mHz", "0.125"], ["10k", "10000"]])
  {
    await input.fill(typed);
    await input.press("Enter");
    await expect(dial).toHaveAttribute("aria-valuenow", expected);
  }
  for (const typed of ["NaN", "1e999", "1 MHz", "100 V", "-3 Hz", "1 µHz", ""])
  {
    await input.fill(typed);
    await input.press("Enter");
    await expect(page.getByRole("alert")).toBeVisible();
    await expect(dial).toHaveAttribute("aria-valuenow", "10000");
    await input.press("Escape");
    await expect(input).toHaveValue("10 kHz");
  }
  await input.fill("120 Hz");
  await input.press("Tab");
  await expect(dial).toBeFocused();
  await expect(dial).toHaveAttribute("aria-valuenow", "120");
  await dial.press("ArrowUp");
  await expect(input).toHaveValue("220 Hz");
  await dial.press("Space");
  await dial.press("ArrowLeft");
  await expect(input).toHaveValue("219 Hz");
  await dial.press("PageUp");
  await expect(input).toHaveValue("319 Hz");
  await dial.press("End");
  await dial.press("ArrowRight");
  await expect(input).toHaveValue("100 kHz");
  await dial.press("Home");
  await dial.press("ArrowDown");
  await expect(input).toHaveValue("1 mHz");
});

test("rotary drag and focused wheel use the selected step", async ({ page }) =>
{
  await page.goto(url);
  const dial = page.getByRole("slider");
  await dial.hover();
  await page.mouse.wheel(0, -80);
  await expect(dial).toHaveAttribute("aria-valuenow", "1000");
  const box = await dial.boundingBox();
  if (!box) { throw new Error("Missing knob"); }
  await page.mouse.move(box.x + 30, box.y + 30);
  await page.mouse.down();
  await page.mouse.move(box.x + 30, box.y - 30, { steps: 4 });
  await page.mouse.up();
  await expect(dial).toHaveAttribute("aria-valuenow", "2000");
  await dial.click();
  await dial.hover();
  await page.mouse.wheel(0, 80);
  await expect(dial).toHaveAttribute("aria-valuenow", "1999");
});

test("touch drag and tap control the dial", async ({ browser }) =>
{
  const page = await browser.newPage({ hasTouch: true });
  await page.goto(url);
  const dial = page.getByRole("slider");
  await dial.tap();
  await expect(page.getByText(/Fine ·/)).toBeVisible();
  const box = await dial.boundingBox();
  if (!box) { throw new Error("Missing knob"); }
  const client = await page.context().newCDPSession(page);
  const x = box.x + 30;
  const y = box.y + 30;
  await client.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ x, y }] });
  await client.send("Input.dispatchTouchEvent", { type: "touchMove", touchPoints: [{ x, y: y - 61 }] });
  await client.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
  await expect(dial).toHaveAttribute("aria-valuenow", "1010");
  await page.close();
});

test("panel keys and lead states work with a keyboard and without relying on color", async ({ page }) =>
{
  await page.goto(url);
  const hold = page.getByRole("button", { name: "Hold" });
  const status = page.locator("header [role=status]");
  await expect(status).toHaveText("live");
  await expect(page.getByText("CH 1 · Frequency")).toBeVisible();
  await hold.press("Space");
  await expect(status).toHaveText("held");
  await expect(hold).toHaveAttribute("aria-pressed", "true");
  await expect(page.getByRole("textbox")).toBeDisabled();
  await expect(page.getByRole("button", { name: "Stop" })).toBeDisabled();
  await hold.press("Enter");
  await page.getByRole("button", { name: "Stop" }).click();
  await expect(status).toHaveText("stopped");
  await page.getByRole("button", { name: "Run" }).click();
  await page.getByRole("button", { name: "HI Node 1" }).press("Space");
  await expect(status).toHaveText("disconnected");
  await page.getByRole("button", { name: "HI Disconnected" }).press("Enter");
  await expect(status).toHaveText("live");
  await page.getByRole("button", { name: "Fault" }).press("Space");
  await expect(status).toContainText("No excitation");
  await expect(page.locator("output")).toHaveText("—");
});
