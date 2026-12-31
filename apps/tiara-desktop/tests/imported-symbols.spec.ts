import { expect, test } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot } from "../src/types";

test.beforeEach(async ({ page }) =>
{
  await mockTauri(page, ({ empty, analysis }) =>
  {
    let rows = Array.from({ length: 103 }, (_, index) => ({
      id: 2_500_000 + index, name: index < 100 ? "Amp " + index : index === 100 ? "Dual gate" : "Buffer",
      library: index === 102 ? "Outputs" : "Logic", kind: "symbol",
    }));
    const calls: number[] = [];
    let revision = 3_000_000;
    const edits: unknown[] = [];
    const checks: unknown[] = [];
    const exports: unknown[] = [];
    const formats = new Map<string, string>();
    const definitions = new Map<string, { text: string; fields: { name: string; value: string }[] }>();
    let cancelFolder = true;
    const pin = { electrical: "input", shape: "line", hidden: false, position_nm: [-4000000,0], angle: 0,
      length_nm: 2000000, number_size_nm: 700000, name_size_nm: 700000, style: 0 };
    const artwork = { show_names: true, show_numbers: true, name_offset_nm: 160000, graphics: [
      { unit: 0, style: 0, stroke: { width_nm: 120000, pattern: "default", color: null }, fill: { kind: "none" },
        geometry: { kind: "rectangle", start: [-2000000,1600000], end: [2000000,-1600000] } },
    ] };
    Object.assign(window, { isTauri: true, details: calls, edits, checks, libraryExports: exports, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        if (command === "analysis_status") { return analysis; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "symbol_libraries")
        {
          return [...new Set(rows.map(row => row.library))].map(name =>
            ({ name, format: formats.get(name), count: rows.filter(row => row.library === name).length,
              revision: rows.find(row => row.library === name)!.id, edited: edits.length > 0 }));
        }
        if (command === "find_library_parts")
        {
          if (args.footprintsOnly) { return { rows: [], total: 0 }; }
          if (args.query === "slow")
          {
            await new Promise(resolve => Object.assign(window, { finishSlowSearch: resolve }));
          }
          const found = rows.filter(row => (!args.library || (args.symbolsOnly && args.library === row.library)) &&
            row.name.toLowerCase().includes(String(args.query).toLowerCase()));
          const start = Number(args.offset);
          return { rows: found.slice(start, start+100), total: found.length };
        }
        if (command === "library_part_offset") { return rows.findIndex(row => row.id === args.id); }
        if (Reflect.get(window, "mechanicalFixture") &&
          (command === "compare_library_footprint" || (command === "library_part" && args.id === 700)))
        {
          Object.assign(window, { comparedFootprint: true });
          throw new Error("Unexpected electrical footprint check");
        }
        if (command === "library_part")
        {
          const row = rows.find(row => row.id === args.id);
          if (!row) { throw new Error("Stale symbol ID"); }
          calls.push(row.id);
          if (row.name === "Amp 0" && Reflect.get(window, "mechanicalFixture"))
          {
            return { library: row.library, footprint_id: 700, footprint_check: null, footprint_issue: null, links: [],
              asset: { kind: "symbol", data: { name: "Core", artwork, pins: [], simulation: null,
                fields: [{ name: "Footprint", value: "Cores:RM6" }], body_styles: ["Standard", "IEC 60617"],
                include_in_bom: true, on_board: true, exclude_from_sim: true } } };
          }
          if (row.name === "Amp 0" && Reflect.get(window, "socketFixture"))
          {
            return { library: row.library, footprint_id: null, links: [], iecReference: "X", asset: { kind: "symbol", data: {
              name: "Socket", fields: [{ name: "Reference", value: Reflect.get(window, "socketFixture") }], artwork,
              body_styles: ["Standard", "IEC 60617 socket", "IEC 60617 pin", "IEC 60617 mirrored", "IEC 60617 Aries 15001", "IEC 60617 pinout"],
              simulation: null, pins: [{ ...pin, unit: 1, name: "A", number: "1" }],
            } } };
          }
          const video = row.name === "Amp 0" && Reflect.get(window, "videoFixture");
          return { library: row.library, footprint_id: null, links: [], iecReference: video ? "XGA" : undefined, asset: { kind: "symbol", data: {
            name: video ? "DVI-D_Dual_Link" : row.name, fields: video ? [{name: "Reference", value: "J?"}] : definitions.get(row.name)?.fields ?? [], artwork,
            body_styles: ["Standard", "Alternate", ...(video ? ["IEC 60617", "IEC 60617 socket", "IEC 60617 pin", "IEC 60617 socket (5+1)", "IEC 60617 pin (5+1)", "IEC 60617 pinout"] : [])], simulation: null,
            pins: [1,2].flatMap(unit => [
              { ...pin, unit, name: "A", number: String(2*unit-1) },
              { ...pin, unit, name: "Y", number: String(2*unit), electrical: "output", position_nm: [4000000,0], angle: 180 },
            ]),
          } } };
        }
        if (command === "add_part_library")
        {
          const format = Reflect.get(window, "altiumImport");
          if (format && !args.folder)
          {
            const library = "Logic." + format;
            formats.set(library, format.toLowerCase());
            rows.push({ library, name: "Dual gate", kind: "symbol", id: ++revision });
            return revision;
          }
          if (args.folder && cancelFolder) { cancelFolder = false; return null; }
          if (args.folder)
          {
            rows = [{ ...rows[0], id: 8_000_000, name: "Replacement" }];
            throw new Error("Imported 1 library before stopping");
          }
          rows = [...rows.slice(0,100).map((row, i) => ({ ...row, id: 8_999_900+i })),
            { ...rows[100], id: 9_000_000, name: "Dual gate v2" }, ...rows.slice(102)];
          return 9_000_000;
        }
        if (command === "library_definition")
        {
          const row = rows.find(row => row.id === args.id)!;
          return definitions.get(row.name) ?? { text: `(symbol "${row.name}" (property "Reference" "U"))`,
            fields: [{ name: "Reference", value: "U" }, { name: "Description", value: "Test gate" }] };
        }
        if (["change_symbol_library", "export_symbol_library", "remove_symbol_library", "preview_library_conversion"].includes(command))
        {
          if (args.revision !== rows.find(row => row.library === args.library)?.id) { throw new Error("Stale revision"); }
        }
        if (command === "change_symbol_library")
        {
          const edit = args.edit as { action: string; id: number; text: string; fields: { name: string; value: string }[]; name: string };
          const group = rows.filter(row => row.library === args.library);
          const name = edit.action === "rename" ? edit.name : String(args.library);
          let index = group.findIndex(row => row.id === edit.id);
          if (edit.action === "delete") { group.splice(index, 1); }
          if (edit.action === "add" || edit.action === "replace")
          {
            const label = edit.text.match(/^\(symbol "([^"]+)"/)?.[1];
            if (!label) { throw new Error("Invalid KiCad definition"); }
            if (edit.action === "add") { index = group.length; }
            group[index] = { library: name, id: 0, name: label, kind: "symbol" };
            definitions.set(label, { text: edit.text, fields: edit.fields ?? [] });
          }
          edits.push(args);
          revision += 1000;
          rows = [...rows.filter(row => row.library !== args.library),
            ...group.map((row,i) => ({ ...row, library: name, id: revision+i }))];
          return { name, id: revision + Math.max(0, index) };
        }
        if (command === "preview_library_conversion")
        {
          checks.push(args);
          if (args.format === "schlib")
          {
            return { count: 102, warnings: ["The SchLib copy contains schematic symbols only."] };
          }
          if (args.format === "kicad_sym")
          {
            if (Reflect.get(window, "unsafePins")) { throw new Error("Cannot preserve all pin numbers."); }
            return { count: 1, warnings: ["Embedded models and footprints are omitted."] };
          }
          if (checks.length === 1)
          {
            await new Promise(resolve => Object.assign(window, { finishCheck: resolve }));
            return { count: 102, warnings: ["Outdated warning"] };
          }
          return { count: 102, warnings: ["Alternate body styles will be omitted.", "Custom properties will not be included."] };
        }
        if (command === "export_symbol_library")
        {
          if (Reflect.get(window, "revisionChanged")) { throw new Error("Library changed. Refresh and retry."); }
          exports.push(args);
          if (formats.has(String(args.library)) && !args.format) { return "/exports/" + args.library; }
          return `/exports/${args.library}.${args.format ?? "kicad_sym"}`;
        }
        if (command === "remove_symbol_library")
        {
          rows = rows.filter(row => row.library !== args.library);
          return;
        }
        if (command === "place_library_part") { Object.assign(window, { placement: args }); }
        return structuredClone(empty);
      },
    } });
  }, { empty: emptySnapshot, analysis: emptyAnalysis });
  await page.goto("/");
  await expect(page.getByLabel("Component group")).toHaveValue("*");
});

