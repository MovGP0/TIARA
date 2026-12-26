import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import type { SpiceCommandAction, SpiceCommandRow } from "../src/spice-command-editor/types";
import { mockTauri } from "./fixtures/tauri";

test.beforeEach(async ({ page }) =>
{
  await mockTauri(page, (empty) =>
  {
    let rows = [{ command: ".AC", value: "DEC 10 1 1k" }];
    const temporary = location.search === "?native";
    const snapshot = { ...empty, documentId: "spice-document", interactiveOwner: "spice-owner", format: temporary ? "tsc" : "tsm" };
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      switch (command)
      {
        case "snapshot": return structuredClone(snapshot);
        case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
        case "interactive_status": return { owner: snapshot.interactiveOwner, epoch: "1", mode: "dc",
          page: null, running: false, busy: false, session: null, notice: null,
          analysis: { sources: [], canRepeat: false, result: null, helpAvailable: false } };
        case "open_spice_commands":
          if (args.owner !== snapshot.interactiveOwner) { throw new Error("Wrong owner"); }
          return { session: "spice-session", temporary, rows: structuredClone(rows), syntaxHints: [[".ac", "AC hint"], [".tran", "Transient hint"]] };
        case "execute_spice_commands": {
          if (args.session !== "spice-session") { throw new Error("Wrong session"); }
          const draft = args.rows as SpiceCommandRow[];
          const transient = draft[0]?.command.toLowerCase() === ".tran";
          if (transient && draft[0]?.value !== "29u 200u 50u 5u UIC") { throw new Error("Wrong transient timing or startup mode"); }
          if (!transient && draft[0]?.value !== "LIN 3 10 1010") { throw new Error("Row 1: .ac point count is invalid"); }
          if (!temporary) { rows = draft.filter((row) => row.command && row.value); }
          const result = transient ? {
            id: "spice-tran", title: "Transient Analysis", engine: "Built-in solver", summary: "6 samples",
            domain: "time", curveWidth: 2, table: { columns: ["time", "V(2)"], rows: [[50e-6, 0.47], [80e-6, 0.74], [110e-6, 0.98], [140e-6, 1.21], [170e-6, 1.43], [200e-6, 1.64]] },
          } : {
            id: "spice-ac", title: "AC Transfer Characteristic", engine: "Built-in solver", summary: "4 samples",
            domain: "frequency", curveWidth: 2, table: { columns: ["Frequency", "V(2)"], rows:
              [[10, 5], [10 + 1000 / 3, 5], [1010 - 1000 / 3, 5], [1010, 5]] },
          };
          return {
            document: { ...snapshot, modified: !temporary },
            status: { sources: [], canRepeat: false, result, helpAvailable: false },
            published: true, issues: [],
          };
        }
        case "change_spice_commands": {
          if (args.session !== "spice-session") { throw new Error("Wrong session"); }
          const action = args.action as SpiceCommandAction;
          if (action.type === "cancel") { return null; }
          if (action.type === "check") {
            if (action.rows[0]?.value === "1u 20e+") { throw new Error("Row 1: .tran final time is invalid"); }
            if (action.rows[0]?.command.toLowerCase() !== ".tran") { throw new Error("Wrong directive"); }
            return null;
          }
          if (action.rows.some((row) => row.value === "refused")) { throw new Error("Circuit changed"); }
          rows = action.rows.filter((row) => row.command && row.value);
          return { ...snapshot, modified: true, notes: action.type === "place" ? [{
            id: 1, kind: "Text", purpose: "SpiceCommands", at: { x: 2, y: 3 },
            text: rows.map((row) => `${row.command} ${row.value}`).join("\n"),
          }] : [] };
        }
        default: return null;
      }
    } } });
  }, emptySnapshot);
});

test("Execute forwards transient timing and startup and opens the time-domain result", async ({ page }) =>
{
  await page.goto("/");
  const editor = await open(page);
  await editor.getByLabel("Command 1").fill(".tran");
  await editor.getByLabel("Value 1").fill("29u 200u 50u 5u UIC");
  await editor.getByRole("button", { name: "Execute", exact: true }).click();
  await expect(editor).toHaveCount(0);
  await expect(page.getByRole("tabpanel", { name: "Curves" })).toContainText("Transient Analysis");
  await open(page);
  await expect(editor.getByLabel("Value 1")).toHaveValue("29u 200u 50u 5u UIC");
});

