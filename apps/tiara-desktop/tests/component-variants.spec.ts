import { expect, test, type Page } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot } from "../src/types";
import { WORKBENCH_LAYOUT_KEY } from "../src/workbenchLayout";

test.beforeEach(async ({ page }) =>
{
  await mockTauri(page, ({ empty, analysis, key }) =>
  {
    localStorage.setItem(key, JSON.stringify({ sizes: { left: 240 } }));
    Object.defineProperty(navigator, "clipboard", { value: {
      writeText: async (text: string) => Reflect.set(window, "copiedMetadata", text),
    } });
    const symbols = ["Dual cell", "Missing link", "Supply rail"].map((name, i) =>
      ({ name, library: "Logic", id: 2_000_000 + i, kind: "symbol" }));
    const packages = ["Quad-A", "Quad-B", "Quad-short"].map((name, id) =>
      ({ name, library: "Demo", id, kind: "footprint" }));
    const numbers = [[1,2,3,4], [4,3,2,1], [1,2]];
    const compare = (id: number) => ({
      ...packages[id], check: {
        pin_numbers: 4, copper_numbers: numbers[id].length, unnumbered_pins: 0, unnumbered_copper: 0,
        missing: id === 2 ? ["3", "4"] : [], extra: [], ambiguous: [], non_copper: [],
        mapping: id === 2 ? null : numbers[id].map((n, i) => ({ number: String(n), indices: [i], reserved: false })),
      },
    });
    const details: number[] = [];
    const placements: unknown[] = [];
    let firstUnit: object | undefined;
    let draft: object = empty;
    Object.assign(window, { isTauri: true, details, placements, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        if (command === "analysis_status") { return analysis; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "symbol_libraries") { return [{ name: "Logic", count: 3, revision: symbols[0].id, edited: false }]; }
        if (command === "find_library_parts")
        {
          if (args.footprintsOnly) { Reflect.set(window, "filterSymbol", args.filterSymbol); }
          const rows = (args.footprintsOnly ? packages : symbols)
            .filter(row => row.name.toLowerCase().includes(String(args.query).toLowerCase()));
          return { rows, total: rows.length };
        }
        if (command === "compare_library_footprint")
        {
          if (args.symbol !== symbols[0].id) { throw new Error("Wrong comparison symbol"); }
          return compare(Number(args.footprint));
        }
        if (command === "library_part")
        {
          const id = Number(args.id);
          details.push(id);
          if (packages[id])
          {
            if (id === 1 && Reflect.get(window, "pausePreview"))
            {
              await new Promise<void>(resolve => Reflect.set(window, "resumePreview", resolve));
            }
            const pads = numbers[id].map(n => ({ number: String(n), kind: "smd", shape: "rect", angle: 0,
              position_mm: [n * (id ? 2 : 1), 0], size_mm: [0.8, 1], drill_mm: null, layers: ["F.Cu"] }));
            return { library: "Demo", links: [], editableFootprint: true, boardFootprint: false, asset: { kind: "footprint",
              data: { name: packages[id].name, layer: "F.Cu", models: [], fields: [], pads, tags: "", description: "" } } };
          }
          const { name, library } = symbols.find(row => row.id === id)!;
          const linked = id === symbols[0].id;
          const power = name === "Supply rail";
          const fields = Object.entries({ Reference: "U", Value: name, Manufacturer: "Northwind", MPN: "NX-43",
            Footprint: power ? "" : linked ? "Demo:Quad-A" : "Demo:Absent", ki_fp_filters: "Demo:Quad-*",
            "Batch code": "Lot 31", Datasheet: "https://example.org/datasheets/dual-cell.pdf" })
            .map(([name, value]) => ({ name, value }));
          const pins = (power ? [1] : numbers[0]).map(n => ({ unit: Math.ceil(n / 2), style: 0, number: String(n),
            name: power ? "VDD" : n % 2 ? "A" : "Y", electrical: power ? "power_in" : n % 2 ? "input" : "output",
            shape: "line", hidden: false, angle: n % 2 ? 0 : 180, position_nm: [n % 2 ? -4000000 : 4000000, 0],
            length_nm: 2000000, number_size_nm: 700000, name_size_nm: 700000 }));
          const graphics = [{ kind: "rectangle", start: [-2000000,1600000], end: [2000000,-1600000] },
            { kind: "circle", center: [0,0], radius_nm: 2000000 }].map((geometry, i) => ({ unit: 0, style: i + 1,
              geometry, stroke: { width_nm: 120000, pattern: "default", color: null }, fill: { kind: "none" } }));
          const data = { name, fields, pins, body_styles: power ? ["Standard"] : ["Standard", "Alternate"],
            artwork: { graphics, show_names: true, show_numbers: true, name_offset_nm: 160000 },
            simulation: null, on_board: true, power: power ? "global" : undefined };
          if (linked)
          {
            const drawing = { style: 1, style_name: "Standard", grid_nm: 1000000, artwork: data.artwork,
              pins: pins.slice(0, 2), package: { instance: 11, bonds: [] } };
            const catalogue = { name, category: library, symbol: { Library: { unit: 1, drawing,
              fields: [["Footprint", "Demo:Quad-B"]], numbers: ["1","2"], pin_names: ["A","Y"] } } };
            firstUnit = { id: 11, catalogue, kind: name, label: "U7", value: name, hidden: false,
              rotation: "None", mirrored: false, locked: false, pins: [{ name: "1", offset: { x: -4, y: 0 } },
                { name: "2", offset: { x: 4, y: 0 } }] };
          }
          return { library, links: [], asset: { kind: "symbol", data }, disjointUnits: power ? [] : [1,2], footprint_id: linked ? 0 : null,
            footprint_check: linked ? compare(0) : null, footprint_issue: name === "Missing link" ? "Not loaded" : null };
        }
        if (command === "place_library_part")
        {
          placements.push(args);
          if (firstUnit && args.unit === 1 && args.id === symbols[0].id && (args.footprint as { id?: number })?.id === 1)
          {
            draft = { ...empty, interactiveOwner: "test:sheet", selected: [11], parts: [{ ...firstUnit, at: args.at }] };
          }
        }
        return structuredClone(draft);
      },
    } });
  }, { empty: emptySnapshot, analysis: emptyAnalysis, key: WORKBENCH_LAYOUT_KEY });
  await page.goto("/");
  await page.getByLabel("Component group").selectOption({ label: "Logic" });
});

