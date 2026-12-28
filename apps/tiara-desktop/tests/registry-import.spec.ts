import { expect, test, type Page } from "@playwright/test";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot, type ComponentEntry, type ComponentGroup, type Part, type PartSymbol, type Point } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

const symbol: PartSymbol = {
  id: 1, class: 527, name: "VG", available: true, notices: [],
  bounds: { left: 0, top: -1.5, right: 5, bottom: 1.5 },
  primitives: [
    { type: "line", from: { x: 0, y: 0 }, to: { x: 1, y: 0 } },
    { type: "shape", mode: "ellipse", from: { x: 1, y: -1.5 }, to: { x: 4, y: 1.5 }, stroke: [0, 0, 0], fill: null, width: 0.125 },
    { type: "polyline", points: Array.from({ length: 33 }, (_, i) => ({ x: 1.5 + i / 16, y: -0.5 * Math.sin(i * Math.PI / 16) })) },
    { type: "line", from: { x: 4, y: 0 }, to: { x: 5, y: 0 } },
  ],
};

async function start(page: Page, installed: boolean)
{
  await mockTauri(page, ({ empty, analysis, symbol, installed }) =>
  {
    const state = { ...empty, format: "tsc" };
    const part: Part = { id: 1, kind: "VG", value: "0", label: "VG1", rotation: "None", mirrored: false,
      hidden: false, locked: false, at: { x: 0, y: 0 }, pins: [{ name: "+", offset: { x: 0, y: 0 } }, { name: "-", offset: { x: 5, y: 0 } }] };
    const calls: string[] = [];
    const generator = (id: string, key: string): ComponentEntry => ({
      id, key, semanticId: "id_component_voltage_generator", name: "Voltage generator",
      kind: null, nativeKind: "VG", category: null,
    });
    const main: ComponentGroup[] = installed ? [
      { id: "id_group_rf", name: "Rf", entries: [generator("standard", "installed:voltage")] },
      { id: "id_group_basic", name: "Basic", entries: [] },
      ...Array.from({ length: 11 }, (_, i) => ({ id: "extra-" + i, name: "Extra " + i, entries: [] })),
    ] : [];
    const additions: ComponentGroup[] = ["Workshop", "Lab"].map(name => ({
      id: "tcr:" + name, name: "Sources", imported: true, registration: name + ".tcr",
      entries: [generator("tcr:" + name + ":1", "lookup:" + name + ":17")],
    }));
    if (installed)
    {
      additions[0].entries.push({ id: "tcr:category", name: "Lab models", kind: null, category: "Amplifiers" });
    }
    const library = () => ({
      revision: localStorage.getItem("registration") ?? "initial", installed: installed || !!localStorage.getItem("registration"),
      categories: installed ? ["Amplifiers"] : [], totalModels: installed ? 1 : 0,
      groups: localStorage.getItem("registration") ? [...main, ...additions] : main,
    });
    Object.assign(window, { isTauri: true, registryCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { action?: { type: string }; id?: string; at?: Point; query?: { category: string } } = {}) =>
      {
        switch (command)
        {
          case "analysis_status": return analysis;
          case "library_snapshot": return library();
          case "symbol_libraries": return [];
          case "tina_library_import":
            if (args.action?.type === "open")
            {
              return { type: "dialog", info: { session: 8, installations: [{ name: "Local library", hint: "", available: true }], browsed: null }, browseSelected: false };
            }
            if (args.action?.type === "import")
            {
              localStorage.setItem("registration", "imported");
              return { type: "copied", count: 2 };
            }
            return { type: "closed" };
          case "reload_library": return { library: library(), document: state, message: "TINA libraries reloaded." };
          case "component_preview":
            calls.push("preview " + args.id);
            return { symbol, part };
          case "place_component":
            calls.push("place " + args.id);
            state.parts = [{ ...part, at: args.at ?? part.at }];
            state.symbols = [symbol];
            return state;
          case "catalogue_search":
            if (!args.query?.category) { return { total: 0, offset: 0, limit: 100, entries: [] }; }
            return { total: 1, offset: 0, limit: 100, entries: [
              { id: 7, name: "Lab amplifier", maker: "", category: args.query?.category, kind: "Amplifier", pins: [], reason: "" },
            ] };
          default: return state;
        }
      },
    } });
  }, { empty: emptySnapshot, analysis: emptyAnalysis, symbol, installed });
  await page.goto("/");
  const groups = page.getByLabel("Component group");
  await expect(groups.locator("optgroup[label='Imported registrations']")).toHaveCount(0);
  await page.getByRole("menuitem", { name: "File", exact: true }).click();
  await page.locator('[data-command-id="Import"]').hover();
  await page.getByRole("menuitem", { name: "Import TINA Libraries and Designs...", exact: true }).click();
  await page.getByLabel("Earlier TINA installation").selectOption("0");
  await page.getByRole("button", { name: "Go!", exact: true }).click();
  const complete = page.getByRole("dialog", { name: "Library import complete" });
  await complete.getByRole("button", { name: "No", exact: true }).click();
  await expect(complete).toHaveCount(0);
  await expect(groups.locator("optgroup[label='Imported registrations'] option")).toHaveText(["Sources · Workshop.tcr", "Sources · Lab.tcr"]);
  return groups;
}