test("a pinless mechanical symbol keeps its resolved library footprint without a pad comparison", async ({ page }) =>
{
  await page.evaluate(() => Reflect.set(window, "mechanicalFixture", true));
  const panel = page.getByLabel("Component library panel");
  await panel.getByRole("button", { name: /Amp 0.*Logic/ }).click();
  const footprint = panel.getByRole("region", { name: "PCB footprint" });
  await expect(footprint.getByText("Cores:RM6", { exact: true })).toBeVisible();
  await expect(footprint.getByText(/Physical fit is unverified/)).toBeVisible();
  await expect(footprint.getByRole("button")).toHaveCount(0);
  await panel.getByLabel("Body style").selectOption("2");
  await panel.getByRole("button", { name: "Place symbol" }).click();
  await page.locator(".schematic").click({ position: { x: 140, y: 150 } });
  await expect.poll(() => page.evaluate(() => Reflect.get(window, "placement")))
    .toMatchObject({ id: 2_500_000, unit: 1, style: 2 });
  expect(await page.evaluate(() => Reflect.get(window, "placement").footprint)).toBeUndefined();
  expect(await page.evaluate(() => Reflect.get(window, "comparedFootprint"))).toBeUndefined();
});

for (const source of ["SK", "SK?"])
{
  test("socket previews match placement on named IEC styles for " + source, async ({ page }) =>
  {
    await page.evaluate(value => Reflect.set(window, "socketFixture", value), source);
    const panel = page.getByLabel("Component library panel");
    await panel.getByRole("button", { name: /Amp 0.*Logic/ }).click();
    const preview = panel.getByRole("img", { name: "Symbol preview" });
    await expect(preview.getByText("SK?", { exact: true })).toBeVisible();
    await panel.getByLabel("Body style").selectOption({ label: "IEC 60617 mirrored" });
    await expect(preview.getByText("X?", { exact: true })).toBeVisible();
    await panel.getByRole("button", { name: "Inspect…" }).click();
    const dialog = page.getByRole("dialog", { name: "Library manager" });
    const inspected = dialog.getByRole("img", { name: "Symbol preview" });
    for (const label of ["IEC 60617 mirrored", "IEC 60617 Aries 15001", "IEC 60617 socket", "IEC 60617 pin"])
    {
      await dialog.getByLabel("Body style").selectOption({ label });
      await expect(inspected.getByText("X?", { exact: true })).toBeVisible();
    }
    await dialog.getByLabel("Body style").selectOption({ label: "IEC 60617 pinout" });
    await expect(inspected.getByText("SK?", { exact: true })).toBeVisible();
  });
}

