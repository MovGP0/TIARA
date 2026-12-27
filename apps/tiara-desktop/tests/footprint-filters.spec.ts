import { expect, test } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot } from "../src/types";

test("symbol footprint filters intersect text search and reset pagination", async ({ page }) =>
{
  await mockTauri(page, ({ empty, analysis }) =>
  {
    const symbol = { id: 0, name: "Bank", library: "Switch", kind: "symbol" };
    const unrestricted = { ...symbol, id: 103, name: "Plain" };
    const rows = Array.from({ length: 101 }, (_, i) =>
      ({ id: i + 1, name: "DIP-" + i, library: "Demo", kind: "footprint" }));
    const other = { id: 102, name: "Header", library: "Demo", kind: "footprint" };
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        if (command === "analysis_status") { return analysis; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "symbol_libraries") { return []; }
        if (command === "add_part_library") { return symbol.id; }
        if (command === "find_library_parts")
        {
          if (!args.footprintsOnly) { return { rows: [symbol, unrestricted], total: 2 }; }
          const list = args.filterSymbol === 0 ? rows : [other, ...rows];
          const hits = list.filter(entry => entry.name.includes(String(args.query)));
          const start = Number(args.offset);
          return { rows: hits.slice(start, start + 100), total: hits.length };
        }
        if (command === "library_part")
        {
          const data = {
            name: args.id === 0 ? symbol.name : unrestricted.name,
            fields: args.id === 0 ? [{ name: "ki_fp_filters", value: "Demo:DIP-*" }] : [],
            body_styles: ["Standard"], pins: [], on_board: true,
            artwork: { graphics: [], show_names: true, show_numbers: true, name_offset_nm: 0 },
          };
          return { asset: { kind: "symbol", data }, links: [], footprint_id: null, footprint_check: null };
        }
        return structuredClone(empty);
      },
    } });
  }, { empty: emptySnapshot, analysis: emptyAnalysis });
  await page.goto("/");
  await page.getByRole("button", { name: "Parts library", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Library manager" });
  await dialog.getByText("Import file…").click();
  await dialog.getByText("Compare footprint…").click();
  const picker = dialog.locator(".pad-picker");
  const toggle = picker.getByRole("checkbox", { name: "Use symbol filters" });
  await expect(toggle).toBeChecked();
  await expect(picker.getByText("Demo:DIP-*", { exact: true })).toBeVisible();
  await expect(picker.getByText("1–100 of 101")).toBeVisible();
  await picker.getByText("Next footprints").click();
  await expect(picker.getByText("101–101 of 101")).toBeVisible();
  await toggle.uncheck();
  await expect(picker.getByText("1–100 of 102")).toBeVisible();
  const query = picker.getByLabel("Search footprints");
  await query.fill("Header");
  await expect(picker.locator(".pad-options button")).toHaveText("Demo:Header");
  await toggle.check();
  await expect(picker.getByText(/No loaded footprints match/)).toBeVisible();
  await expect(query).toHaveValue("Header");
  await query.fill("DIP-100");
  await expect(picker.locator(".pad-options button")).toHaveText("Demo:DIP-100");
  await dialog.locator(".parts-index").getByText("Plain").click();
  await dialog.getByText("Compare footprint…").click();
  await expect(toggle).toHaveCount(0);
  await expect(query).toHaveValue("");
  await expect(picker.getByText("1–100 of 102")).toBeVisible();
  await expect(picker.getByText("Demo:Header")).toBeVisible();
});