async function place(page: Page, row: string, expected: string)
{
  await page.locator(`.palette [data-component-id="${row}"]`).click();
  await expect(page.getByLabel("Component symbol preview")).toHaveAttribute("data-component-id", row);
  await page.getByRole("button", { name: "Place component", exact: true }).click();
  await page.locator(".schematic").click({ position: { x: 260, y: 180 } });
  await expect.poll(() => page.evaluate(() => (window as unknown as { registryCalls: string[] }).registryCalls.slice(-2)))
    .toEqual(["preview " + expected, "place " + expected]);
  await expect(page.locator('.schematic [data-part-id="1"]')).toBeVisible();
}

test("imported registrations coexist with offline symbols and survive a restart", async ({ page }) =>
{
  const groups = await start(page, false);
  await expect(page.locator('.palette [data-component-id="basic-R"]')).toBeVisible();
  await expect(page.locator(".library-foot")).toContainText("TIARA basic symbols");
  await expect(groups.locator("optgroup[label='Model categories']")).toHaveCount(0);
  await groups.selectOption({ label: "Sources" });
  await expect(page.locator('.palette [data-component-id="id_component_voltage_generator"]')).toBeVisible();
  await groups.selectOption("tcr:Workshop");
  await expect(page.locator(".palette img")).toHaveAttribute("src", /\/id_component_voltage_generator(?:-[\w-]+)?\.svg(?:\?.*)?$/);
  await expect(page.locator(".palette img")).toHaveCSS("filter", /invert/);
  const theme = page.getByRole("button", { name: "Toggle theme", exact: true });
  await theme.click();
  await expect(page.locator(".palette img")).toHaveCSS("filter", "none");
  await theme.click();
  await place(page, "tcr:Workshop:1", "lookup:Workshop:17");
  await page.reload();
  await groups.selectOption("tcr:Lab");
  await place(page, "tcr:Lab:1", "lookup:Lab:17");
  await expect(page.locator(".library-foot")).toContainText("Lab.tcr");
});

test("reordered installed groups keep their captions and bindings beside imported registries", async ({ page }) =>
{
  // Exactly fifteen registry groups used to trigger positional relabelling.
  const groups = await start(page, true);
  await expect(groups.locator("option[value='id_group_rf']")).toHaveText("RF");
  await expect(groups.locator("option[value='extra-10']")).toHaveText("Extra 10");
  await place(page, "standard", "installed:voltage");
  await groups.selectOption("tcr:Workshop");
  await page.getByRole("button", { name: "Lab models" }).click();
  await expect(groups).toHaveValue("model:Amplifiers");
  await expect(page.getByRole("button", { name: "Lab amplifier" })).toContainText("Amplifiers");
  await groups.selectOption({ label: "All components" });
  await page.getByLabel("Find components").fill("voltage generator");
  const generators = page.locator(".palette [data-component-id]");
  await expect(generators).toHaveCount(3);
  await expect(generators.nth(1)).toContainText("Workshop.tcr");
  await expect(generators.nth(2)).toContainText("Lab.tcr");
  await page.getByLabel("Find components").fill("Workshop.tcr id_component_voltage_generator");
  await expect(generators).toHaveCount(1);
  await place(page, "tcr:Workshop:1", "lookup:Workshop:17");
  await page.getByLabel("Find components").fill("voltage generator");
  await expect(generators).toHaveCount(3);
  await expect(page.getByLabel("Component results")).toHaveAttribute("aria-busy", "false");
});