test("IEC preview uses the new placement reference in both library views", async ({ page }) =>
{
  await page.evaluate(() => Reflect.set(window, "videoFixture", true));
  const panel = page.getByLabel("Component library panel");
  await panel.getByRole("button", { name: /Amp 0.*Logic/ }).click();
  const preview = panel.getByRole("img", { name: "Symbol preview" });
  await expect(preview.getByText("J?", { exact: true })).toBeVisible();
  await panel.getByLabel("Body style").selectOption({ label: "IEC 60617" });
  await expect(preview.getByText("XGA?", { exact: true })).toBeVisible();
  await panel.getByRole("button", { name: "Inspect…" }).click();
  const dialog = page.getByRole("dialog", { name: "Library manager" });
  const inspected = dialog.getByRole("img", { name: "Symbol preview" });
  await expect(inspected.getByText("XGA?", { exact: true })).toBeVisible();
  for (const label of ["IEC 60617 socket", "IEC 60617 pin", "IEC 60617 socket (5+1)", "IEC 60617 pin (5+1)"])
  {
    await dialog.getByLabel("Body style").selectOption({ label });
    await expect(inspected.getByText("XGA?", { exact: true })).toBeVisible();
  }
  await dialog.getByLabel("Body style").selectOption({ label: "IEC 60617 pinout" });
  await expect(inspected.getByText("J?", { exact: true })).toBeVisible();
  await dialog.getByLabel("Body style").selectOption({ label: "Alternate" });
  await expect(inspected.getByText("J?", { exact: true })).toBeVisible();
});

test("page saved symbols, filter in the database and place the selected unit and style", async ({ page }) =>
{
  const panel = page.getByLabel("Component library panel");
  await expect(panel.getByRole("button", { name: /Resistor/ })).toBeVisible();
  await expect(panel.getByRole("button", { name: /Amp 0.*Logic/ })).toBeVisible();
  const search = panel.getByLabel("Find components");
  await search.fill("buffer");
  await expect(panel.getByRole("button", { name: /Buffer.*Outputs/ })).toBeVisible();
  await expect(panel.getByRole("button", { name: /Buffer.*Logic/ })).toBeVisible();
  await search.clear();
  await panel.getByLabel("Component group").selectOption({ label: "Logic" });
  await expect(panel.getByText("1–100 of 102")).toBeVisible();
  await expect(panel.getByRole("group", { name: "Component results" }).getByRole("button")).toHaveCount(100);
  await panel.getByRole("button", { name: "Next components" }).click();
  await expect(panel.getByText("101–102 of 102")).toBeVisible();
  await search.fill("slow");
  await expect.poll(() => page.evaluate(() => typeof Reflect.get(window, "finishSlowSearch"))).toBe("function");
  await search.fill("buffer");
  await expect(panel.getByText("1–1 of 1")).toBeVisible();
  await page.evaluate(() => Reflect.get(window, "finishSlowSearch")());
  await expect(panel.getByRole("button", { name: /Buffer.*Logic/ })).toBeVisible();
  await expect(panel.getByRole("button", { name: /Buffer.*Outputs/ })).toHaveCount(0);
  await search.fill("gate");
  await expect(panel.getByText("Dual gate")).toBeVisible();
  expect(await page.evaluate(() => Reflect.get(window, "details"))).toEqual([]);
  await panel.getByRole("button", { name: /Dual gate.*Logic/ }).click();
  await expect(panel.getByRole("img", { name: "Symbol preview" })).toBeVisible();
  await panel.getByRole("combobox", { name: "Unit", exact: true }).selectOption("2");
  await panel.getByRole("combobox", { name: "Body style" }).selectOption("2");
  await expect(panel.locator('[data-library-pin="3"]')).toBeVisible();
  await expect(panel.getByRole("button", { name: "Library manager" })).toHaveAttribute("title", "Library manager");
  await expect(panel.getByRole("button", { name: /Import…|Edit library…|Export…/ })).toHaveCount(0);
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await panel.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/component-libraries.png" });
  }
  await panel.getByRole("button", { name: "Place symbol" }).click();
  await page.locator(".schematic").click({ position: { x: 140, y: 150 } });
  await expect.poll(() => page.evaluate(() => Reflect.get(window, "placement")))
    .toMatchObject({ id: 2_500_100, unit: 2, style: 2, functions: [] });
});

