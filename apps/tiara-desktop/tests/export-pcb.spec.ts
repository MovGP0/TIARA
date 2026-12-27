import { expect, test, type Page } from "@playwright/test";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot, type Part, type Snapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

type Scenario = "mapped" | "unmapped" | "stale" | "macro" | "empty" | "ownerless";

function divider(scenario: Scenario): Snapshot
{
  const parts: Part[] = scenario === "empty" ? [] : [1, 2].map(id => ({
    id, kind: "R", label: "R" + id, value: id === 1 ? "10k" : "4.7k",
    at: { x: 15 * id + 10, y: 10 }, rotation: "None", mirrored: false, hidden: false, locked: false,
    pins: [{ name: "1", offset: { x: -4, y: 0 } }, { name: "2", offset: { x: 4, y: 0 } }],
  }));
  return {
    ...emptySnapshot, name: "Divider.tsm", documentId: "divider", modified: true, canUndo: true,
    interactiveOwner: scenario === "ownerless" ? undefined : scenario === "macro" ? "divider:[3]" : "divider:[]",
    macroDepth: scenario === "macro" ? 1 : 0, selected: parts.length ? [1] : [],
    pictureSource: parts.length ? "fedcba9876543210" : undefined,
    parts, wires: parts.length ? [{ id: 3, kind: "Wire", from: { x: 29, y: 10 }, to: { x: 36, y: 10 } }] : [],
    footprints: parts.map(({ id, label }) => ({ id, label, class: 522, component: "R", unit: 1,
      footprint: id === 2 && scenario === "unmapped" ? "" : "R_0805", restriction: null })),
    symbols: parts.map(({ id }) => ({
      id, class: null, name: "R", available: true, notices: [],
      packagePads: id === 2 && scenario === "unmapped" ? undefined : [["1"], ["2"]],
      bounds: { left: -4, top: -0.75, right: 4, bottom: 0.75 },
      primitives: [
        { type: "line", from: { x: -4, y: 0 }, to: { x: -2, y: 0 } },
        { type: "shape", mode: "rectangle", from: { x: -2, y: -0.75 }, to: { x: 2, y: 0.75 }, stroke: [0, 0, 0], fill: null, width: 0 },
        { type: "line", from: { x: 2, y: 0 }, to: { x: 4, y: 0 } },
      ],
    })),
  };
}

async function open(page: Page, scenario: Scenario)
{
  await mockTauri(page, ({ state, analysis, stale }) =>
  {
    let library = "ALTIUM";
    const calls: unknown[] = [];
    Object.assign(window, { isTauri: true, pcbCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        if (command === "analysis_status") { return analysis; }
        if (command === "interactive_status")
        {
          return { owner: state.interactiveOwner, epoch: "1", mode: "dc", running: false, busy: false, analysis };
        }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "symbol_libraries") { return []; }
        if (command === "snapshot") { return structuredClone(state); }
        if (command === "pcb_library") { return library; }
        if (command === "select_pcb_library" && args.command === "REDACPCB1") { library = "REDAC"; return library; }
        if (command === "edit" || command === "save") { calls.push(command); throw new Error("Export must not change the document"); }
        if (command !== "export_pcb") { return null; }
        calls.push(args);
        if (stale || args.owner !== state.interactiveOwner) { throw new Error("The active schematic changed."); }
        const missing = state.footprints?.find(row => !row.footprint);
        if (missing) { throw new Error("Missing footprint for " + missing.label); }
        if (calls.length === 1) { return null; }
        return library === "ALTIUM" ? ["D:/Projects/Divider.zip"] : ["D:/Projects/Divider.cmp", "D:/Projects/Divider.net"];
      },
    } });
  }, { state: divider(scenario), analysis: emptyAnalysis, stale: scenario === "stale" });
  await page.goto("/");
  await expect(page.getByLabel("Unsaved changes")).toBeVisible();
}

function requests(page: Page)
{
  return page.evaluate(() => (window as unknown as { pcbCalls: unknown[] }).pcbCalls);
}

async function menu(page: Page)
{
  await page.getByRole("menuitem", { name: "File", exact: true }).click();
  await page.locator('[data-command-id="Export"]').hover();
  const item = page.locator('[data-command-id="PCBAuto1"]');
  await expect(item.locator(".menu-caption")).toHaveText("PCB...");
  return item;
}

async function unchanged(page: Page)
{
  await expect(page.getByLabel("Unsaved changes")).toBeVisible();
  await expect(page.locator('.schematic [data-part-id="1"]')).toHaveClass(/selected/);
  await expect(page.locator(".schematic .part-label")).toHaveText(["R1", "R2"]);
}

test("PCB export uses the active owner and library, preserves edits on cancel and lists every saved file", async ({ page }) =>
{
  await open(page, "mapped");
  const owner = { owner: "divider:[]" };
  const output = page.getByRole("tabpanel", { name: "Output" });
  const item = await menu(page);
  await expect(item).toHaveAccessibleDescription(/Altium PCB project.*ZIP/);
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await item.hover();
    await page.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/export-pcb.png" });
  }
  await item.click();
  await expect.poll(() => requests(page)).toEqual([owner]);
  await expect(page.getByRole("alert")).toHaveCount(0);
  await expect(page.getByText("PCB export complete", { exact: false })).toHaveCount(0);
  await unchanged(page);
  await (await menu(page)).click();
  await expect(output).toContainText("D:/Projects/Divider.zip");
  await unchanged(page);

  await page.getByRole("menuitem", { name: "File", exact: true }).click();
  await page.locator('[data-command-id="pcbdirectory1"]').hover();
  await page.locator('[data-command-id="REDACPCB1"]').click();
  const netlist = await menu(page);
  await expect(netlist).toHaveAccessibleDescription(/REDAC.*\.CMP.*\.NET/);
  await netlist.click();
  await expect(output).toContainText("D:/Projects/Divider.cmp\nD:/Projects/Divider.net");
  await unchanged(page);
  expect(await requests(page)).toEqual([owner, owner, owner]);
});

for (const scenario of ["unmapped", "stale"] as const)
{
  test("PCB export surfaces host refusal without changing the sheet (" + scenario + ")", async ({ page }) =>
  {
    await open(page, scenario);
    await (await menu(page)).click();
    await expect(page.getByRole("alert")).toContainText(scenario === "stale" ? "active schematic changed" : "Missing footprint for R2");
    await expect(page.getByText("PCB export complete", { exact: false })).toHaveCount(0);
    await unchanged(page);
    expect(await requests(page)).toEqual([{ owner: "divider:[]" }]);
  });
}

for (const scenario of ["empty", "ownerless", "macro"] as const)
{
  test("PCB export requires a populated main sheet with an owner (" + scenario + ")", async ({ page }) =>
  {
    await open(page, scenario);
    const item = await menu(page);
    await expect(item).toBeDisabled();
    await expect(item).toHaveAccessibleDescription(scenario === "macro" ? /main sheet/ : /schematic with components/);
    expect(await requests(page)).toEqual([]);
  });
}
