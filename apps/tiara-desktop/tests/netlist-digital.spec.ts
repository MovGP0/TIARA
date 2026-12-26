import { test, expect } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import type { NetlistEditorAction } from "../src/netlist-editor/types";
import type { DigitalReport } from "../src/netlist-editor/DigitalAnalysis";
import { mockTauri } from "./fixtures/tauri";

const adder = "Half adder\nUab STIM(2,11) $G_DPWR $G_DGND a b IO_STM TIMESTEP=1ns\n+ 0c 00 +5c 01 +5c 10 +5c 11\nUs XOR $G_DPWR $G_DGND a b sum delays IO_STD\nUc AND(2) $G_DPWR $G_DGND a b carry delays IO_STD\n.model delays UGATE (TPLHTY=2ns TPHLTY=1ns)\n.tran 1n 20n\n.end";

test("Digital Transient runs the edited half adder, switches delay model and rejects a replaced session", async ({ page }, info) =>
{
  await mockTauri(page, ({ empty, adder }) =>
  {
    const snapshot = { ...empty, format: "tsm", access: "edit", name: "Circuit", documentId: "a", interactiveOwner: "a:[]",
      documents: [{ id: "a", name: "Circuit", modified: false }] };
    const editor = { session: "one", revision: 1, generation: 1, pendingAction: null, openReady: false, warningsVisible: true,
      fileName: "adder.cir", modified: false, readOnly: false, text: "Before edit\n.end", selectionMode: "normal",
      selection: { start: 0, end: 0 }, search: { open: false, replaceOpen: false, options: {}, replaceOptions: {} } };
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: {
      invoke: async (method: string, args: Record<string, unknown> = {}) =>
      {
        if (method === "analysis_status") { return { sources: [], canRepeat: false, result: null }; }
        if (method === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (method !== "netlist_editor_dialog") { return snapshot; }
        const action = args.action as NetlistEditorAction;
        if (action.type !== "change") { return { ...editor }; }
        if (action.session !== editor.session || action.revision !== editor.revision) { throw new Error("Stale revision"); }
        editor.revision++;
        const command = action.command;
        if (command.type === "text") { editor.text = command.text; editor.modified = true; return { ...editor }; }
        if (command.type !== "analyze" || command.request.family !== "digital" || command.request.settings.kind !== "digitalTransient"
          || command.text !== adder || command.text !== editor.text || command.generation !== editor.generation)
        { throw new Error("Incorrect source or command"); }
        const { ideal = false, end } = command.request.settings;
        const low = (atPs: number) => ({ atPs, level: "low" as const });
        const high = (atPs: number) => ({ atPs, level: "high" as const });
        const data: DigitalReport = {
          kind: "digitalTransient", startPs: 0, endPs: end === "25n" ? 25000 : 20000, ideal,
          lanes: [
            ["a", [low(0), high(10000)]],
            ["b", [low(0), high(5000), low(10000), high(15000)]],
            ["sum", [low(0), high(ideal ? 5000 : 7000), low(ideal ? 15000 : 16000)]],
            ["carry", [low(0), high(ideal ? 15000 : 17000)]],
          ],
        };
        return { ...editor, session: end === "30n" ? "replacement" : editor.session,
          compilation: { success: true, message: "Four lanes", transfer: { type: "digital", data } } };
      },
    } });
  }, { empty: emptySnapshot, adder });
  await page.goto("/");
  await page.getByRole("menuitem", { name: "Tools", exact: true }).click();
  await page.locator('[data-command-id="mnSPiceEditor"]').click();
  const source = page.getByLabel("Netlist source", { exact: true });
  await source.fill(adder);
  await page.getByLabel("Netlist Editor menu", { exact: true }).getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.screenshot({ path: info.outputPath("editor-analysis.png") });
  await page.locator('[data-command-id="MIDigitalTransient"]').click();
  const dialog = page.getByRole("dialog", { name: "Digital Transient" });
  await expect(dialog.getByRole("img", { name: "Digital waveforms" })).toBeVisible();
  await expect(dialog.locator(".digital-waveform")).toHaveCount(4);
  const axis = dialog.locator("[data-axis-tick=x]").last();
  expect(await axis.evaluate(tick => tick.getBoundingClientRect().right <= tick.closest("svg")!.getBoundingClientRect().right)).toBe(true);
  await dialog.screenshot({ path: info.outputPath("digital-transient.png") });
  await dialog.getByRole("button", { name: "Table" }).click();
  await dialog.getByLabel("Curve", { exact: true }).selectOption({ label: "carry" });
  const transitions = dialog.getByRole("table", { name: "Digital transitions" });
  await expect(transitions).toContainText("1.7e-8");
  await dialog.getByLabel("Ideal gates").check();
  await dialog.getByLabel("Stop time").fill("25n");
  await dialog.getByRole("button", { name: "Run" }).click();
  await expect(transitions).toContainText("1.5e-8");
  await expect(dialog.locator("footer")).toContainText("25");
  await dialog.getByLabel("Stop time").fill("30n");
  await dialog.getByRole("button", { name: "Run" }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByRole("alert")).toContainText("does not belong");
  await expect(source).toHaveValue(adder);
});