test("reveal a persistent ID in the inspector, refresh on close and confirm library removal", async ({ page }) =>
{
  const panel = page.getByLabel("Component library panel");
  await panel.getByLabel("Component group").selectOption({ label: "Logic" });
  await panel.getByLabel("Find components").fill("gate");
  await panel.getByRole("button", { name: /Dual gate.*Logic/ }).click();
  await panel.getByRole("combobox", { name: "Unit", exact: true }).selectOption("2");
  await panel.getByRole("combobox", { name: "Body style" }).selectOption("2");
  await panel.getByRole("button", { name: "Inspect…" }).click();
  const dialog = page.getByRole("dialog", { name: "Library manager" });
  await expect(dialog.getByRole("button", { name: /Dual gate.*Logic/ })).toHaveAttribute("aria-pressed", "true");
  await expect(dialog.getByRole("combobox", { name: "Unit", exact: true })).toHaveValue("2");
  await expect(dialog.getByRole("combobox", { name: "Body style" })).toHaveValue("2");
  await expect(dialog.getByRole("combobox", { name: "Library", exact: true })).toHaveValue("Logic");
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await dialog.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/library-manager.png" });
  }
  await dialog.getByText("Import file…").click();
  await expect(dialog.getByRole("button", { name: /Dual gate v2.*Logic/ })).toHaveAttribute("aria-pressed", "true");
  await dialog.getByRole("button", { name: "Close", exact: true }).click();
  await expect(panel.getByRole("button", { name: /Dual gate v2.*Logic/ })).toBeVisible();
  await expect(panel.getByRole("button", { name: "Place symbol" })).toHaveCount(0);
  await panel.getByRole("button", { name: "Library manager" }).click();
  await dialog.getByText("Import folder…").click();
  await dialog.getByRole("button", { name: "Close", exact: true }).click();
  await panel.getByRole("button", { name: /Dual gate v2.*Logic/ }).click();
  await expect(panel.getByRole("button", { name: "Place symbol" })).toBeEnabled();
  await panel.getByRole("button", { name: "Library manager" }).click();
  await dialog.getByText("Edit library…").click();
  const editor = page.getByRole("dialog", { name: "Edit library" });
  await editor.getByText("Remove library…").click();
  const confirm = page.getByRole("dialog", { name: "Remove symbol library" });
  await confirm.getByRole("button", { name: "Cancel" }).click();
  await expect(editor).toBeVisible();
  await editor.getByText("Remove library…").click();
  await confirm.getByRole("button", { name: "Remove library" }).click();
  await dialog.getByRole("button", { name: "Close", exact: true }).click();
  await expect(panel.getByLabel("Component group")).toHaveValue("*");
  await expect(panel.getByLabel("Component group").locator('option[value="library:Logic"]')).toHaveCount(0);
  await expect(panel.getByRole("button", { name: /Buffer.*Outputs/ })).toBeVisible();
  await expect(panel.getByRole("img", { name: "Symbol preview" })).toHaveCount(0);
});

test("a partial folder import invalidates the inspector selection and reloads saved symbols", async ({ page }) =>
{
  const panel = page.getByLabel("Component library panel");
  await panel.getByRole("button", { name: /Amp 0.*Logic/ }).click();
  await panel.getByRole("button", { name: "Inspect…" }).click();
  const dialog = page.getByRole("dialog", { name: "Library manager" });
  const place = dialog.getByRole("button", { name: "Place on draft" });
  await expect(place).toBeEnabled();
  await dialog.getByText("Import folder…").click();
  await expect(place).toBeEnabled();
  await dialog.getByText("Import folder…").click();
  await expect(dialog.getByRole("alert")).toContainText("Imported 1 library");
  await expect(place).toBeDisabled();
  await expect(dialog.getByRole("button", { name: /Replacement.*Logic/ })).toBeVisible();
  await dialog.getByRole("button", { name: "Close", exact: true }).click();
  await expect(panel.getByRole("button", { name: /Replacement.*Logic/ })).toBeVisible();
  await expect(panel.getByRole("img", { name: "Symbol preview" })).toHaveCount(0);
});

test("edit properties, guard unsaved changes and export the new revision", async ({ page }) =>
{
  const panel = page.getByLabel("Component library panel");
  await panel.getByLabel("Find components").fill("gate");
  await panel.getByRole("button", { name: /Dual gate.*Logic/ }).click();
  await panel.getByRole("button", { name: "Library manager" }).click();
  const manager = page.getByRole("dialog", { name: "Library manager" });
  await manager.getByText("Edit library…").click();
  const dialog = page.getByRole("dialog", { name: "Edit library" });
  await dialog.getByLabel("Property value 1").fill("Q");
  await dialog.getByLabel("Remove property 2").click();
  await dialog.getByText("Add property").click();
  await dialog.getByLabel("Property name 2").fill("Manufacturer");
  await dialog.getByLabel("Property value 2").fill("Example Electronics");
  await dialog.getByText("KiCad source", { exact: true }).click();
  const discard = page.getByRole("dialog", { name: "Discard changes?" });
  await discard.getByRole("button", { name: "Cancel" }).click();
  await expect(dialog.getByLabel("Property value 2")).toHaveValue("Example Electronics");
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await dialog.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/library-editor.png" });
  }
  await dialog.getByText("Save changes").click();
  await expect(manager.getByRole("button", { name: /Dual gate.*Logic/ })).toHaveAttribute("aria-pressed", "true");
  expect(await page.evaluate(() => Reflect.get(window, "edits"))).toEqual([
    { library: "Logic", revision: 2_500_000, edit: { action: "replace", id: 2_500_100,
      text: '(symbol "Dual gate" (property "Reference" "U"))', fields: [
        { name: "Reference", value: "Q" }, { name: "Manufacturer", value: "Example Electronics" },
      ] } },
  ]);
  await manager.getByText("Export…").click();
  const file = page.getByRole("dialog", { name: "Export library" });
  await expect(file.getByRole("combobox", { name: "Export format" })).toHaveValue("kicad_sym");
  await file.getByText("Export…").click();
  await expect(manager.getByText("Exported to /exports/Logic.kicad_sym")).toBeVisible();
  expect(await page.evaluate(() => Reflect.get(window, "checks"))).toEqual([]);
  expect(await page.evaluate(() => Reflect.get(window, "libraryExports"))).toEqual([{ library: "Logic", revision: 3_001_000 }]);
  await manager.getByText("Edit library…").click();
  await expect(dialog.getByLabel("Property value 2")).toHaveValue("Example Electronics");
  await dialog.getByText("KiCad source", { exact: true }).click();
  const raw = dialog.getByLabel("KiCad definition");
  await raw.fill("incomplete");
  await dialog.getByText("Save changes").click();
  await expect(dialog.getByRole("alert")).toContainText("Invalid KiCad definition");
  await expect(raw).toHaveValue("incomplete");
  const source = '(symbol "CustomGate" (property "Reference" "U"))';
  await raw.fill(source);
  await dialog.getByText("Save changes").click();
  await manager.getByRole("button", { name: "Close", exact: true }).click();
  await expect(panel.getByRole("button", { name: /CustomGate.*Logic/ })).toHaveAttribute("aria-pressed", "true");
  expect(await page.evaluate(() => Reflect.get(window, "edits")[1].edit)).toEqual({
    action: "replace", id: 3_001_100, text: source,
  });
});

