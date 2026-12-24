import { expect, test, type Page } from "@playwright/test";
import { emptySnapshot, type Edit, type Snapshot } from "../src/types";
import { emptyAnalysis } from "../src/analysis";
import { mockTauri } from "./fixtures/tauri";

async function start(page: Page, mode = "edit")
{
  await mockTauri(page, ({ empty, analysis, mode }) =>
  {
    const row = { id: 1, label: "R9", class: 522, component: "R", unit: 1, footprint: "AXIAL", restriction: null };
    const state: Snapshot = { ...empty, format: "tsc", interactiveOwner: "document-1:[]",
      access: mode === "inspect" ? "inspect" : "edit",
      footprints: mode === "empty" ? undefined : [row, { ...row, id: 2, label: "R2", footprint: "SMALL",
        restriction: "Cannot change a footprint with saved pad swaps." }],
      parts: [{ id: 1, kind: "R", label: row.label, value: "1k", at: { x: 10, y: 10 }, rotation: "None",
        mirrored: false, hidden: false, locked: false, pins: [] }] };
    if (mode === "units")
    {
      state.footprints = [row, { ...row, id: 2, unit: 2 }, { ...row, id: 3, label: "R8", unit: 2 }];
    }
    const edits: Edit[] = [];
    Object.assign(window, { isTauri: true, footprintEdits: edits, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { edit: Edit }) =>
      {
        if (command === "analysis_status") { return analysis; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "snapshot") { return structuredClone(state); }
        if (command !== "edit") { return null; }
        const { edit } = args;
        edits.push(edit);
        if (edit.type === "renumber") { row.label = "R1"; }
        if (edit.type === "footprints")
        {
          if (!edit.changes[0].footprint) { throw new Error("Invalid native package identity."); }
          row.footprint = edit.changes[0].footprint;
        }
        return structuredClone(state);
      },
    } });
  }, { empty: emptySnapshot, analysis: emptyAnalysis, mode });
  await page.goto("/");
}

async function command(page: Page)
{
  await page.getByRole("menuitem", { name: "Tools", exact: true }).click();
  await page.locator('[data-command-id="mnPCBTools"]').hover();
  return page.locator('[data-command-id="mnCompReport"]');
}

function edits(page: Page)
{
  return page.evaluate(() => (window as unknown as { footprintEdits: Edit[] }).footprintEdits);
}

test("edit a footprint, correct a rejected name and reopen the saved report", async ({ page }) =>
{
  await start(page);
  await (await command(page)).click();
  const dialog = page.getByRole("dialog", { name: "Footprint Name Editor" });
  const name = dialog.getByLabel("Footprint for R9");
  await expect(name).toHaveValue("AXIAL");
  await expect(dialog.getByLabel("Footprint for R2")).toBeDisabled();
  await dialog.getByRole("button", { name: "Locate R9" }).click();
  await expect(dialog).toBeVisible();
  await name.fill("");
  await dialog.getByRole("button", { name: "OK" }).click();
  await expect(dialog.getByRole("alert")).toContainText("Invalid native package");
  await name.fill("R_0805");
  await expect(dialog.getByRole("button", { name: "Renumber" })).toBeDisabled();
  await name.press("Enter");
  await expect(dialog).toBeHidden();
  expect((await edits(page)).at(-1)).toEqual({ type: "footprints", owner: "document-1:[]",
    changes: [{ id: 1, previous: "AXIAL", footprint: "R_0805" }] });
  await (await command(page)).click();
  await expect(name).toHaveValue("R_0805");
});

test("cancel discards the draft and renumber refreshes labels independently", async ({ page }) =>
{
  await start(page);
  await (await command(page)).click();
  await page.getByLabel("Footprint for R9").fill("DRAFT");
  await page.keyboard.press("Escape");
  expect(await edits(page)).toEqual([]);
  await (await command(page)).click();
  await page.getByRole("button", { name: "Renumber" }).click();
  await expect(page.getByLabel("Footprint for R1")).toHaveValue("AXIAL");
  await page.getByRole("button", { name: "Cancel", exact: true }).click();
  expect(await edits(page)).toEqual([{ type: "renumber" }]);
});

test("linked units preview and submit together without changing another reference", async ({ page }) =>
{
  await start(page, "units");
  await (await command(page)).click();
  await page.getByLabel("Footprint for R9", { exact: true }).fill("PAIR");
  await expect(page.getByLabel("Footprint for R9 unit 2")).toHaveValue("PAIR");
  await expect(page.getByLabel("Footprint for R8 unit 2")).toHaveValue("AXIAL");
  await page.getByRole("button", { name: "OK", exact: true }).click();
  await expect(page.getByRole("dialog", { name: "Footprint Name Editor" })).toBeHidden();
  expect(await edits(page)).toEqual([{ type: "footprints", owner: "document-1:[]", changes: [
    { id: 1, previous: "AXIAL", footprint: "PAIR" }, { id: 2, previous: "AXIAL", footprint: "PAIR" },
  ] }]);
});

for (const mode of ["inspect", "empty"])
{
  test("footprint editor unavailable for " + mode + " sheets", async ({ page }) =>
  {
    await start(page, mode);
    await expect(await command(page)).toBeDisabled();
  });
}
