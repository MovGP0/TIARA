import { expect, test, type Page } from "@playwright/test";
import type { DesignSession } from "../src/design-tool/types";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

const divider = {
  title: "Voltage divider",
  inputs: [{ name: "Vout", value: "5", min: "200m", max: "V1-200m" }],
  code: "R2:=R1*Vout/(V1-Vout)",
};

async function menu(page: Page, inspect = false)
{
  await mockTauri(page, ({ empty, divider, inspect }) =>
  {
    const parts = ["V1", "R1", "R2"].map((label, i) => ({
      id: i + 1, at: { x: 10 + i * 10, y: 10 }, kind: label[0], label, value: i ? "1k" : "10",
      rotation: "None", mirrored: false, hidden: false, locked: false,
      pins: [{ name: "1", offset: { x: -3, y: 0 } }, { name: "2", offset: { x: 3, y: 0 } }],
    }));
    const sheet = { ...empty, name: "Divider", documentId: "main", interactiveOwner: "main:[]", parts, access: inspect ? "inspect" : "edit" };
    const requests: unknown[] = [];
    let current = { owner: "revision-1", procedure: divider };
    Object.assign(window, { isTauri: true, requests, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: DesignSession & { run?: boolean }) =>
      {
        if (command === "analysis_status") { return { sources: [], result: null, canRepeat: false }; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "design_tool_open") { return structuredClone(current); }
        if (command === "design_tool_preview" || command === "design_tool_apply")
        {
          requests.push(args);
          const { owner, procedure, run } = args;
          if (owner !== current.owner || Reflect.get(window, "designChanged")) { throw "The active schematic changed."; }
          const target = Number(procedure.inputs[0].value);
          if (target > 9.8) { throw "Vout exceeds its maximum of 9.8."; }
          if (target === 3) { await new Promise<void>(resolve => Reflect.set(window, "resumeDesign", resolve)); }
          const value = String(1000 * target / (10 - target));
          if (command === "design_tool_preview")
          {
            return { changes: [{ label: "R2", previous: parts[2].value, value }], code: procedure.code };
          }
          if (run) { parts[2].value = value; }
          current = { owner: "revision-2", procedure };
          sheet.modified = true;
        }
        return structuredClone(sheet);
      },
    } });
  }, { empty: emptySnapshot, divider, inspect });
  await page.goto("/");
  await expect(page.locator("[data-part-id]")).toHaveCount(3);
  await page.getByRole("menuitem", { name: "Tools", exact: true }).click();
  return page.locator('[data-command-id="mnDesignTool"]');
}

async function open(page: Page)
{
  await (await menu(page)).click();
  const dialog = page.getByRole("dialog", { name: "Design Tool" });
  await expect(dialog.getByLabel("value 1")).toBeFocused();
  return dialog;
}

function requests(page: Page)
{
  return page.evaluate(() => Reflect.get(window, "requests"));
}

test("Design Tool owns its format and refreshes the preview without rounding component values", async ({ page }) =>
{
  const design = await open(page);
  await page.evaluate(() => {
    const native = Reflect.get(window, "__TAURI_INTERNALS__");
    const invoke = native.invoke;
    let precision = "4";
    native.invoke = async (command: string, args: { owner: string; session: string; controls: { precision: string } }) => {
      if (command === "open_numerical_format" && args.owner === "revision-1") {
        return { session: "design", controls: { notation: 1, angle: 1, complex: 0, imaginary: 1,
          precision, differentiationStep: "0.01", integrationSubdivisions: "100", allowComponentValues: false } };
      }
      if (command === "change_numerical_format" && args.owner === "revision-1" && args.session === "design") {
        precision = args.controls.precision;
        return { changed: true };
      }
      const result = await invoke(command, args);
      if (command === "design_tool_preview") {
        const change = result.changes[0];
        change.displayValue = Number(change.value).toFixed(Number(precision));
      }
      return result;
    };
  });
  await design.getByLabel("value 1").fill("4");
  const preview = design.getByRole("button", { name: "Preview" });
  await preview.click();
  const changes = design.getByRole("table", { name: "Proposed changes" });
  await expect(changes).toContainText("666.6667");
  await design.getByRole("button", { name: "Numerical format & Precisions…" }).click();
  const format = page.getByRole("dialog", { name: "Numerical format & Precisions" });
  await format.getByLabel("Display precision").fill("2");
  await format.getByRole("button", { name: "OK" }).click();
  await expect(changes).toHaveCount(0);
  await preview.click();
  await expect(changes.getByText("666.67")).toHaveAttribute("title", String(4000 / 6));
  await expect(design.getByLabel("value 1")).toHaveValue("4");
});

