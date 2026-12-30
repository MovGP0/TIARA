import { expect, test, type Locator, type Page } from "@playwright/test";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot, type PartSymbol, type Snapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

function button(dialog: Locator, name: string) { return dialog.getByRole("button", { name, exact: true }); }

async function start(page: Page)
{
  const symbols: PartSymbol[] = [1, 2].map(id => ({
    id, class: null, automatic: id === 1, available: true, name: "U", notices: [],
    bounds: { left: 0, top: 0, right: 4, bottom: 4 },
    primitives: [{ type: "shape", mode: "rectangle", from: { x: 0, y: 0 }, to: { x: 4, y: 4 },
      stroke: id === 1 ? [0, 0, 0] : [255, 0, 0], fill: null, width: 0.125 }],
  }));
  const snapshot: Snapshot = { ...emptySnapshot, symbols,
    parts: symbols.map(({ id }) => ({ id, kind: "R", label: "U" + id, value: "1k", at: { x: id * 10, y: 12 },
      rotation: "None", mirrored: false, hidden: false, locked: false, pins: [{ name: "1", offset: { x: 0, y: 0 } }] })),
    wires: [{ id: 3, kind: "Wire", from: { x: 10, y: 12 }, to: { x: 20, y: 12 } }] };
  await mockTauri(page, ({ snapshot, analysis }) => {
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) => {
        const options = JSON.parse(sessionStorage.getItem("options") ?? "null") ?? {
          acBaseFunction: "sine", autosaveMinutes: 5, autosaveHistory: 5, renumberOnPaste: false, savePictureAsGif: false,
        };
        if (command === "analysis_status") { return analysis; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "schematic_editor_options") { return options; }
        if (command === "save_editor_color_schemes" || command === "set_schematic_editor_options") {
          if (Reflect.get(window, "fail")) { throw new Error("Write refused"); }
          const colorSchemes = { active: null, autoShape: 0, ...options.colorSchemes, definitions: args.definitions };
          sessionStorage.setItem("options", JSON.stringify(args.options ?? { ...options, colorSchemes }));
          return;
        }
        return snapshot;
      },
    } });
  }, { snapshot, analysis: emptyAnalysis });
  await page.goto("/");
  const sheet = page.getByRole("application", { name: "Schematic sheet" });
  const canvas = page.locator(".canvas-area");
  const wire = canvas.locator(".wire");
  const original = await wire.evaluate(node => getComputedStyle(node).stroke);
  const open = () => sheet.press("Control+,");
  await open();
  const options = page.getByRole("dialog", { name: "Editor Options" });
  const trigger = button(options, "Edit schemes…");
  const active = options.getByLabel("Schematic color scheme", { exact: true });
  const shapes = options.getByLabel("Autoshape color scheme");
  const dialog = page.getByRole("dialog", { name: "Color Schemes" });
  const choose = dialog.getByRole("combobox");
  return { canvas, original, wire, open, options, trigger, active, shapes, dialog, choose };
}

test("preview is reversible and scheme edits are isolated from the outer settings", async ({ page }) => {
  const { wire, original, options, open, trigger, active, dialog, choose } = await start(page);
  await options.getByRole("searchbox").fill("scheme");
  await trigger.click();
  await expect(button(dialog, "Delete")).toBeDisabled();
  await expect(dialog.getByRole("radio", { name: "Light" })).toBeDisabled();
  await expect(dialog.locator('input[type="color"]')).toHaveCount(27);
  await choose.selectOption("dark");
  await expect(wire).toHaveCSS("stroke", "rgb(73, 231, 186)");
  const preview = dialog.getByLabel("Preview on sheet");
  await preview.uncheck();
  await expect(wire).toHaveCSS("stroke", original);
  await preview.check();
  await button(dialog, "Copy").click();
  const copy = page.getByRole("dialog", { name: "Copy scheme" });
  const name = copy.getByRole("textbox");
  await expect(name).toHaveValue("Black background (copy)");
  await name.fill(" white BACKGROUND ");
  await expect(button(copy, "Copy")).toBeDisabled();
  await name.fill("Studio");
  await button(copy, "Copy").click();
  await expect(dialog.getByRole("radio", { name: "Light" })).toBeChecked();
  await dialog.getByRole("radio", { name: "Dark" }).check();
  await dialog.getByLabel("Wires", { exact: true }).fill("#123456");
  await expect(wire).toHaveCSS("stroke", "rgb(18, 52, 86)");
  await page.evaluate(() => Reflect.set(window, "fail", true));
  await button(dialog, "OK").click();
  await expect(dialog.getByRole("alert")).toContainText("Write refused");
  await page.evaluate(() => Reflect.set(window, "fail", false));
  await button(dialog, "OK").click();
  await expect(wire).toHaveCSS("stroke", original);
  await expect(active.locator(":checked")).toHaveText("Studio");
  await button(options, "Cancel").click();
  await open();
  await expect(active).toHaveValue("");
  await active.selectOption({ label: "Studio" });
  await trigger.click();
  await expect(wire).toHaveCSS("stroke", "rgb(18, 52, 86)");
  await button(dialog, "Rename").click();
  const rename = page.getByRole("dialog", { name: "Rename scheme" });
  await rename.getByRole("textbox").fill("Desk");
  await button(rename, "Rename").click();
  await expect(choose.locator(":checked")).toHaveText("Desk");
  await button(dialog, "Delete").click();
  const remove = page.getByRole("dialog", { name: "Delete scheme" });
  await button(remove, "Cancel").click();
  await expect(choose.locator(":checked")).toHaveText("Desk");
  await button(dialog, "Delete").click();
  await button(remove, "Delete").click();
  await expect(choose.locator("option")).toHaveCount(2);
  await button(dialog, "Add").click();
  await button(page.getByRole("dialog", { name: "Add scheme" }), "Add").click();
  await expect(choose.locator(":checked")).toHaveText("New Scheme");
  await page.keyboard.press("Escape");
  await expect(trigger).toBeFocused();
  await expect(active.locator(":checked")).toHaveText("Studio");
  await expect(wire).toHaveCSS("stroke", original);
});

