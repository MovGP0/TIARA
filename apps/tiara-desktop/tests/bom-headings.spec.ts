import { expect, test, type Page } from "@playwright/test";
import { join } from "node:path";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot, type ComponentProperties, type Snapshot } from "../src/types";
import type { SchematicEditorOptions } from "../src/editor-options/EditorOptionsDialog";
import type { MaterialsSettings } from "../src/bill-of-materials/types";
import { mockTauri } from "./fixtures/tauri";

async function start(page: Page, legacy = false, moduleMode: "assigned" | "readOnly" | "blank" = "assigned")
{
  await mockTauri(page, ({ empty, analysis, legacy, moduleMode }) =>
  {
    const calls: { command: string; args: Record<string, unknown> }[] = [];
    const circuit: Snapshot = { ...empty, format: "tsc", interactiveOwner: "filter:[]", selected: [1],
      parts: [{ id: 1, kind: "R", label: "R1", value: "4.7k", at: { x: 10, y: 10 }, rotation: "None",
        mirrored: false, hidden: false, locked: false, pins: [] }] };
    let options: SchematicEditorOptions = JSON.parse(localStorage.getItem("mock-editor") ?? "null") ??
      { acBaseFunction: "cosine", renumberOnPaste: true, savePictureAsGif: false,
        autosaveMinutes: 5, autosaveHistory: 5,
        ...(!legacy && { bomHeadings: ["", "", "", ""] }) };
    let moduleName = legacy ? undefined : moduleMode === "blank" ? "" : "R0805";
    let fields = ["Arbor", "MF47", "1%", "A12"];
    const headings = () => options.bomHeadings?.map((name, i) => name.trim() ? name : "Parameter " + (i + 1));
    Object.assign(window, { isTauri: true, __bomCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        calls.push({ command, args });
        if (command === "analysis_status") { return analysis; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "schematic_editor_options") { return structuredClone(options); }
        if (command === "set_schematic_editor_options")
        {
          options = structuredClone(args.options as SchematicEditorOptions);
          localStorage.setItem("mock-editor", JSON.stringify(options));
          return;
        }
        if (command === "component_properties")
        {
          return { session: "part", part: structuredClone(circuit.parts[0]), module_name: moduleName,
            module_name_editable: !legacy && moduleMode !== "readOnly", fault: "normal",
            bom_headings: headings(), bom_parameters: [...fields] };
        }
        if (command === "apply_component_properties")
        {
          if (typeof args.moduleName === "string")
          {
            if (args.moduleName.includes("(")) { throw new Error("Enter only the footprint name."); }
            moduleName = args.moduleName;
          }
          if (args.bomParameters !== undefined) { fields = args.bomParameters as NonNullable<ComponentProperties["bom_parameters"]>; }
          circuit.parts[0].label = String(args.label);
          circuit.parts[0].value = String(args.value);
          circuit.modified = true;
          circuit.canUndo = true;
        }
        if (command === "open_materials" || command === "create_materials")
        {
          const settings: MaterialsSettings = (args.settings as MaterialsSettings | undefined) ??
            { orderBy: "label", includedFields: Array(7).fill(true), singleComponentPerLine: false, eliminateExtraCommas: false };
          const include = (_: string, index: number) => settings.includedFields[index];
          const headers = ["Label", "Value", "Footprint", ...(headings() ?? ["Parameter 1", "Parameter 2", "Parameter 3", "Parameter 4"])];
          const values = [circuit.parts[0].label, circuit.parts[0].value, moduleName ?? "", ...fields];
          return { session: "report", revision: args.settings ? "2" : "1", sourceName: "Low-pass filter.tsc", settings,
            bomHeadings: headings(), grid: { headers: ["#", "Quantity", ...headers.filter(include)], rows: [["1.", "1", ...values.filter(include)]] },
            canExport: true, helpAvailable: false, error: null };
        }
        if (command === "export_materials") { return null; }
        return structuredClone(circuit);
      },
    } });
  }, { empty: emptySnapshot, analysis: emptyAnalysis, legacy, moduleMode });
  await page.goto("/");
}

function calls(page: Page, name: string)
{
  return page.evaluate(command => (window as unknown as { __bomCalls: { command: string; args: unknown }[] })
    .__bomCalls.filter(call => call.command === command).map(call => call.args), name);
}