test("full-window component tabs share property drafts, settings and library save", async ({ page }) =>
{
  const panel = page.getByLabel("Component library panel");
  await panel.getByLabel("Find components").fill("gate");
  await panel.getByRole("button", { name: /Dual gate.*Logic/ }).click();
  await panel.getByRole("button", { name: "Library manager" }).click();
  const manager = page.getByRole("dialog", { name: "Library manager" });
  await manager.getByText("Edit library…").click();
  const editor = page.getByRole("dialog", { name: "Edit library" });
  const tab = (name: string) => editor.getByRole("tab", { name, exact: true });
  const code = editor.locator(".py-code textarea");
  const fields = [
    { name: "Reference", value: "Q" },
    { name: "VHDL", value: "library ieee;\nuse ieee.std_logic_1164.all;\n\nentity Gate is\n  port (a, b : in std_logic; y : out std_logic);\nend Gate;\n\narchitecture Logic of Gate is\nbegin\n  y <= a and b after 2 ns;\nend Logic;\n" },
    { name: "Verilog source", value: "module gate2(input a, b, output y);\n  assign y = a & b;\nendmodule\n" },
    { name: "Model", value: ".SUBCKT Buffer A Y\nE1 Y 0 A 0 1\n.ENDS Buffer\n" },
  ];
  await editor.getByLabel("Property value 1").fill("Q");
  for (const [i, field] of fields.entries()) {
    if (!i) { continue; }
    if (i > 1) { await editor.getByText("Add property").click(); }
    await editor.getByLabel("Property name " + (i + 1)).fill(field.name);
    if (i === 3) { await editor.getByLabel("Property value 4").fill(field.value); }
  }
  await tab("VHDL").click();
  await expect(code).toBeFocused();
  await code.fill(fields[1].value);
  await expect(editor.locator(".py-code pre[data-language=vhdl]")).toHaveJSProperty("textContent", fields[1].value);
  expect((await code.boundingBox())!.width).toBeGreaterThan(1250);
  expect((await code.boundingBox())!.height).toBeGreaterThan(700);
  await code.press("ControlOrMeta+,");
  const settings = page.getByRole("dialog", { name: "Editor settings" });
  await settings.getByLabel("Editor size").selectOption("20");
  await settings.getByText("Apply", { exact: true }).click();
  await expect(code).toHaveCSS("font-size", "20px");
  await expect(editor.locator(".py-code pre")).toHaveCSS("font-size", "20px");
  if (process.env.TIARA_CODE_SCREENSHOTS) {
    await page.screenshot({ path: process.env.TIARA_CODE_SCREENSHOTS + "/component-tab.png" });
  }
  await tab("VHDL").focus();
  await page.keyboard.press("ArrowRight");
  await expect(tab("Verilog source")).toBeFocused();
  await page.keyboard.press("Enter");
  await code.fill(fields[2].value);
  await tab("Model").click();
  await code.fill("");
  await expect(tab("Model")).toHaveAttribute("aria-selected", "true");
  await code.fill(fields[3].value);
  await expect(editor.locator(".py-code pre[data-language=spice]")).toHaveJSProperty("textContent", fields[3].value);
  await code.press("Escape");
  await expect(editor.getByLabel("Property value 2")).toHaveValue(fields[1].value);
  await expect(editor.getByLabel("Property value 3")).toHaveValue(fields[2].value);
  await page.setViewportSize({ width: 580, height: 480 });
  await tab("Verilog source").click();
  await expect(code).toHaveValue(fields[2].value);
  await expect(code).toHaveCSS("font-size", "20px");
  await expect(editor.getByText("Save changes")).toBeInViewport();
  await editor.getByText("Cancel", { exact: true }).click();
  await page.getByRole("dialog", { name: "Discard changes?" }).getByText("Cancel", { exact: true }).click();
  await expect(code).toHaveValue(fields[2].value);
  await code.press("ControlOrMeta+s");
  await expect(editor).toHaveCount(0);
  expect(await page.evaluate(() => Reflect.get(window, "edits")[0].edit.fields)).toEqual(fields);
  await manager.getByText("Edit library…").click();
  await tab("VHDL").click();
  await expect(code).toHaveCSS("font-size", "20px");
  await code.fill("  a <= b;");
  await code.press("Enter");
  await code.press("Tab");
  await expect(code).toHaveValue("  a <= b;\n      ");
  await editor.getByText("Cancel", { exact: true }).click();
  await page.getByRole("dialog", { name: "Discard changes?" }).getByRole("button", { name: "Discard changes", exact: true }).click();
  await expect(editor).toHaveCount(0);
  expect(await page.evaluate(() => Reflect.get(window, "edits").length)).toBe(1);
});