test("mapped colors and generated symbol palettes refresh only on successful acceptance and restore from native settings", async ({ page }) => {
  const { canvas, original, wire, options, open, trigger, active, shapes, dialog } = await start(page);
  const auto = canvas.locator("[data-automatic] [data-native-box]");
  const drawn = canvas.locator('[data-part-id="2"] [data-native-box]');
  await active.selectOption("light");
  await shapes.selectOption({ label: "Blueprint" });
  await trigger.click();
  await button(dialog, "Symbol mappings").click();
  await expect(dialog.locator('input[type="color"]')).toHaveCount(16);
  const red = dialog.getByLabel("Replace #ff0000");
  await red.fill("#ff0055");
  await expect(drawn).toHaveCSS("stroke", "rgb(255, 0, 85)");
  await button(dialog, "Reset #ff0000").click();
  await expect(drawn).toHaveCSS("stroke", "rgb(255, 0, 0)");
  await red.fill("#125634");
  await button(dialog, "OK").click();
  await expect(drawn).toHaveCSS("stroke", "rgb(255, 0, 0)");
  await page.evaluate(() => Reflect.set(window, "fail", true));
  await button(options, "Apply").click();
  await expect(options.getByRole("alert")).toContainText("Write refused");
  await expect(wire).toHaveCSS("stroke", original);
  await expect(auto).toHaveCSS("fill", "none");
  await page.evaluate(() => Reflect.set(window, "fail", false));
  await button(options, "Apply").click();
  await expect(canvas).toHaveCSS("background-color", "rgb(255, 255, 255)");
  await expect(canvas.locator(".zoom-controls")).toHaveCSS("background-color", "rgb(250, 251, 254)");
  await expect(canvas.locator(".zoom-controls button").first()).toHaveCSS("color", "rgb(25, 47, 81)");
  await expect(wire).toHaveCSS("stroke", "rgb(0, 117, 98)");
  await expect(drawn).toHaveCSS("stroke", "rgb(18, 86, 52)");
  await expect(drawn).toHaveCSS("fill", "none");
  await expect(auto).toHaveCSS("fill", "rgb(223, 237, 255)");
  await expect(auto).toHaveCSS("stroke", "rgb(18, 72, 131)");
  await button(options, "Cancel").click();
  await page.evaluate(() => localStorage.clear());
  await page.reload();
  await expect(drawn).toHaveCSS("stroke", "rgb(18, 86, 52)");
  await expect(auto).toHaveCSS("fill", "rgb(223, 237, 255)");
  await open();
  await options.getByLabel("Black schematic background").check();
  await button(options, "Apply").click();
  await expect(canvas).toHaveCSS("background-color", "rgb(0, 0, 0)");
  await active.selectOption("");
  await shapes.selectOption("0");
  await button(options, "OK").click();
  await expect(auto).toHaveCSS("fill", "none");
  await expect(drawn).toHaveCSS("stroke", "rgb(255, 0, 0)");
  await expect(wire).toHaveCSS("stroke", original);
});