async function editorOptions(page: Page)
{
  await page.getByRole("menuitem", { name: "View", exact: true }).click();
  await page.locator('[data-command-id="mnEditorOptions"]').click();
  return page.getByRole("dialog", { name: "Editor Options" });
}

async function properties(page: Page)
{
  await page.getByRole("button", { name: "Edit component properties" }).click();
  return page.getByRole("dialog", { name: "Properties of R", exact: true });
}

async function materials(page: Page)
{
  await page.getByRole("menuitem", { name: "File", exact: true }).click();
  await page.locator('[data-command-id="ListofMaterials1"]').click();
  return page.getByRole("dialog", { name: "Bill of Materials", exact: true });
}

test("editor-wide parameter names survive reopening and keep field and ordering identities", async ({ page }) =>
{
  await start(page);
  const options = await editorOptions(page);
  const field = (number: number) => options.getByLabel("Parameter #" + number, { exact: true });
  await expect(field(1)).toHaveValue("");
  await expect(field(1)).toHaveAttribute("placeholder", "Parameter 1");
  await field(1).fill("Discarded");
  await options.getByRole("button", { name: "Cancel" }).click();
  await expect(options).toHaveCount(0);
  expect(await calls(page, "set_schematic_editor_options")).toEqual([]);
  await editorOptions(page);
  await expect(field(1)).toHaveValue("");
  const names = ["Manufacturer", "Part number", "Tolerance", "Bin"];
  for (const [index, heading] of names.entries()) { await field(index + 1).fill(heading); }
  const screenshots = process.env.TIARA_TEXT_SCREENSHOTS;
  if (screenshots) { await options.screenshot({ path: join(screenshots, "bom-headings.png") }); }
  await options.getByRole("button", { name: "OK", exact: true }).click();
  await expect(options).toHaveCount(0);
  expect(await calls(page, "set_schematic_editor_options")).toEqual([{ options: {
    acBaseFunction: "cosine", renumberOnPaste: true, savePictureAsGif: false, bomHeadings: names,
    autosaveMinutes: 5, autosaveHistory: 5,
  } }]);

  await page.reload();
  const part = await properties(page);
  await part.locator("summary", { hasText: "Bill of Materials" }).click();
  await expect(part.getByLabel("Manufacturer")).toHaveValue("Arbor");
  await expect(part.getByLabel("Part number")).toHaveValue("MF47");
  await expect(part.getByLabel("Tolerance")).toHaveValue("1%");
  await expect(part.getByLabel("Bin")).toHaveValue("A12");
  if (screenshots) { await part.screenshot({ path: join(screenshots, "module-name.png") }); }
  await part.getByLabel("Part number").fill("MF-4K7");
  await part.getByRole("button", { name: "OK", exact: true }).click();
  await expect(part).toHaveCount(0);
  expect(await calls(page, "apply_component_properties")).toEqual([
    { session: "part", label: "R1", value: "4.7k", bomParameters: ["Arbor", "MF-4K7", "1%", "A12"] },
  ]);
  const report = await materials(page);
  const sort = report.getByLabel("Group and Order By");
  await expect(sort.getByRole("option")).toHaveText(["Label", "Value", "Footprint", ...names]);
  for (const name of names) { await expect(report.getByRole("checkbox", { name, exact: true })).toBeChecked(); }
  await sort.selectOption({ label: "Part number" });
  await report.getByRole("checkbox", { name: "Bin", exact: true }).uncheck();
  await report.getByRole("button", { name: "Create", exact: true }).click();
  await expect(report.getByRole("columnheader")).toHaveText(["#", "Quantity", "Label", "Value", "Footprint", ...names.slice(0, 3)]);
  await expect(report.getByRole("cell", { name: "MF-4K7" })).toBeVisible();
  expect(await calls(page, "create_materials")).toEqual([{ session: "report", settings: {
    orderBy: "parameter2", includedFields: [true, true, true, true, true, true, false],
    singleComponentPerLine: false, eliminateExtraCommas: false,
  } }]);
  if (screenshots) { await report.screenshot({ path: join(screenshots, "bom-report-headings.png") }); }
  await report.getByRole("button", { name: "Save..." }).click();
  await expect.poll(() => calls(page, "export_materials")).toEqual([{ session: "report", revision: "2" }]);
});

