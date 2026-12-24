import { test, expect } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

test.beforeEach(async ({ page }) =>
{
  await mockTauri(page, ({ empty }) =>
  {
    const snapshot = { ...empty, format: "tsm", access: "edit", name: "Circuit", documentId: "a", interactiveOwner: "a:[]",
      documents: [{ id: "a", name: "Circuit", modified: false }] };
    const info = { session: "one", revision: 1, generation: 1, pendingAction: null, openReady: false, warningsVisible: true, fileName: "edited.cir", modified: false, readOnly: false,
      text: "Divider \u{1f600}\r\n* \u03a9 note\nV1 1 0 DC 10\rR1 1 2 1k\nR2 2 0\r\n+ 3e\n.OP\n.END\n",
      selection: { start: 0, end: 0 }, selectionMode: "normal", search: { open: false, replaceOpen: false, options: {}, replaceOptions: {} } };
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: {
      invoke: async (method: string, args: Record<string, unknown> = {}) =>
      {
        if (method === "analysis_status") { return { sources: [], canRepeat: false, result: null }; }
        if (method === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (method !== "netlist_editor_dialog") { return snapshot; }
        const action = args.action as { type: string; session: string; revision: number; command: { type: string; text: string; generation: number } };
        if (action.type !== "change") { return { ...info }; }
        if (action.session !== info.session || action.revision !== info.revision) { throw new Error("Stale session"); }
        const command = action.command;
        info.revision++;
        if (command.type === "text") { info.text = command.text; info.modified = true; return { ...info }; }
        if (!["compile", "dcNodalVoltages"].includes(command.type) || command.text !== info.text || command.generation !== info.generation) { throw new Error("Wrong draft"); }
        if (info.text.includes("+ 3e"))
        {
          return { ...info, selection: { start: 57, end: 59 }, compilation: { success: false, message: "Line 6 invalid number" } };
        }
        if (command.type === "dcNodalVoltages")
        {
          if (!info.text.includes("Vref Top 0 -12m")) { throw new Error("Missing edited source"); }
          return { ...info, compilation: { success: true, message: "DC node voltages relative to node 0.",
            voltages: [{ node: "Top", volts: -12e-3 }, { node: "007", volts: -9e-3 }] } };
        }
        if (!info.text.includes("+ 3k")) { throw new Error("Correction missing"); }
        return { ...info, compilation: { success: true, message: "Compiled 3 devices, 0 models and 1 analysis request." } };
      }
    } });
  }, { empty: emptySnapshot });
  await page.goto("/");
  await page.getByRole("menuitem", { name: "Tools", exact: true }).click();
  await page.locator('[data-command-id="mnSPiceEditor"]').click();
});

test("Compile selects the source error and retries the corrected draft from the Analysis menu", async ({ page }) =>
{
  const source = page.getByLabel("Netlist source", { exact: true });
  await page.getByRole("button", { name: "Compile", exact: true }).click();
  await expect(page.getByText("Line 6 invalid number")).toBeVisible();
  expect(await source.evaluate((field: HTMLTextAreaElement) => field.value.slice(field.selectionStart, field.selectionEnd))).toBe("3e");
  await page.keyboard.insertText("3k");
  await expect(source).toHaveValue(/\+ 3k/);
  await page.getByLabel("Netlist Editor menu", { exact: true }).getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.locator('[data-command-id="MICompile"]').click();
  await expect(page.getByText(/Compiled 3 devices/)).toBeVisible();
  await expect(page.getByText("Line 6 invalid number")).toHaveCount(0);
  await expect(page.getByText("edited.cir *", { exact: true })).toBeVisible();
});


test("DC nodal voltages select errors, use the edited draft and disappear on further edits", async ({ page }) =>
{
  const source = page.getByLabel("Netlist source", { exact: true });
  const result = page.getByRole("table", { name: "DC voltages relative to node 0" });
  async function run()
  {
    await page.getByLabel("Netlist Editor menu", { exact: true }).getByRole("menuitem", { name: "Analysis", exact: true }).click();
    await page.locator('[data-command-id="MIDCAnalysis"]').hover();
    await page.locator('[data-command-id="MIDCCalculateNodalVoltages"]').click();
  }
  await run();
  await expect(page.getByText("Line 6 invalid number")).toBeVisible();
  expect(await source.evaluate((field: HTMLTextAreaElement) => field.value.slice(field.selectionStart, field.selectionEnd))).toBe("3e");
  await expect(result).toHaveCount(0);
  const draft = "Test\nVref Top 0 -12m\nR1 TOP 007 1k\nR2 007 0 3k\n.END";
  await source.fill(draft);
  await run();
  await expect(result.getByRole("rowheader", { name: "007" })).toBeVisible();
  await expect(result.getByRole("cell", { name: "-9 mV" })).toHaveAttribute("title", "-0.009 V");
  await expect(result.getByRole("cell", { name: "-12 mV" })).toBeVisible();
  await expect(page.getByText("edited.cir *", { exact: true })).toBeVisible();
  await expect(source).toHaveValue(draft);
  await page.getByRole("button", { name: "Close DC nodal voltages" }).click();
  await expect(result).toHaveCount(0);
  await run();
  await expect(result).toBeVisible();
  await source.fill(draft.replace("3k", "2k"));
  await expect(result).toHaveCount(0);
});
