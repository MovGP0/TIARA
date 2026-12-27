import { expect, test } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot } from "../src/types";

test("import TINA symbols and catalogue, inspect unresolved records and export in native formats", async ({ page }) =>
{
  await mockTauri(page, ({ empty, analysis }) =>
  {
    const libraries = [
      { name: "Devices.ddb", format: "ddb", revision: 1_000_100, count: 1, edited: false },
      { name: "Devices.tld", format: "tld", revision: 1_000_200, count: 2, edited: false },
    ];
    const saved: typeof libraries = [];
    const rows = [
      { id: 1_000_100, name: "Buffer", library: "Devices.ddb", kind: "symbol" },
      { id: 1_000_200, name: "High speed buffer", library: "Devices.tld", kind: "symbol" },
      { id: 1_000_201, name: "Unresolved buffer", library: "Devices.tld", kind: "symbol" },
    ];
    const pin = { electrical: "input", shape: "line", hidden: false, position_nm: [-6000000,0], angle: 0,
      length_nm: 2000000, number_size_nm: 700000, name_size_nm: 700000, style: 0, unit: 1 };
    const artwork = { show_names: true, show_numbers: true, name_offset_nm: 1800000, graphics: [
      { unit: 0, style: 0, stroke: { width_nm: 120000, pattern: "default", color: null }, fill: { kind: "none" },
        geometry: { kind: "polyline", points: [[-4000000,3500000], [4000000,0], [-4000000,-3500000], [-4000000,3500000]] } },
    ] };
    const edits: string[] = [];
    Object.assign(window, { isTauri: true, edits, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        if (command === "analysis_status") { return analysis; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "symbol_libraries") { return [...saved]; }
        if (command === "add_part_library")
        {
          if (args.folder) { throw new Error("Choose an individual file."); }
          const library = libraries[saved.length];
          saved.push(library);
          return library.revision;
        }
        if (command === "find_library_parts")
        {
          const hits = rows.filter(row => !args.footprintsOnly && saved.some(item => item.name === row.library)
            && (!args.library || args.library === row.library) && row.name.toLowerCase().includes(String(args.query).toLowerCase()));
          return { rows: hits, total: hits.length };
        }
        if (command === "library_part")
        {
          const part = rows.find(row => row.id === args.id)!;
          const missing = part.id === 1_000_201;
          return { library: part.library, footprint_id: null, links: [], asset: { kind: "symbol", data: {
            name: part.name, fields: [{ name: "Device", value: missing ? "External" : "Buffer" }],
            artwork: missing ? { ...artwork, graphics: [] } : artwork, body_styles: ["Standard"], simulation: null,
            pins: missing ? [] : [
              { ...pin, name: "A", number: "1" },
              { ...pin, name: "Y", number: "2", electrical: "output", position_nm: [6000000,0], angle: 180 },
            ],
          } } };
        }
        if (command === "preview_library_conversion")
        {
          if (args.format !== "kicad_sym") { throw new Error("Invalid destination format"); }
          if (args.library === "Devices.tld") { throw new Error("Cannot convert an unresolved catalogue entry."); }
          return { count: 1, warnings: [] };
        }
        if (command === "export_symbol_library" || command === "remove_symbol_library")
        {
          const index = saved.findIndex(item => item.name === args.library && item.revision === args.revision);
          if (index < 0) { throw new Error("Stale revision"); }
          if (command === "export_symbol_library")
          {
            if (args.format === "kicad_sym" && args.acceptLoss === false) { return "/copies/Devices.kicad_sym"; }
            if ("format" in args || "acceptLoss" in args) { throw new Error("Unexpected native conversion"); }
            return "/copies/" + saved[index].name;
          }
          saved.splice(index, 1);
          return;
        }
        if (command === "library_definition" || command === "change_symbol_library") { edits.push(command); }
        return structuredClone(empty);
      },
    } });
  }, { empty: emptySnapshot, analysis: emptyAnalysis });
  await page.goto("/");
  const panel = page.getByLabel("Component library panel");
  await panel.getByRole("button", { name: "Library manager" }).click();
  const manager = page.getByRole("dialog", { name: "Library manager" });
  const group = manager.getByRole("combobox", { name: "Library", exact: true });
  const place = manager.getByRole("button", { name: "Place on draft" });
  await expect(manager.getByText(/Import the referenced DDB files before the TLD/)).toBeVisible();
  for (const format of ["ddb", "tld"])
  {
    await manager.getByText("Import file…").click();
    await expect(group).toHaveValue("Devices." + format);
    await expect(group.locator("option:checked")).toHaveText(`Devices.${format} (TINA ${format.toUpperCase()})`);
    await expect(manager.getByText("Edit library…")).toHaveCount(0);
    await expect(manager.getByText(/Export in the original/)).toBeVisible();
    await expect(place).toBeEnabled();
    await manager.getByText("Export…").click();
    const file = page.getByRole("dialog", { name: "Export library" });
    const target = file.getByRole("combobox", { name: "Export format" });
    await expect(target).toHaveValue(format);
    await target.selectOption("kicad_sym");
    const submit = file.getByRole("button", { name: "Export…" });
    if (format === "ddb")
    {
      await expect(file.getByText(/1 symbol to export/)).toBeVisible();
      await expect(file.getByRole("checkbox")).toHaveCount(0);
      await submit.click();
      await expect(manager.getByText("Exported to /copies/Devices.kicad_sym")).toBeVisible();
      await manager.getByText("Export…").click();
      await expect(target).toHaveValue("ddb");
    }
    else
    {
      await expect(file.getByRole("alert")).toContainText("unresolved catalogue entry");
      await expect(submit).toBeDisabled();
      await target.selectOption("tld");
    }
    await submit.click();
    await expect(manager.getByText("Exported to /copies/Devices." + format)).toBeVisible();
  }
  await manager.getByRole("button", { name: /Unresolved buffer/ }).click();
  await expect(place).toBeDisabled();
  await expect(manager.getByText(/No matching DDB symbol/)).toBeVisible();
  await expect(manager.getByText("External", { exact: true })).toBeVisible();
  await manager.getByRole("button", { name: /High speed buffer/ }).click();
  await expect(place).toBeEnabled();
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await manager.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/tina-library-manager.png" });
  }
  await manager.getByRole("button", { name: "Close", exact: true }).click();
  await panel.getByLabel("Component group").selectOption({ label: "Devices.tld (TINA TLD)" });
  await panel.getByLabel("Find components").fill("unresolved");
  await panel.getByRole("button", { name: /Unresolved buffer/ }).click();
  await expect(panel.getByRole("button", { name: "Place symbol" })).toBeDisabled();
  await panel.getByText("Inspect…").click();
  await manager.getByText("Remove library…").click();
  const confirm = page.getByRole("dialog", { name: "Remove symbol library" });
  await expect(confirm.getByText(/Remove the saved TINA TLD library/)).toBeVisible();
  await confirm.getByRole("button", { name: "Remove library", exact: true }).click();
  await expect(group).toHaveValue("");
  await expect(group.locator('option[value="Devices.ddb"]')).toHaveCount(1);
  await expect(group.locator('option[value="Devices.tld"]')).toHaveCount(0);
  expect(await page.evaluate(() => Reflect.get(window, "edits"))).toEqual([]);
});