test("blank and legacy headings retain numbered defaults and duplicate names remain distinct", async ({ page }) =>
{
  await start(page, true);
  const part = await properties(page);
  await expect(part.getByLabel("Module Name")).toHaveCount(0);
  await part.locator("summary", { hasText: "Bill of Materials" }).click();
  await expect(part.getByLabel("Parameter 1")).toHaveValue("Arbor");
  await part.getByRole("button", { name: "Cancel" }).click();
  const report = await materials(page);
  await expect(report.getByRole("checkbox", { name: "Parameter 4" })).toBeChecked();
  await report.getByRole("button", { name: "Close", exact: true }).click();
  const options = await editorOptions(page);
  await options.getByRole("button", { name: "OK", exact: true }).click();
  await expect(options).toHaveCount(0);
  expect(await calls(page, "set_schematic_editor_options")).toEqual([{ options: {
    acBaseFunction: "cosine", renumberOnPaste: true, savePictureAsGif: false,
    autosaveMinutes: 5, autosaveHistory: 5,
  } }]);
  await editorOptions(page);
  await options.getByLabel("Parameter #1").fill("   ");
  await options.getByLabel("Parameter #2").fill("Série");
  await options.getByLabel("Parameter #4").fill("Série");
  await options.getByRole("button", { name: "OK", exact: true }).click();
  await materials(page);
  await expect(report.getByLabel("Group and Order By").getByRole("option")).toHaveText(
    ["Label", "Value", "Footprint", "Parameter 1", "Série", "Parameter 3", "Série"]);
  await expect(report.getByRole("checkbox", { name: "Série" })).toHaveCount(2);
  await report.getByLabel("Group and Order By").selectOption("parameter4");
  await expect(report.getByLabel("Group and Order By")).toHaveValue("parameter4");
});

test("Module Name submits only the footprint and leaves the component suffix to the native writer", async ({ page }) =>
{
  await start(page);
  const part = await properties(page);
  const module = part.getByLabel("Module Name", { exact: true });
  const ok = part.getByRole("button", { name: "OK", exact: true });
  await expect(module).toHaveValue("R0805");
  await expect(module).toHaveAccessibleDescription(/preserved automatically/);
  await module.fill("Discarded");
  await part.getByRole("button", { name: "Cancel" }).click();
  await expect(part).toHaveCount(0);
  expect(await calls(page, "apply_component_properties")).toEqual([]);
  await properties(page);
  await expect(module).toHaveValue("R0805");
  await module.fill("R_0603 (C)");
  await ok.click();
  await expect(part.getByRole("alert")).toContainText("Enter only the footprint name");
  await module.fill("R_0603");
  await ok.click();
  await expect(part).toHaveCount(0);
  const base = { session: "part", label: "R1", value: "4.7k" };
  expect((await calls(page, "apply_component_properties")).at(-1)).toEqual({ ...base, moduleName: "R_0603" });
  await properties(page);
  await expect(module).toHaveValue("R_0603");
  await ok.click();
  await expect(part).toHaveCount(0);
  expect((await calls(page, "apply_component_properties")).at(-1)).toEqual(base);
});

test("read-only Module Name permits label edits without rewriting the footprint", async ({ page }) =>
{
  await start(page, false, "readOnly");
  const part = await properties(page);
  const module = part.getByLabel("Module Name");
  await expect(module).toHaveValue("R0805");
  await expect(module).not.toBeEditable();
  await part.getByLabel("Label", { exact: true }).fill("R2");
  await part.getByRole("button", { name: "OK", exact: true }).click();
  await expect(part).toHaveCount(0);
  expect(await calls(page, "apply_component_properties")).toEqual([{ session: "part", label: "R2", value: "4.7k" }]);
});

test("blank Module Name can be assigned and cleared without exposing a stock placeholder", async ({ page }) =>
{
  await start(page, false, "blank");
  const part = await properties(page);
  const module = part.getByLabel("Module Name");
  await expect(module).toHaveValue("");
  for (const name of ["R_0603", ""])
  {
    await module.fill(name);
    await part.getByRole("button", { name: "OK", exact: true }).click();
    await expect(part).toHaveCount(0);
    expect((await calls(page, "apply_component_properties")).at(-1)).toEqual({
      session: "part", label: "R1", value: "4.7k", moduleName: name,
    });
    await properties(page);
    await expect(module).toHaveValue(name);
  }
});
