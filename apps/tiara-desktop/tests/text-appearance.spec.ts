import { expect, test, type Page, type Locator } from "@playwright/test";
import { join } from "node:path";
import { mockTauri } from "./fixtures/tauri";
import { emptySnapshot } from "../src/types";
import type { TextInsertionAction } from "../src/insert-text/types";

async function open(page: Page, legacy = false)
{
  await mockTauri(page, ({ empty, legacy }) =>
  {
    const owner = "sheet:[]";
    const state = { ...empty, format: "tsc", access: "edit", interactiveOwner: owner };
    const actions: TextInsertionAction[] = [];
    Object.assign(window, { isTauri: true, textChanges: actions, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { action?: TextInsertionAction; body?: string } = {}) =>
      {
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "analysis_status") { return { sources: [], result: null, canRepeat: false, helpAvailable: false }; }
        if (command === "open_insert_text")
        {
          return { session: "staged", at: { x: 12, y: 8 }, popupAvailable: !legacy, appearance: {
            background: 0xffffff, border: "solid", popup: false, properties: {
              fontFamily: "Arial", fontSize: 10, fontColor: 0x993311, fontStyle: 0, ratios: [75, 50, 75, 50, 30, 50],
            } } };
        }
        if (command === "preview_insert_text")
        {
          return { lines: args.body?.split("\n").map(value => [{ type: "text", value }]), lineHeight: 1,
            exponentSize: 0.7, exponentOverlap: 0.1, indexSize: 0.7, indexOverlap: 0.1, fractionDistance: 0.2, specialOverlap: 0.1 };
        }
        if (command === "change_insert_text" && args.action) { actions.push(args.action); }
        return structuredClone(state);
      },
    } });
  }, { empty: emptySnapshot, legacy });
  await page.goto("/");
  await page.getByRole("button", { name: "Insert Text", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Text", exact: true });
  const memo = dialog.getByLabel("Text body");
  await memo.fill("Output voltage\nMeasure across the load");
  const tool = async (command: string, group?: string) =>
  {
    const item = (name: string) => dialog.locator('[data-command-id="' + name + '"]');
    await item("TTPopUpBtn").click();
    if (group) { await item(group).hover(); }
    return item(command);
  };
  const changes = () => page.evaluate(() => (window as unknown as { textChanges: TextInsertionAction[] }).textChanges);
  return { dialog, memo, tool, changes };
}

async function capture(locator: Locator, name: string)
{
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await locator.screenshot({ path: join(process.env.TIARA_TEXT_SCREENSHOTS, name + ".png") });
  }
}

test("Text tools stage border removal, transparency and popup in one accepted action", async ({ page }) =>
{
  const { dialog, tool, changes } = await open(page);
  await dialog.getByRole("button", { name: "View" }).click();
  await expect(dialog.locator("svg rect")).toHaveAttribute("fill", "rgb(255, 255, 255)");
  await (await tool("NoneMnu", "Border1")).click();
  await expect(dialog.locator("svg rect")).toHaveAttribute("stroke", "none");
  await (await tool("TransparentMnu", "Background1")).click();
  await expect(dialog.locator("svg rect")).toHaveCount(0);
  await (await tool("PopupText")).click();
  await expect(dialog.getByText(/Hover over/)).toBeVisible();
  expect(await changes()).toEqual([]);
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect(await changes()).toMatchObject([{ type: "acceptStyled", body: "Output voltage\nMeasure across the load",
    appearance: { background: null, border: "none", popup: true } }]);
});