function sidebar(page: Page)
{
  const panel = page.getByLabel("Component library panel");
  const button = (name: string | RegExp) => panel.getByRole("button", { name, exact: true });
  const details = panel.getByLabel("Component details");
  const metadata = details.getByRole("table", { name: "Component metadata" });
  const footprint = metadata.getByRole("row").filter({ has: page.getByRole("rowheader", { name: "Footprint", exact: true }) });
  const pads = panel.getByRole("img", { name: "Pad locations" }).locator("[data-pad] text");
  async function place(index: number)
  {
    await button("Place symbol").click();
    await page.locator(".schematic").click({ position: { x: 120 + 70 * index, y: 145 } });
    await expect.poll(() => page.evaluate(() => Reflect.get(window, "placements").length)).toBe(index + 1);
    return page.evaluate(i => Reflect.get(window, "placements")[i], index);
  }
  return { panel, button, details, metadata, footprint, pads, place };
}

test("one imported part places either drawing with either footprint in a 240px dock", async ({ page }) =>
{
  const { panel, button, details, metadata, footprint, pads, place } = sidebar(page);
  const row = button(/Dual cell.*Logic/);
  await expect(row).toHaveCount(1);
  expect(await page.evaluate(() => Reflect.get(window, "details"))).toEqual([]);
  await row.press("Enter");
  await expect(pads).toHaveText(["1","2","3","4"]);
  await expect(footprint).toContainText("Demo:Quad-A");
  for (const value of ["Northwind", "NX-43", "Batch code", "Lot 31"]) { await expect(metadata).toContainText(value); }
  await button("Copy metadata").click();
  expect(await page.evaluate(() => Reflect.get(window, "copiedMetadata"))).toContain("Batch code\tLot 31");
  expect(await panel.evaluate(el => el.getBoundingClientRect().width)).toBe(240);
  expect(await details.locator(".imported-selection").evaluate(el => el.scrollWidth <= el.clientWidth + 1)).toBe(true);
  const style = panel.getByRole("combobox", { name: "Body style" });
  const unit = panel.getByRole("combobox", { name: "Unit", exact: true });
  const preview = panel.getByRole("img", { name: "Symbol preview" });
  await unit.selectOption("2");
  await expect(preview.locator('[data-library-pin="3"]')).toBeVisible();
  for (const [index, drawing] of [1, 2, 2, 1].entries())
  {
    if (index === 2)
    {
      await button("Choose footprint…").press("Enter");
      await expect(panel.getByLabel("Use symbol filters")).toBeChecked();
      await expect(button("Demo:Quad-B")).toBeVisible();
      expect(await page.evaluate(() => Reflect.get(window, "filterSymbol"))).toBe(2_000_000);
      expect(await page.evaluate(() => Reflect.get(window, "details"))).not.toContain(1);
      await button("Demo:Quad-B").press("Enter");
    }
    else { await style.selectOption(String(drawing)); }
    await expect(preview.locator(drawing === 1 ? "rect[stroke-width]" : "circle[stroke-width]")).toBeVisible();
    await expect(unit).toHaveValue("2");
    await expect(pads).toHaveText(index < 2 ? ["1","2","3","4"] : ["4","3","2","1"]);
    await expect(footprint).toContainText(index < 2 ? "Demo:Quad-A" : "Demo:Quad-B");
    const args = await place(index);
    expect(args).toMatchObject({ id: 2_000_000, unit: 2, style: drawing });
    expect(args.footprint).toEqual(index < 2 ? undefined : { kind: "selected", id: 1, library: "Demo", name: "Quad-B" });
  }
});

