import { expect, test, type Page } from "@playwright/test";
import { emptyAnalysis } from "../src/analysis";
import type { Footprint, Pin, Row, SymbolPart } from "../src/parts/types";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

// Native import converts a legacy pair to ordinary saved KiCad symbols.
// The .mod file and table entries use the separate session ID space.
async function open(page: Page, files: string[])
{
  await mockTauri(page, ({ empty, analysis, files }) =>
  {
    const revision = 2_500_000;
    const saved: Row[] = [];
    const session: Row[] = [];
    const alias = "DLV-2";
    const fields = [{ name: "Description", value: "Dual differential line receiver" },
      { name: "ki_keywords", value: "balanced low-voltage" }, { name: "Datasheet", value: "docs/DLV-2.pdf" }];
    const pin = (unit: number, index: number, name: string): Pin => ({
      unit, style: 1, number: String(4 * (unit - 1) + index + 1), name,
      electrical: ["input", "input", "output", "passive"][index], shape: "line", hidden: false,
      position_nm: [index < 2 ? -7620000 : 7620000, index % 2 ? -1270000 : 1270000],
      angle: index < 2 ? 0 : 180, length_nm: 2540000, number_size_nm: 900000, name_size_nm: 900000,
    });
    const symbol: SymbolPart = { name: alias, fields, body_styles: ["Default"], simulation: null,
      include_in_bom: true, on_board: true, exclude_from_sim: false,
      pins: [1, 2].flatMap(unit => ["IN+", "IN−", "OUT", "REF"].map((name, i) => pin(unit, i, name))),
      artwork: { show_names: true, show_numbers: true, name_offset_nm: 500000, graphics: [
        { unit: 0, style: 0, stroke: { width_nm: 152400, pattern: "default", color: null }, fill: { kind: "none" },
          geometry: { kind: "rectangle", start: [-5080000, 2540000], end: [5080000, -2540000] } },
      ] } };
    const footprint: Footprint = { name: "DIP-8", description: "Through-hole socket, 7.62 mm row spacing",
      tags: "dual inline", layer: "F.Cu", fields: [],
      pads: Array.from({ length: 8 }, (_, i) => ({
        number: String(i + 1), kind: "thru_hole", shape: i === 0 ? "rect" : "oval", size_mm: [2, 1.6],
        angle: 0, position_mm: [i < 4 ? 0 : 7.62, (i < 4 ? i : 7 - i) * 2.54],
        drill_mm: [0.8, 0.8], layers: ["*.Cu", "*.Mask"],
      })),
      models: [{ path: "models/DIP-8.wrl", offset_mm: [0, 0, 0], rotation_deg: [0, 0, 90], scale: [1, 1, 1],
        opacity: 1, visible: true }] };
    function importFile(file?: string)
    {
      if (file === "sym-lib-table" || file === "fp-lib-table")
      {
        const id = session.length;
        session.push({ id, kind: "source", library: file, name: file === "sym-lib-table" ? "Logic" : "Sockets" });
        return id;
      }
      if (file === "Logic.lib" || file === "Logic.dcm")
      {
        saved.push({ id: revision, name: "DualReceiver", library: "Logic", kind: "symbol" },
          { id: revision + 1, name: alias, library: "Logic", kind: "symbol" });
        return revision;
      }
      if (file === "Sockets.mod")
      {
        const id = session.length;
        session.push({ id, name: footprint.name, library: "Sockets", kind: "footprint" });
        return id;
      }
      throw new Error("Expected a legacy KiCad library file.");
    }
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        switch (command)
        {
          case "analysis_status": return analysis;
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          case "add_part_library": {
            if (args.folder !== false) { throw new Error("Use the file picker."); }
            if (args.source == null) { return importFile(files.shift()); }
            const source = session[Number(args.source)];
            if (source?.kind !== "source") { throw new Error("Select a table entry."); }
            return importFile(source.library === "sym-lib-table" ? "Logic.lib" : "Sockets.mod");
          }
          case "symbol_libraries": return saved.length ? [{ name: "Logic", revision, count: saved.length,
            edited: false, format: "kicad_sym" }] : [];
          case "find_library_parts": {
            const terms = String(args.query).toLowerCase().split(/\s+/);
            const rows = [...session, ...saved].filter(row => {
              if (args.symbolsOnly && row.kind !== "symbol" || args.footprintsOnly && row.kind !== "footprint" ||
                args.library && args.library !== row.library) { return false; }
              const metadata = row.name === alias ? fields.map(f => f.value).join(" ") : row.kind === "footprint" ? footprint.tags : "";
              return terms.every(term => [row.library, row.name, metadata].join(" ").toLowerCase().includes(term));
            });
            return { rows, total: rows.length };
          }
          case "library_part": {
            const row = [...session, ...saved].find(item => item.id === args.id)!;
            const symbols = row.library === "sym-lib-table";
            const data = row.kind === "source" ? [{ nickname: row.name, plugin: "Legacy", enabled: true, hidden: false,
              description: "Legacy KiCad library", options: "", uri: symbols ? "Logic.lib" : "Sockets.mod" }, symbols ? "symbol" : "footprint"]
              : row.kind === "footprint" ? footprint : row.name === alias ? symbol : { ...symbol, name: row.name, fields: [] };
            return { library: row.library, asset: { kind: row.kind, data }, footprint_id: null, links: [] };
          }
          case "library_definition":
            if (args.id !== revision + 1) { throw new Error("Expected the alias."); }
            return { text: '(symbol "DLV-2" (property "Description" "Dual differential line receiver"))', fields };
          case "compare_library_footprint":
            if (args.symbol !== revision + 1 || session[Number(args.footprint)]?.kind !== "footprint")
            { throw new Error("Expected the saved alias and the session footprint."); }
            return { library: "Sockets", name: footprint.name, check: { pin_numbers: 8, copper_numbers: 8,
              unnumbered_pins: 0, unnumbered_copper: 0, missing: [], extra: [], ambiguous: [], non_copper: [],
              mapping: footprint.pads.map(({ number }, index) => ({ number, indices: [index], reserved: false })) } };
          case "place_library_part": Reflect.set(window, "legacyPlacement", args); break;
        }
        return structuredClone(empty);
      },
    } });
  }, { empty: emptySnapshot, analysis: emptyAnalysis, files });
  await page.goto("/");
  await page.getByLabel("Component library panel").getByRole("button", { name: "Library manager" }).click();
  return page.getByRole("dialog", { name: "Library manager" });
}