test("component source highlighting preserves all three languages through editing, saving and inspection", async ({ page }) =>
{
  const panel = page.getByLabel("Component library panel");
  await panel.getByLabel("Find components").fill("gate");
  await panel.getByRole("button", { name: /Dual gate.*Logic/ }).click();
  await panel.getByRole("button", { name: "Library manager" }).click();
  const manager = page.getByRole("dialog", { name: "Library manager" });
  await manager.getByText("Edit library…").click();
  const editor = page.getByRole("dialog", { name: "Edit library" });
  const field = (n: number) => editor.getByRole("textbox", { name: "Property value " + n, exact: true });
  const name = (n: number) => editor.getByLabel("Property name " + n, { exact: true });
  const languages = ["verilog", "vhdl", "spice"];
  const fields = [
    { name: "Reference", value: "U" },
    { name: "Verilog source", value: "module gate2(input a, b, output y);\n  assign y = a & b; // two inputs\nendmodule" },
    { name: "VHDL", value: "-- Propagation delay\ny <= a and b after 2 ns;" },
    { name: "SPICE model", value: ".SUBCKT Buffer A Y\nE1 Y 0 A 0 1\nR1 Y 0 10k\n.ENDS Buffer" },
  ];
  await expect(field(1)).toHaveValue("U");
  for (const [index, language] of languages.entries())
  {
    if (index > 0) { await editor.getByText("Add property").click(); }
    const row = fields[index + 1];
    await name(index + 2).fill(row.name);
    await field(index + 2).fill(row.value);
    const pre = editor.locator(`.source-editor pre[data-language="${language}"]`);
    await expect(pre).toHaveAttribute("aria-hidden", "true");
    await expect(pre).toHaveJSProperty("textContent", row.value);
    await expect(pre.locator("[data-token]").first()).toBeVisible();
  }
  await expect(editor.locator("pre[data-language]")).toHaveCount(3);
  const verilog = editor.locator('pre[data-language="verilog"]');
  const vhdl = editor.locator('pre[data-language="vhdl"]');
  const spice = editor.locator('pre[data-language="spice"]');
  await expect(verilog.locator('[data-token="keyword"]').first()).toHaveText("module");
  await expect(verilog.locator('[data-token="comment"]')).toHaveText("// two inputs");
  await expect(vhdl.locator('[data-token="number"]').first()).toContainText("2");
  await expect(spice.locator('[data-token="directive"]').first()).toContainText(".SUBCKT");
  await expect(spice.locator('[data-token="device"]').last()).toHaveText("R1");
  await expect(spice.locator('[data-token="number"]').last()).toHaveText("10k");
  expect(await verilog.locator('[data-token="keyword"]').first().evaluate(span => getComputedStyle(span).color))
    .not.toBe(await verilog.evaluate(pre => getComputedStyle(pre).color));
  if (process.env.TIARA_MACRO_SCREENSHOTS)
  {
    await page.setViewportSize({ width: 1440, height: 1080 });
    await field(1).focus();
    await editor.screenshot({ path: process.env.TIARA_MACRO_SCREENSHOTS + "/syntax-metadata.png" });
  }

  await page.emulateMedia({ forcedColors: "active" });
  await expect(verilog).toBeHidden();
  await expect(field(2)).toHaveValue(fields[1].value);
  expect(await field(2).evaluate(input => getComputedStyle(input).webkitTextFillColor)).not.toBe("rgba(0, 0, 0, 0)");
  await page.emulateMedia({ forcedColors: "none" });
  await expect(verilog).toBeVisible();
  // An untyped property can still contain a recognizable design.
  await name(2).fill("Implementation");
  await expect(verilog).toHaveJSProperty("textContent", fields[1].value);
  await name(2).fill(fields[1].name);
  fields[1].value = fields[1].value.replace("endmodule", '  initial $display("<em>A & B</em>");\nendmodule\n');
  await field(2).fill(fields[1].value);
  await expect(verilog.locator('[data-token="string"]')).toHaveText('"<em>A & B</em>"');
  await expect(verilog.locator("em")).toHaveCount(0);
  await field(2).press("ControlOrMeta+a");
  await expect(field(2)).toHaveJSProperty("selectionStart", 0);
  await expect(field(2)).toHaveJSProperty("selectionEnd", fields[1].value.length);
  await editor.getByText("Save changes").click();
  await expect(editor).toHaveCount(0);
  expect(await page.evaluate(() => Reflect.get(window, "edits")[0].edit.fields)).toEqual(fields);
  for (const [index, language] of languages.entries())
  {
    const readOnly = manager.locator(`pre[data-language="${language}"]`);
    await expect(readOnly).toHaveJSProperty("textContent", fields[index+1].value);
    await expect(readOnly.locator("em")).toHaveCount(0);
    await expect(readOnly.locator("[data-token]").first()).toBeVisible();
    // Exercise the copy handler across token boundaries without changing
    // the desktop clipboard. Chromium drops the last newline by default.
    const copied = await readOnly.evaluate(pre =>
    {
      const range = document.createRange();
      range.selectNodeContents(pre);
      const selection = window.getSelection()!;
      selection.removeAllRanges();
      selection.addRange(range);
      const clipboardData = new DataTransfer();
      const event = new ClipboardEvent("copy", { bubbles: true, cancelable: true, clipboardData });
      return pre.dispatchEvent(event) ? selection.toString() : clipboardData.getData("text/plain");
    });
    expect(copied).toBe(fields[index+1].value);
  }
  await manager.getByText("Edit library…").click();
  for (const [index, row] of fields.entries()) { await expect(field(index+1)).toHaveValue(row.value); }
});