test("units with separate pads inherit a footprint only when joining the same package", async ({ page }) =>
{
  const { button, details, footprint } = sidebar(page);
  const dialog = page.getByRole("dialog", { name: "Library manager" });
  const picker = dialog.getByRole("combobox", { name: "Package", exact: true });
  const group = dialog.getByRole("group", { name: "Package connections" });
  async function place(index: number)
  {
    await dialog.getByText("Place on draft", { exact: true }).click();
    await page.locator(".schematic").click({ position: { x: 120 + 160 * index, y: 150 } });
    await expect.poll(() => page.evaluate(() => Reflect.get(window, "placements").length)).toBe(index + 1);
    return page.evaluate(i => Reflect.get(window, "placements")[i], index);
  }
  await button(/Dual cell.*Logic/).click();
  await expect(details).toContainText("Use Inspect to choose an existing package");
  await button("Choose footprint…").click();
  await button("Demo:Quad-B").click();
  await expect(footprint).toContainText("Demo:Quad-B");
  await button("Inspect…").click();
  await expect(picker).toHaveValue("");
  await expect(group).toContainText("Separate pads in one package");
  await expect(dialog).toContainText("Placement footprint · Demo:Quad-B");
  const first = await place(0);
  expect(first).toMatchObject({ unit: 1, footprint: { kind: "selected", id: 1, library: "Demo", name: "Quad-B" } });
  expect(first.package).toBeUndefined();
  await expect(page.getByLabel("Properties panel").getByRole("group", { name: "Package connections" }))
    .toContainText("Separate pads in one package");
  await button(/Dual cell.*Logic/).click();
  await button("Unassign footprint").click();
  await button("Inspect…").click();
  const existing = picker.locator('option[value="11"]');
  await expect(existing).toHaveJSProperty("disabled", true);
  await dialog.getByRole("combobox", { name: "Unit", exact: true }).selectOption("2");
  await expect(picker).toHaveValue("");
  await expect(existing).toHaveJSProperty("disabled", false);
  await expect(existing).toHaveText("#11 · U7");
  await expect(dialog).toContainText("Placement footprint · Unassigned");
  await picker.selectOption("11");
  await expect(dialog).toContainText("inherits the footprint of package #11");
  const second = await place(1);
  expect(second).toMatchObject({ unit: 2, package: { instance: 11, owner: "test:sheet" } });
  expect(second.footprint).toBeUndefined();
});

test("a footprint missing the other unit’s pads never replaces the accepted package", async ({ page }) =>
{
  const { button, details, footprint, place } = sidebar(page);
  await button(/Dual cell.*Logic/).click();
  await button("Choose footprint…").click();
  await button("Demo:Quad-short").click();
  await expect(details.getByRole("alert")).toContainText(/Missing pads.*3, 4/);
  await expect(footprint).toContainText("Demo:Quad-A");
  await button("Unassign footprint").click();
  await expect(footprint).toContainText("Unassigned");
  expect((await place(0)).footprint).toEqual({ kind: "unassigned" });
  await button("Use library default").click();
  await expect(footprint).toContainText("Demo:Quad-A");
});

test("a late footprint cannot overwrite a missing link or a schematic-only selection", async ({ page }) =>
{
  const { panel, button, metadata, footprint, pads } = sidebar(page);
  await button(/Dual cell.*Logic/).click();
  await page.evaluate(() => Reflect.set(window, "pausePreview", true));
  await button("Choose footprint…").click();
  await button("Demo:Quad-B").click();
  await expect.poll(() => page.evaluate(() => typeof Reflect.get(window, "resumePreview"))).toBe("function");
  await expect(button("Place symbol")).toBeDisabled();
  const query = panel.getByLabel("Find components");
  await query.fill("Missing");
  await button(/Missing link.*Logic/).click();
  await expect(footprint).toContainText(/Unresolved.*Demo:Absent/);
  await page.evaluate(() => Reflect.get(window, "resumePreview")());
  await expect(footprint).toContainText(/Unresolved.*Demo:Absent/);
  await expect(pads).toHaveCount(0);
  await button("Unassign footprint").click();
  await expect(footprint).toContainText("Unassigned");
  await expect(button("Place symbol")).toBeEnabled();
  await query.fill("Supply");
  await button(/Supply rail.*Logic/).click();
  await expect(metadata).toContainText("Supply rail");
  await expect(footprint).toContainText("Unassigned");
  await expect(pads).toHaveCount(0);
  await expect(button("Choose footprint…")).toHaveCount(0);
  await expect(button("Place symbol")).toBeEnabled();
});