test("native TSC commands run once with storage and placement disabled", async ({ page }) =>
{
  await page.goto("/?native");
  const editor = await open(page);
  await expect(editor).toContainText("These commands run once");
  await expect(editor).toContainText("The draft comes from the schematic’s SPICE note.");
  await expect(editor.getByRole("button", { name: "OK", exact: true })).toBeDisabled();
  await expect(editor.getByRole("button", { name: "Add to schematic" })).toBeDisabled();
  await editor.getByLabel("Value 1").fill("LIN 3 10 1010");
  await editor.getByRole("button", { name: "Execute", exact: true }).click();
  await expect(page.getByRole("tabpanel", { name: "Curves" })).toContainText("AC Transfer Characteristic");
  await open(page);
  await expect(editor.getByLabel("Value 1")).toHaveValue("DEC 10 1 1k");
});

async function open(page: Page)
{
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.locator('[data-command-id="mnSpiceCommands"]').click();
  return page.getByRole("dialog", { name: "SPICE Command Editor" });
}

test("the schematic Analysis menu edits, places and reopens stored SPICE commands", async ({ page }) =>
{
  await page.goto("/");
  const editor = await open(page);
  await expect(editor.getByLabel("Value 1")).toHaveValue("DEC 10 1 1k");
  await expect(editor.getByRole("button", { name: "Execute" })).toBeEnabled();
  await editor.getByRole("button", { name: "Add", exact: true }).click();
  await editor.getByLabel("Command 2").focus();
  await expect(editor.getByRole("option", { name: ".ac", exact: true })).toHaveCount(0);
  await editor.getByLabel("Choose command").selectOption(".tran");
  await expect(editor.getByText("Transient hint")).toBeVisible();
  await editor.getByLabel("Value 2").fill("1u 20u");
  await editor.getByRole("button", { name: "Add to schematic" }).click();
  await expect(editor).toHaveCount(0);
  await expect(page.locator(".schematic")).toContainText(".tran 1u 20u");

  await open(page);
  await expect(editor.getByLabel("Value 2")).toHaveValue("1u 20u");
  await editor.getByRole("button", { name: "Delete", exact: true }).click();
  await editor.getByRole("button", { name: "Cancel", exact: true }).click();
  await open(page);
  await expect(editor.getByLabel("Value 2")).toHaveValue("1u 20u");
});

test("Execute retains an invalid draft and routes a corrected draft to the results", async ({ page }) =>
{
  await page.goto("/");
  const editor = await open(page);
  await editor.getByLabel("Value 1").fill("LIN 0 10 1010");
  await editor.getByRole("button", { name: "Execute", exact: true }).click();
  await expect(editor.getByRole("alert")).toContainText("Row 1: .ac point count is invalid");
  await expect(editor.getByLabel("Value 1")).toHaveValue("LIN 0 10 1010");
  await editor.getByLabel("Value 1").fill("LIN 3 10 1010");
  await editor.getByRole("button", { name: "Execute", exact: true }).click();
  await expect(editor).toHaveCount(0);
  await expect(page.getByRole("tabpanel", { name: "Curves" })).toContainText("AC Transfer Characteristic");
  await open(page);
  await expect(editor.getByLabel("Value 1")).toHaveValue("LIN 3 10 1010");
});

test("a refused edit stays open and can be corrected before accepting", async ({ page }) =>
{
  await page.goto("/");
  const editor = await open(page);
  await editor.getByLabel("Value 1").fill("refused");
  await editor.getByRole("button", { name: "OK", exact: true }).click();
  await expect(editor.getByRole("alert")).toContainText("Circuit changed");
  await expect(editor.getByLabel("Value 1")).toHaveValue("refused");
  await editor.getByLabel("Value 1").fill("LIN 20 1 1k");
  await editor.getByRole("button", { name: "OK", exact: true }).click();
  await expect(editor).toHaveCount(0);
  await open(page);
  await expect(editor.getByLabel("Value 1")).toHaveValue("LIN 20 1 1k");
});

test("syntax check reports a transient error and success without saving or closing", async ({ page }) =>
{
  await page.goto("/");
  const editor = await open(page);
  await editor.getByLabel("Command 1").fill(".tran");
  await editor.getByLabel("Value 1").fill("1u 20e+");
  await editor.getByRole("button", { name: "Syntax check", exact: true }).click();
  await expect(editor.getByRole("alert")).toContainText(".tran final time is invalid");
  await expect(editor.getByLabel("Value 1")).toHaveValue("1u 20e+");
  await editor.getByLabel("Value 1").fill("50ns 20u");
  await editor.getByRole("button", { name: "Syntax check", exact: true }).click();
  await expect(editor.getByText("Syntax check passed.")).toBeVisible();
  await editor.getByRole("button", { name: "Cancel", exact: true }).click();
  await open(page);
  await expect(editor.getByLabel("Value 1")).toHaveValue("DEC 10 1 1k");
});
