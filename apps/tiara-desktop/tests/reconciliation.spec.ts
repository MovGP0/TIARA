import { expect, test, type Page } from "@playwright/test";
import type { ReconciliationRow } from "../src/bridge";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

type Call = [string, { token?: string; ids?: number[]; owner?: string }];

async function setup(page: Page, mode: "valid" | "stale" | "native" = "valid")
{
  await mockTauri(page, ({ empty, mode }) =>
  {
    const calls: Call[] = [];
    const snapshot = { ...empty, format: mode === "native" ? "tsc" : "tsm", interactiveOwner: "scope:1",
      documentId: "scope", name: mode === "native" ? "Sensor board.tsc" : "Sensor board.tsm" };
    const row = (id: number, reference: string, name: string, parts: number): ReconciliationRow =>
      ({ id, reference, name, parts, modifiedMs: Date.UTC(2026, 10, 4, 12), reason: null, recommended: false });
    const current = [row(3, "X1", "Input filter", 5), row(4, "X2", "Amplifier", 7), row(5, "X3", "Output", 4)];
    const selected = [
      { ...current[0], id: 21, parts: 8, modifiedMs: Date.UTC(2026, 10, 5, 15), recommended: true },
      { ...current[1], id: 22, parts: 6, modifiedMs: null },
      { ...current[2], id: 23, reason: "Incompatible terminal mapping or symbol." },
    ];
    let picks = 0;
    let staged = false;
    Object.assign(window, { isTauri: true, reconciliationCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Call[1] = {}) =>
      {
        if (command.endsWith("_reconciliation")) { calls.push([command, args]); }
        switch (command)
        {
          case "analysis_status": return { sources: [], result: null, canRepeat: false };
          case "library_snapshot": return { installed: false, categories: [], groups: [] };
          case "begin_reconciliation": return { token: "start", current, selected: [], changed: [], file: null };
          case "pick_reconciliation":
            if (++picks === 2) { return null; }
            if (picks === 3) { return { token: "another", current, selected: [], changed: [3, 4], file: "Empty.tsm" }; }
            return { token: "picked", current, selected, changed: [], file: "D:/Circuits/Sensor revision B.tsm" };
          case "stage_reconciliation":
            staged = true;
            current[0] = { ...selected[0], id: 3, recommended: false };
            current[1] = { ...selected[1], id: 4 };
            return { token: "staged", current, changed: [3, 4], file: "D:/Circuits/Sensor revision B.tsm",
              selected: selected.map(item => ({ ...item, recommended: false, reason: item.reason ?? "Already identical." })) };
          case "commit_reconciliation":
            if (mode === "stale") { throw new Error("The schematic or comparison changed. Reopen Reconcile."); }
            await new Promise(resolve => setTimeout(resolve, 80));
            return { ...snapshot, canUndo: staged, modified: staged };
          default: return snapshot;
        }
      },
    } });
  }, { empty: emptySnapshot, mode });
  await page.goto("http://127.0.0.1:1422/");
  await page.getByRole("menuitem", { name: "Edit", exact: true }).click();
  await page.locator('[data-command-id="Sharing1"]').hover();
  const command = page.locator('[data-command-id="mnReconciliate"]');
  await expect(command.locator("kbd")).toBeEmpty();
  await command.click();
  const dialog = page.getByRole("dialog", { name: "Schematic Reconciliation" });
  return {
    command, dialog, pick: dialog.getByRole("button", { name: "Choose circuit…" }),
    copy: dialog.getByRole("button", { name: /Copy selected/ }),
    ok: dialog.getByRole("button", { name: "OK", exact: true }),
    calls: () => page.evaluate(() => (window as unknown as { reconciliationCalls: Call[] }).reconciliationCalls),
  };
}

test("Edit Sharing stages selected file IDs, keeps staged changes across picks and commits once", async ({ page }) =>
{
  const { dialog, pick, copy, ok, calls } = await setup(page);
  const working = dialog.getByRole("list", { name: "Working copy" });
  await expect(pick).toBeFocused();
  await expect(copy).toBeDisabled();
  await expect(working).toContainText("5 parts");
  await pick.click();
  await expect(dialog.getByRole("checkbox", { name: /X1/ })).toBeChecked();
  const second = dialog.getByRole("checkbox", { name: /X2/ });
  await expect(second).not.toBeChecked();
  await expect(dialog.getByRole("checkbox", { name: /X3.*Incompatible terminal mapping/ })).toBeDisabled();
  if (process.env.TIARA_WIKI_SHOTS === "1")
  {
    await dialog.screenshot({ path: "../../.temp/work104/reconcile.png" });
  }
  await second.check();
  await pick.click(); // Native file picker cancelled.
  await expect(second).toBeChecked();
  await copy.click();
  await expect(working).toContainText("8 parts");
  await expect(working.getByText("Staged")).toHaveCount(2);
  await expect(copy).toBeDisabled();
  await pick.click();
  await expect(dialog).toContainText("No blocks in this circuit.");
  await expect(dialog.getByRole("status")).toHaveText("2 blocks staged");
  await ok.evaluate((button: HTMLButtonElement) => { button.click(); button.click(); });
  await expect(dialog).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Undo", exact: true })).toBeEnabled();
  expect(await calls()).toEqual([
    ["begin_reconciliation", { owner: "scope:1" }], ["pick_reconciliation", { token: "start" }],
    ["pick_reconciliation", { token: "picked" }], ["stage_reconciliation", { token: "picked", ids: [21, 22] }],
    ["pick_reconciliation", { token: "staged" }], ["commit_reconciliation", { token: "another" }],
  ]);
});

test("OK without copying leaves automatic selections unapplied", async ({ page }) =>
{
  const { pick, ok, dialog, calls } = await setup(page);
  await pick.click();
  await expect(dialog.getByRole("checkbox", { name: /X1/ })).toBeChecked();
  await ok.click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Undo", exact: true })).toBeDisabled();
  expect((await calls()).map(([command]) => command)).toEqual(["begin_reconciliation", "pick_reconciliation", "commit_reconciliation"]);
});

test("a stale commit reports the error and Escape discards the latest working copy", async ({ page }) =>
{
  const { pick, copy, ok, dialog, calls } = await setup(page, "stale");
  await pick.click();
  await dialog.getByRole("checkbox", { name: /X2/ }).check();
  await copy.click();
  await ok.click();
  await expect(dialog.getByRole("alert")).toContainText("The schematic or comparison changed.");
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Undo", exact: true })).toBeDisabled();
  expect((await calls()).at(-1)).toEqual(["discard_reconciliation", { token: "staged" }]);
});

test("native sheets can open a review and discard it without changing the circuit", async ({ page }) =>
{
  const { dialog, calls } = await setup(page, "native");
  await expect(dialog.getByText("Sensor board.tsc")).toBeVisible();
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(dialog).toHaveCount(0);
  expect((await calls()).map(([command]) => command)).toEqual(["begin_reconciliation", "discard_reconciliation"]);
});
