import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import type { NetlistEditorAction } from "../src/netlist-editor/types";
import type { SymbolicReport } from "../src/netlist-editor/SymbolicAnalysis";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

const draft = "RC filter\nV1 In 0 DC 6 AC 3 90\nR1 In Out 1k\nI2 0 Out DC 0 AC 1m\nC1 Out 0 1u\n.END";

test.beforeEach(async ({ page }) =>
{
  await mockTauri(page, ({ empty, draft }) =>
  {
    const snapshot = { ...empty, format: "tsm", access: "edit", name: "Circuit", documentId: "a", interactiveOwner: "a:[]",
      documents: [{ id: "a", name: "Circuit", modified: false }] };
    const info = { session: "symbolic", revision: 1, generation: 3, pendingAction: null, openReady: false, warningsVisible: true,
      fileName: "edited.cir", modified: false, readOnly: false, text: "Old draft\n.END",
      selection: { start: 0, end: 0 }, selectionMode: "normal", search: { open: false, replaceOpen: false, options: {}, replaceOptions: {} } };
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: {
      invoke: async (method: string, args: { action?: NetlistEditorAction } = {}) =>
      {
        if (method === "analysis_status") { return { sources: [], canRepeat: false, result: null }; }
        if (method === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (method !== "netlist_editor_dialog") { return snapshot; }
        const action = args.action;
        if (action?.type !== "change") { return { ...info }; }
        if (action.session !== info.session || action.revision !== info.revision) { throw new Error("Wrong owner"); }
        info.revision++;
        const command = action.command;
        if (command.type === "text") { info.text = command.text; info.modified = true; return { ...info }; }
        if (command.type !== "analyze" || command.request.family !== "symbolic"
          || command.text !== info.text || command.generation !== info.generation) { throw new Error("Wrong command or draft"); }
        if (info.text !== draft)
        {
          return { ...info, selection: { start: 0, end: 3 }, compilation: { success: false, message: "No devices in the circuit." } };
        }
        const { kind, node = "Out", source } = command.request.settings;
        const transfer = ["acTransfer", "acSemiSymbolicTransfer", "polesAndZeros"].includes(kind);
        const ac = ["acSymbolicResult", "acSemiSymbolicResult"].includes(kind);
        const input = transfer ? (source ?? "V1") : undefined;
        const gain = input === "I2" ? "R1" : "1";
        const expressions = {
          dcSymbolicResult: "V(Out) = V1 + R1·I2", dcSemiSymbolicResult: "V(Out) = V1 + 1000·I2",
          acSymbolicResult: "V(Out) = (V1 + R1·I2) / (1 + R1·C1·s)",
          acSemiSymbolicResult: "V(Out) = (V1 + 1000·I2) / (1 + 0.001·s)",
          acTransfer: "V(" + node + ") / " + input + " = " + (node === "Out" ? gain + " / (1 + R1·C1·s)" : input === "V1" ? "1" : "0"),
          acSemiSymbolicTransfer: "V(Out) / V1 = 1 / (1 + 0.001·s)", polesAndZeros: "V(Out) / V1 = 1 / (1 + 0.001·s)",
          semiSymbolicTransient: "V(Out, t) = 6 - 6·exp(-1000·t)",
        };
        const data: SymbolicReport = { kind, node, source: input, nodes: ["In", "Out"], sources: ["V1", "I2"],
          expression: expressions[kind], text: kind.startsWith("dc") ? "V(Out) = 6 V" : "RC filter",
          drives: ac ? [{ name: "V1", magnitude: 3, degrees: 90 }, { name: "I2", magnitude: 0.001, degrees: 0 }] : [],
          roots: kind === "polesAndZeros" ? { poles: [[-1000, 0]], zeros: [] } : undefined };
        return { ...info, compilation: { success: true, message: "Solved", transfer: { type: "symbolic", data } } };
      }
    } });
  }, { empty: emptySnapshot, draft });
  await page.goto("/");
  await page.getByRole("menuitem", { name: "Tools", exact: true }).click();
  await page.locator('[data-command-id="mnSPiceEditor"]').click();
});

async function open(page: Page, id: string)
{
  await page.getByLabel("Netlist Editor menu", { exact: true }).getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.locator('[data-command-id="MISymbolic"]').hover();
  await page.locator('[data-command-id="' + id + '"]').click();
}

test("all eight Symbolic menu commands analyze the current unsaved draft", async ({ page }) =>
{
  test.slow();
  const field = page.getByLabel("Netlist source", { exact: true });
  await field.fill(draft);
  const commands = [
    ["MIDCResult", "DC Result", "V(Out) = V1 + R1·I2"],
    ["MISemisymbolicDCResult", "Semi-symbolic DC Result", "V(Out) = V1 + 1000·I2"],
    ["MIACResult", "AC Result", "V(Out) = (V1 + R1·I2) / (1 + R1·C1·s)"],
    ["MISemisymbolicACResult", "Semi-symbolic AC Result", "V(Out) = (V1 + 1000·I2) / (1 + 0.001·s)"],
    ["MIACTransfer", "AC transfer", "V(Out) / V1 = 1 / (1 + R1·C1·s)"],
    ["MISemisymbolicACTransfer", "Semi-symbolic AC transfer", "V(Out) / V1 = 1 / (1 + 0.001·s)"],
    ["MIPolesandZeros", "Poles and Zeros", "V(Out) / V1 = 1 / (1 + 0.001·s)"],
    ["MISemisymbolicTransient", "Semi-symbolic transient", "V(Out, t) = 6 - 6·exp(-1000·t)"],
  ];
  for (const [id, title, expression] of commands)
  {
    await open(page, id);
    const dialog = page.getByRole("dialog", { name: title, exact: true });
    await expect(dialog.getByLabel("Symbolic expression")).toHaveValue(expression);
    if (title.endsWith("AC Result"))
    {
      const drives = dialog.getByRole("table", { name: "AC sources" });
      await expect(drives.getByText("90°")).toBeVisible();
      await expect(drives.getByText("1 mA")).toBeVisible();
    }
    if (id === "MIPolesandZeros")
    {
      await expect(dialog.getByRole("table", { name: "Poles" })).toContainText("-1000");
      await expect(dialog.getByText("Zeros (0)")).toBeVisible();
    }
    await dialog.getByRole("button", { name: "Close", exact: true }).click();
    await expect(field).toHaveValue(draft);
  }
});

test("symbolic diagnostics select the source, then transfer choices rerun the corrected draft", async ({ page }) =>
{
  await open(page, "MIACTransfer");
  await expect(page.getByText("No devices in the circuit.")).toBeVisible();
  const field = page.getByLabel("Netlist source", { exact: true });
  expect(await field.evaluate((el: HTMLTextAreaElement) => el.value.slice(el.selectionStart, el.selectionEnd))).toBe("Old");
  await field.fill(draft);
  await open(page, "MIACTransfer");
  const dialog = page.getByRole("dialog", { name: "AC transfer", exact: true });
  await dialog.getByLabel("Input source").selectOption("I2");
  await expect(dialog.getByRole("status")).toContainText("Calculate to update");
  await dialog.getByRole("button", { name: "Calculate" }).click();
  await expect(dialog.getByLabel("Symbolic expression")).toHaveValue("V(Out) / I2 = R1 / (1 + R1·C1·s)");
  await dialog.getByLabel("Output node").selectOption("In");
  await dialog.getByRole("button", { name: "Calculate" }).click();
  await expect(dialog.getByLabel("Symbolic expression")).toHaveValue("V(In) / I2 = 0");
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(field).toHaveValue(draft);
});