test("Preview leaves the sheet intact, F9 applies once and Save & Close uses the new owner", async ({ page }) =>
{
  const dialog = await open(page);
  await dialog.getByLabel("value 1").fill("2");
  await dialog.getByRole("button", { name: "More" }).click();
  await expect(dialog.getByLabel("Design procedure")).toHaveValue(divider.code);
  await dialog.getByRole("button", { name: "Preview" }).click();
  await expect(dialog.getByRole("table", { name: "Proposed changes" }).getByRole("cell")).toHaveText(["R2", "1k", "250"]);
  const procedure = { ...divider, inputs: [{ ...divider.inputs[0], value: "2" }] };
  expect(await requests(page)).toEqual([{ owner: "revision-1", procedure }]);
  const resistor = page.locator('[data-part-id="3"] .part-value');
  await expect(resistor).toHaveText("1k");
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await dialog.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/design-tool.png" });
  }
  await page.keyboard.press("F9");
  await expect(dialog.getByRole("status")).toContainText("Applied to the schematic");
  await expect(resistor).toHaveText("250");
  await expect(dialog.getByRole("table", { name: "Proposed changes" })).toHaveCount(0);
  await dialog.getByLabel("Title").fill("Saved divider");
  await dialog.getByRole("button", { name: "Save & Close" }).click();
  await expect(dialog).toHaveCount(0);
  await page.keyboard.press("F9");
  expect(await requests(page)).toEqual([
    { owner: "revision-1", procedure }, { owner: "revision-1", procedure, run: true },
    { owner: "revision-2", procedure: { ...procedure, title: "Saved divider" }, run: false },
  ]);
});

test("Out-of-range inputs retain the draft, Restore reverts row and code edits, Cancel discards them", async ({ page }) =>
{
  const dialog = await open(page);
  const input = dialog.getByLabel("value 1");
  await input.fill("10");
  await dialog.getByRole("button", { name: "Run F9" }).click();
  await expect(dialog.getByRole("alert")).toContainText("Vout exceeds its maximum of 9.8");
  await expect(input).toHaveValue("10");
  await dialog.getByRole("button", { name: "Add Row" }).click();
  await expect(dialog.getByRole("alert")).toHaveCount(0);
  await expect(dialog.getByLabel("name 2")).toBeFocused();
  await dialog.getByLabel("name 2").fill("Scale");
  await dialog.getByRole("button", { name: "Delete Row 1" }).click();
  await expect(dialog.getByLabel("name 1")).toHaveValue("Scale");
  await dialog.getByRole("button", { name: "More" }).click();
  await dialog.getByLabel("Design procedure").fill("R2:=Scale");
  await dialog.getByRole("button", { name: "Restore" }).click();
  await expect(dialog.getByLabel("Design procedure")).toHaveValue(divider.code);
  await expect(input).toHaveValue("5");
  await input.fill("4");
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  expect(await requests(page)).toHaveLength(1);
});

test("Repeated F9 while Run is pending cannot commit a second edit", async ({ page }) =>
{
  const dialog = await open(page);
  await dialog.getByLabel("value 1").fill("3");
  await page.keyboard.press("F9");
  await expect(dialog.getByRole("button", { name: "Cancel" })).toBeDisabled();
  await page.keyboard.press("F9");
  await page.evaluate(() => Reflect.get(window, "resumeDesign")());
  await expect(dialog.getByRole("status")).toContainText("Applied to the schematic");
  await expect(dialog.getByLabel("value 1")).toBeFocused();
  expect(await requests(page)).toHaveLength(1);
});

test("Editing invalidates the preview and an expired owner cannot update the schematic", async ({ page }) =>
{
  const dialog = await open(page);
  await dialog.getByLabel("value 1").fill("2");
  await dialog.getByRole("button", { name: "Preview" }).click();
  await expect(dialog.getByRole("table", { name: "Proposed changes" })).toBeVisible();
  await dialog.getByLabel("value 1").fill("4");
  await expect(dialog.getByRole("table", { name: "Proposed changes" })).toHaveCount(0);
  await page.evaluate(() => Reflect.set(window, "designChanged", true));
  await page.keyboard.press("F9");
  await expect(dialog.getByRole("alert")).toContainText("The active schematic changed");
  await expect(page.locator('[data-part-id="3"] .part-value')).toHaveText("1k");
  await expect(dialog.getByLabel("value 1")).toHaveValue("4");
});

test("Inspect-only sheets cannot start a design edit", async ({ page }) =>
{
  await expect(await menu(page, true)).toBeDisabled();
});