test("create, duplicate and delete components, then rename a saved library", async ({ page }) =>
{
  const panel = page.getByLabel("Component library panel");
  const group = panel.getByLabel("Component group");
  await group.selectOption({ label: "Instruments" });
  await expect(panel.getByText("Edit library…")).toHaveCount(0);
  await panel.getByRole("button", { name: "Library manager" }).click();
  const manager = page.getByRole("dialog", { name: "Library manager" });
  const libraries = manager.getByRole("combobox", { name: "Library", exact: true });
  await expect(manager.getByText("Export…")).toBeDisabled();
  await libraries.selectOption("Outputs");
  await manager.getByText("Edit library…").click();
  const editor = page.getByRole("dialog", { name: "Edit library" });
  await editor.getByRole("button", { name: "Buffer" }).click();
  await expect(editor.getByText("Delete…")).toBeDisabled();
  await editor.getByText("New component").click();
  const raw = editor.getByLabel("KiCad definition");
  await expect(raw).toHaveValue(/NewComponent_1_1/);
  const template = await raw.inputValue();
  await raw.fill(template.replaceAll("NewComponent", "Driver"));
  await editor.getByText("Add component").click();
  await expect(manager.getByRole("button", { name: /Driver.*Outputs/ })).toHaveAttribute("aria-pressed", "true");
  await manager.getByText("Edit library…").click();
  await editor.getByText("Duplicate", { exact: true }).click();
  await expect(editor.getByText("Add component")).toBeDisabled();
  await raw.fill((await raw.inputValue()).replaceAll("Driver", "Amplifier"));
  await editor.getByText("Add component").click();
  await expect(manager.getByRole("button", { name: /Amplifier.*Outputs/ })).toHaveAttribute("aria-pressed", "true");
  await manager.getByText("Edit library…").click();
  await editor.getByText("Delete…").click();
  const confirm = page.getByRole("dialog", { name: "Delete component" });
  await confirm.getByRole("button", { name: "Cancel" }).click();
  await editor.getByText("Delete…").click();
  await confirm.getByRole("button", { name: "Delete component", exact: true }).click();
  await expect(manager.getByRole("button", { name: /Driver.*Outputs/ })).toBeVisible();
  await expect(manager.getByRole("button", { name: /Amplifier.*Outputs/ })).toHaveCount(0);
  await manager.getByText("Edit library…").click();
  await editor.getByText("Rename library").click();
  await editor.getByLabel("Library name").fill("Output stages");
  await editor.getByText("Save name").click();
  await expect(libraries).toHaveValue("Output stages");
  await manager.getByRole("button", { name: "Close", exact: true }).click();
  await expect(group).toHaveValue("library:Output stages");
  await expect(panel.getByRole("button", { name: /Driver.*Output stages/ })).toBeVisible();
});

test("KiCad to DDB requires a current conversion check and explicit acceptance of losses", async ({ page }) =>
{
  const panel = page.getByLabel("Component library panel");
  await panel.getByLabel("Component group").selectOption({ label: "Logic" });
  await panel.getByRole("button", { name: "Library manager" }).click();
  const manager = page.getByRole("dialog", { name: "Library manager" });
  await manager.getByText("Export…").click();
  const dialog = page.getByRole("dialog", { name: "Export library" });
  const format = dialog.getByRole("combobox", { name: "Export format" });
  const submit = dialog.getByRole("button", { name: "Export…" });
  const accept = dialog.getByRole("checkbox", { name: "I accept the listed losses" });
  await format.selectOption("ddb");
  await expect(dialog.getByText("Checking conversion…")).toBeVisible();
  await expect(submit).toBeDisabled();
  await format.selectOption("kicad_sym");
  await page.evaluate(() => Reflect.get(window, "finishCheck")());
  await expect(dialog.getByText("Outdated warning")).toHaveCount(0);
  await expect(submit).toBeEnabled();
  await format.selectOption("ddb");
  await expect(dialog.getByText(/102 symbols to export/)).toBeVisible();
  await expect(dialog.getByText("Alternate body styles will be omitted.")).toBeVisible();
  await expect(submit).toBeDisabled();
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await dialog.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/library-export.png" });
  }
  await accept.check();
  await expect(submit).toBeEnabled();
  await format.selectOption("kicad_sym");
  await format.selectOption("ddb");
  await expect(accept).not.toBeChecked();
  await expect(submit).toBeDisabled();
  await accept.check();
  await page.evaluate(() => Reflect.set(window, "revisionChanged", true));
  await submit.click();
  await expect(dialog.getByRole("alert")).toContainText("Library changed");
  await expect(submit).toBeDisabled();
  await expect(accept).toHaveCount(0);
  expect(await page.evaluate(() => Reflect.get(window, "libraryExports"))).toEqual([]);
  await page.evaluate(() => Reflect.set(window, "revisionChanged", false));
  await dialog.getByRole("button", { name: "Check again" }).click();
  await expect(accept).not.toBeChecked();
  await expect(submit).toBeDisabled();
  await accept.check();
  await submit.click();
  await expect(manager.getByText("Exported to /exports/Logic.ddb")).toBeVisible();
  expect(await page.evaluate(() => Reflect.get(window, "checks"))).toEqual(
    Array(4).fill({ library: "Logic", revision: 2_500_000, format: "ddb" }));
  expect(await page.evaluate(() => Reflect.get(window, "libraryExports"))).toEqual([
    { library: "Logic", revision: 2_500_000, format: "ddb", acceptLoss: true },
  ]);
});