for (const extension of ["lib", "dcm"])
test(`legacy .${extension} reveals an editable library, searchable alias metadata and unit placement`, async ({ page }) =>
{
  const manager = await open(page, ["Logic." + extension]);
  await expect(manager.getByText(/select the .lib file or its matching .dcm/)).toBeVisible();
  await expect(manager.getByText(/New Macro Wizard for SPICE .lib/)).toBeVisible();
  await manager.getByText("Import file…").click();
  await expect(manager.getByLabel("Library", { exact: true })).toHaveValue("Logic");
  await expect(manager.getByText("DualReceiver", { exact: true }).first()).toBeVisible();
  await manager.getByLabel("Search parts").fill("balanced receiver");
  await expect(manager.getByText("1–1 of 1")).toBeVisible();
  await manager.getByRole("button", { name: /DLV-2.*Logic/ }).click();
  await expect(manager.getByText("docs/DLV-2.pdf")).toBeVisible();
  await manager.getByText("Edit library…").click();
  const editor = page.getByRole("dialog", { name: "Edit library" });
  await expect(editor.getByLabel("Property value 1")).toHaveValue("Dual differential line receiver");
  await editor.getByText("KiCad source", { exact: true }).click();
  await expect(editor.getByLabel("KiCad definition")).toHaveValue(/^\(symbol "DLV-2"/);
  await editor.getByRole("button", { name: "Cancel", exact: true }).click();
  await manager.getByText("Export…").click();
  const file = page.getByRole("dialog", { name: "Export library" });
  await expect(file.getByLabel("Export format")).toHaveValue("kicad_sym");
  await file.getByRole("button", { name: "Cancel", exact: true }).click();
  await manager.getByRole("combobox", { name: "Unit", exact: true }).selectOption("2");
  await expect(manager.locator('[data-library-pin="5"]')).toBeVisible();
  await expect(manager.locator('[data-library-pin="1"]')).toHaveCount(0);
  if (extension === "dcm" && process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await manager.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/legacy-symbol.png" });
  }
  await manager.getByText("Place on draft").click();
  await page.locator(".schematic").click({ position: { x: 140, y: 150 } });
  await expect.poll(() => page.evaluate(() => Reflect.get(window, "legacyPlacement")))
    .toMatchObject({ id: 2_500_001, unit: 2, style: 1 });
});

for (const tables of [false, true])
test(`compare a legacy .mod footprint with the alias package via ${tables ? "Legacy library table entries" : "file import"}`, async ({ page }) =>
{
  const manager = await open(page, tables ? ["sym-lib-table", "fp-lib-table"] : ["Logic.lib", "Sockets.mod"]);
  const load = async () => {
    await manager.getByText("Import file…").click();
    if (tables)
    {
      await expect(manager.getByText("Legacy", { exact: true })).toBeVisible();
      await manager.getByRole("button", { name: "Load library" }).click();
    }
  };
  await expect(manager.getByText(/legacy .mod library/)).toBeVisible();
  await load();
  await manager.getByRole("button", { name: /DLV-2.*Logic/ }).click();
  await manager.getByText("Compare footprint…").click();
  await expect(manager.getByText(/.kicad_mod, .mod or .fpl/)).toBeVisible();
  await load();
  await expect(manager.getByRole("heading", { name: "DIP-8" })).toBeVisible();
  await expect(manager.getByText("Place on draft")).toBeDisabled();
  await expect(manager.getByText("Edit library…")).toBeDisabled();
  await expect(manager.getByLabel("Library", { exact: true }).getByRole("option")).toHaveCount(2);
  await expect(manager.getByRole("img", { name: "Pad locations" }).locator("g")).toHaveCount(8);
  await expect(manager.getByText("models/DIP-8.wrl")).toBeVisible();
  await expect(manager.locator("dd").filter({ hasText: /X 7.62 mm, Y 2.54 mm.*Drill Ø0.8 mm/ })).toHaveCount(1);
  if (!tables && process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await manager.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/legacy-footprint.png" });
  }
  await manager.getByRole("button", { name: /DLV-2.*Logic/ }).click();
  await manager.getByText("Compare footprint…").click();
  await manager.getByLabel("Search footprints").fill("inline");
  await manager.getByRole("button", { name: "Sockets:DIP-8" }).click();
  await expect(manager.getByText("Pin and pad numbers match")).toBeVisible();
  await expect(manager.getByText(/8 pin numbers · 8 copper pad numbers/)).toBeVisible();
  await manager.getByText("View candidate").click();
  await expect(manager.getByRole("heading", { name: "DIP-8" })).toBeVisible();
});