test("Settings stages font and ratios but persists only accepted replacement rules across text cancel", async ({ page }) =>
{
  const { dialog, tool, changes } = await open(page);
  await (await tool("Properties1")).click();
  const settings = page.getByRole("dialog", { name: "Settings", exact: true });
  await settings.getByLabel("Exponent relative size").fill("85");
  await settings.getByLabel("Replace 1", { exact: true }).fill("alpha");
  await settings.getByLabel("With 1", { exact: true }).fill("α");
  await settings.getByRole("button", { name: "Cancel" }).click();
  await dialog.getByLabel("Text properties").click();
  await expect(settings.getByLabel("Exponent relative size")).toHaveValue("75");
  await expect(settings.getByLabel("Replace 1", { exact: true })).toHaveValue("");
  await settings.getByLabel("Replace 1", { exact: true }).fill("omega");
  await settings.getByLabel("With 1", { exact: true }).fill("Ω");
  await settings.getByLabel("Index relative size").fill("82");
  await settings.getByRole("button", { name: "Set…" }).click();
  const font = page.getByRole("dialog", { name: "Font", exact: true });
  await font.getByLabel("Font family").fill("Consolas");
  await font.getByLabel("Size (pt)").fill("16");
  await font.getByLabel("Bold").check();
  await capture(font, "text-font");
  await font.getByRole("button", { name: "OK", exact: true }).click();
  await expect(settings.getByText(/Consolas/)).toBeVisible();
  await capture(settings, "text-settings");
  await settings.getByRole("button", { name: "OK", exact: true }).click();
  await dialog.getByRole("button", { name: "View" }).click();
  await expect(dialog.locator("svg text").first()).toHaveCSS("font-weight", "700");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(dialog).toHaveCount(0);
  expect(await changes()).toEqual([{ type: "cancel" }]);
  await page.getByRole("button", { name: "Insert Text", exact: true }).click();
  await dialog.getByLabel("Text properties").click();
  await expect(settings.getByLabel("Index relative size")).toHaveValue("75");
  await expect(settings.getByLabel("Replace 1", { exact: true })).toHaveValue("omega");
  await expect(settings.getByLabel("With 1", { exact: true })).toHaveValue("Ω");
});

test("Wrap lines keeps the selection and only hard wraps on acceptance", async ({ page }) =>
{
  const { dialog, memo, tool, changes } = await open(page);
  const body = "Measuring a voltage divider\n" +
    "Connect the voltmeter across the lower resistor. For two equal resistors and a 10 V supply, expect 5 V at the midpoint. " +
    "With a realistic meter, the input resistance is in parallel with the lower resistor. Switch to an ideal meter to compare the readings.";
  await memo.fill(body);
  await memo.evaluate((el: HTMLTextAreaElement) => el.setSelectionRange(0, 27, "backward"));
  await (await tool("AutoWrapMnu")).click();
  await expect(memo).toHaveAttribute("wrap", "soft");
  await expect(memo).toHaveValue(body);
  expect(await memo.evaluate((el: HTMLTextAreaElement) => [el.selectionStart, el.selectionEnd, el.selectionDirection])).toEqual([0, 27, "backward"]);
  await capture(dialog, "text-wrap");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  const [action] = await changes();
  if (action.type !== "accept") { throw new Error("Missing wrapped note"); }
  expect(action.body.split("\n").length).toBeGreaterThan(2);
  expect(action.body.replaceAll("\n", "")).toEqual(body.replaceAll("\n", ""));
});

test("unsupported legacy popup mode explains the missing field", async ({ page }) =>
{
  const { tool } = await open(page, true);
  const popup = await tool("PopupText");
  await expect(popup).toBeDisabled();
  await expect(popup).toHaveAttribute("title", /legacy TSC.*popup mode field/);
});

test("Opaque keeps its last color when the picker is cancelled, and the frame preference survives outer Cancel", async ({ page }) =>
{
  const { dialog, tool, changes } = await open(page);
  await (await tool("OpaqueMnu", "Background1")).click();
  const color = page.getByRole("dialog", { name: "Background color" });
  await color.getByRole("button", { name: "#fef3c7" }).click();
  await capture(color, "text-background");
  await color.getByRole("button", { name: "OK", exact: true }).click();
  await (await tool("TransparentMnu", "Background1")).click();
  await (await tool("OpaqueMnu", "Background1")).click();
  await expect(color.getByLabel("Hex color")).toHaveValue("#fef3c7");
  await color.getByLabel("Hex color").fill("#012345");
  await color.getByRole("button", { name: "Cancel" }).click();
  await (await tool("DottedMnu", "Border1")).click();
  await dialog.getByRole("button", { name: "View" }).click();
  const frame = dialog.locator("svg rect");
  await expect(frame).toHaveAttribute("fill", "rgb(254, 243, 199)");
  await expect(frame).toHaveAttribute("stroke-dasharray", "1 2");
  await capture(dialog, "text-border");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(dialog).toHaveCount(0);
  expect(await changes()).toEqual([{ type: "cancel" }]);
  await page.getByRole("button", { name: "Insert Text", exact: true }).click();
  const solid = await tool("SolidMnu", "Border1");
  await expect(dialog.locator('[data-command-id="DottedMnu"]')).toHaveAttribute("aria-checked", "true");
  await solid.click();
  await dialog.getByLabel("Text body").fill("Accepted");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect(await changes()).toMatchObject([{ type: "cancel" }, { type: "acceptStyled",
    appearance: { background: 0xc7f3fe, border: "solid" } }]);
});
