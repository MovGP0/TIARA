import { expect, test, type Page } from "@playwright/test";
import { join } from "node:path";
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
        restriction: "Unlock the component before changing its footprint." }],
      parts: [{ id: 1, kind: "R", label: row.label, value: "1k", at: { x: 10, y: 10 }, rotation: "None",
        mirrored: false, hidden: false, locked: false, pins: [] }] };
    if (mode === "units")
    {
      state.footprints = [row, { ...row, id: 2, unit: 2 }, { ...row, id: 3, label: "R8", unit: 2 }];
    }
    if (mode === "tsc" || mode === "tsm")
    {
      state.format = mode;
      const pack = { ...row, label: "U1", component: "R", footprint: "DIP8" };
      state.footprints = [
        { ...pack, swapped: true }, { ...pack, id: 2, unit: 2 },
        { ...pack, id: 3, label: "U2" },
        { ...row, id: 4, footprint: "R0805", restriction: "Unlock the component before changing its footprint." },
      ];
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
          if (edit.changes.some(change => change.footprint === "SOT23"))
          {
            throw "U1: The replacement footprint does not support the saved pad swaps.";
          }
          for (const change of edit.changes)
          {
            const target = state.footprints?.find(item => item.id === change.id);
            if (target) { target.footprint = change.footprint; }
          }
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
  await expect(page.getByLabel("Footprint for R9", { exact: true })).toHaveAccessibleDescription(/Multi-unit package.*active PCB library/);
  await page.getByLabel("Footprint for R9", { exact: true }).fill("PAIR");
  await expect(page.getByLabel("Footprint for R9 unit 2")).toHaveValue("PAIR");
  await expect(page.getByLabel("Footprint for R8 unit 2")).toHaveValue("AXIAL");
  await page.getByRole("button", { name: "OK", exact: true }).click();
  await expect(page.getByRole("dialog", { name: "Footprint Name Editor" })).toBeHidden();
  expect(await edits(page)).toEqual([{ type: "footprints", owner: "document-1:[]", changes: [
    { id: 1, previous: "AXIAL", footprint: "PAIR" }, { id: 2, previous: "AXIAL", footprint: "PAIR" },
  ] }]);
});

for (const format of ["tsc", "tsm"])
{
  test(format + " preserves pad swaps across linked units and allows correction after validation", async ({ page }) =>
  {
    await start(page, format);
    await (await command(page)).click();
    const dialog = page.getByRole("dialog", { name: "Footprint Name Editor" });
    const first = dialog.getByLabel("Footprint for U1", { exact: true });
    const linked = dialog.getByLabel("Footprint for U1 unit 2");
    const other = dialog.getByLabel("Footprint for U2");
    const ok = dialog.getByRole("button", { name: "OK", exact: true });
    await expect(first).toHaveAccessibleDescription(/Saved pad swaps.*active PCB library.*current and replacement/);
    await expect(linked).toHaveAccessibleDescription(/Linked to swapped unit.*current and replacement/);
    await expect(other).toHaveAccessibleDescription(/^Up to \d+ ASCII characters/);
    await expect(dialog.getByLabel("Footprint for R9")).toBeDisabled();
    await linked.fill("SOT23");
    await expect(first).toHaveValue("SOT23");
    await ok.click();
    await expect(dialog.getByRole("alert")).toContainText("does not support the saved pad swaps");
    await expect(linked).toHaveValue("SOT23");
    await expect(first).toHaveValue("SOT23");
    await first.fill("SOIC8");
    await expect(dialog.getByRole("alert")).toHaveCount(0);
    await expect(linked).toHaveValue("SOIC8");
    await expect(other).toHaveValue("DIP8");
    const screenshots = process.env.TIARA_TEXT_SCREENSHOTS;
    if (screenshots && format === "tsc") { await dialog.screenshot({path:join(screenshots,"footprint-swaps.png")}); }
    await ok.click();
    await expect(dialog).toHaveCount(0);
    expect(await edits(page)).toEqual(["SOT23", "SOIC8"].map(footprint => ({
      type: "footprints", owner: "document-1:[]", changes: [1,2].map(id => ({ id, previous: "DIP8", footprint })),
    })));
    await (await command(page)).click();
    await expect(first).toHaveValue("SOIC8");
    await expect(linked).toHaveValue("SOIC8");
    await expect(dialog.getByText("Saved pad swaps", { exact: true })).toBeVisible();
  });
}

for (const mode of ["inspect", "empty"])
{
  test("footprint editor unavailable for " + mode + " sheets", async ({ page }) =>
  {
    await start(page, mode);
    await expect(await command(page)).toBeDisabled();
  });
}