test("switch a pending KiCad to DDB export to SchLib and confirm the current warnings", async ({ page }) =>
{
  const panel = page.getByLabel("Component library panel");
  await panel.getByLabel("Component group").selectOption({ label: "Logic" });
  await panel.getByRole("button", { name: "Library manager" }).click();
  await page.getByRole("dialog", { name: "Library manager" }).getByText("Export…").click();
  const dialog = page.getByRole("dialog", { name: "Export library" });
  const format = dialog.getByLabel("Export format");
  await expect(format.locator("option")).toHaveText([
    "KiCad symbol library (.kicad_sym) · Saved format", "TINA symbol library (.ddb)", "Altium schematic library (.SchLib)",
  ]);
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await dialog.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/library-export-formats.png" });
  }
  await format.selectOption("ddb");
  await expect(dialog.getByText("Checking conversion…")).toBeVisible();
  await format.selectOption("schlib");
  await expect(dialog.getByText(/SchLib copy contains schematic symbols only/)).toBeVisible();
  await page.evaluate(() => Reflect.get(window, "finishCheck")());
  await expect(dialog.getByText("Outdated warning")).toHaveCount(0);
  const submit = dialog.getByRole("button", { name: "Export…" });
  await expect(submit).toBeDisabled();
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await dialog.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/altium-library-export.png" });
  }
  await dialog.getByRole("checkbox").check();
  await submit.click();
  await expect(page.getByText("Exported to /exports/Logic.schlib")).toBeVisible();
  expect(await page.evaluate(() => Reflect.get(window, "libraryExports"))).toEqual([
    { library: "Logic", revision: 2_500_000, format: "schlib", acceptLoss: true },
  ]);
});

for (const suffix of ["SchLib", "IntLib"])
{
  test("Altium " + suffix + " imports symbols, backs up the native file and only converts with intact pins", async ({ page }) =>
  {
    const library = "Logic." + suffix;
    await page.evaluate(suffix => Reflect.set(window, "altiumImport", suffix), suffix);
    const panel = page.getByLabel("Component library panel");
    await panel.getByRole("button", { name: "Library manager" }).click();
    const manager = page.getByRole("dialog", { name: "Library manager" });
    await expect(manager.getByText(/Altium .SchLib and .IntLib files/)).toBeVisible();
    await manager.getByText("Import file…").click();
    const label = library + " (Altium " + suffix + ")";
    await expect(manager.getByLabel("Library", { exact: true }).locator("option:checked")).toHaveText(label);
    await expect(manager.getByText("Edit library…")).toHaveCount(0);
    await expect(manager.getByText(/Only the original file preserves native models and footprints/)).toBeVisible();
    await expect(manager.getByRole("button", { name: "Place on draft" })).toBeEnabled();
    const file = page.getByRole("dialog", { name: "Export library" });
    const target = file.getByLabel("Export format");
    const submit = file.getByRole("button", { name: "Export…" });
    if (suffix === "IntLib" && process.env.TIARA_TEXT_SCREENSHOTS)
    {
      await manager.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/altium-library-manager.png" });
    }
    await manager.getByText("Export…").click();
    await expect(target).toHaveValue(suffix.toLowerCase());
    await expect(target.locator("option")).toHaveCount(2);
    await submit.click();
    await expect(manager.getByText("Exported to /exports/" + library, { exact: true })).toBeVisible();
    await manager.getByText("Export…").click();
    await page.evaluate(() => Reflect.set(window, "unsafePins", true));
    await target.selectOption("kicad_sym");
    await expect(file.getByRole("alert")).toContainText("Cannot preserve all pin numbers");
    await expect(submit).toBeDisabled();
    await expect(file.getByRole("checkbox")).toHaveCount(0);
    await page.evaluate(() => Reflect.set(window, "unsafePins", false));
    await file.getByText("Check again").click();
    await expect(file.getByText(/Embedded models and footprints are omitted/)).toBeVisible();
    await expect(submit).toBeDisabled();
    await file.getByRole("checkbox").check();
    await submit.click();
    await expect(manager.getByText("Exported to /exports/" + library + ".kicad_sym")).toBeVisible();
    expect(await page.evaluate(() => Reflect.get(window, "libraryExports"))).toEqual([
      { library, revision: 3_000_001 },
      { library, revision: 3_000_001, format: "kicad_sym", acceptLoss: true },
    ]);
    await manager.getByRole("button", { name: "Close", exact: true }).click();
    await panel.getByLabel("Component group").selectOption({ label });
    await panel.getByRole("button", { name: /Dual gate/ }).click();
    await expect(panel.getByRole("button", { name: "Place symbol" })).toBeEnabled();
    await panel.getByText("Inspect…").click();
    await manager.getByText("Remove library…").click();
    const confirm = page.getByRole("dialog", { name: "Remove symbol library" });
    await expect(confirm).toContainText("Remove the saved Altium " + suffix);
    await confirm.getByRole("button", { name: "Remove library", exact: true }).click();
    await expect(manager.getByLabel("Library", { exact: true }).locator('option[value="' + library + '"]')).toHaveCount(0);
    expect(await page.evaluate(() => Reflect.get(window, "edits"))).toEqual([]);
  });
}
