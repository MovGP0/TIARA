import { expect, test, type Page } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

const bench = `\`timescale 1ns/1ps
module Probe;
  logic a;
  initial begin
    a = 0;
    #5 a = 1;
    #1 assert (a == 1);
    $display("a = %b", a);
  end
endmodule
`;
const report = "a = 1\nAssertions: 1 passed, 0 failed";

async function open(page: Page)
{
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.locator('[data-command-id="draft-system-verilog"]').click();
  const dialog = page.getByRole("dialog", { name: "SystemVerilog Test Bench" });
  await expect(dialog).toBeVisible();
  return dialog;
}

test.beforeEach(async ({ page }) => {
  await mockTauri(page, ({ empty, bench, report }) => {
    const snapshot = { ...empty, format: "tsm", access: "edit", interactiveOwner: "a:[]", documentId: "a" };
    const title = "SystemVerilog Test Bench";
    const result = { id: "sv", title, engine: "SystemVerilog", summary: "1 signal", domain: "archive",
      table: { columns: [], rows: [] }, archive: { plots: [{ title, xLabel: "Time (s)", yLabel: "Logic state", logarithmic: false,
        xRange: [0, 80e-9], curves: [], digital: [
          { name: "Probe.a", members: [], events: [{ time: 0, value: "0" }, { time: 5e-9, value: "1" }] },
        ] }] } };
    const analysis = { sources: [], canRepeat: false, helpAvailable: false, result,
      pages: [{ id: result.id, title, name: title, summary: result.summary }] };
    const state = { runs: [] as unknown[], loaded: bench as string | null, saved: [] as unknown[], save: false };
    Object.assign(window, { isTauri: true, benchState: state, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) => {
        switch (command) {
          case "analysis_status": return state.runs.length ? analysis : { sources: [], canRepeat: false, result: null };
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          case "load_system_verilog": return state.loaded;
          case "save_system_verilog": state.saved.push(args.source); return state.save;
          case "run_system_verilog": {
            state.runs.push(args);
            await new Promise(resolve => setTimeout(resolve, 50));
            if (args.owner !== snapshot.interactiveOwner) throw new Error("Missing active owner");
            if (String(args.source).includes("broken")) throw new Error("SystemVerilog line 45, column 9: unsupported statement");
            if (String(args.source).includes("a == 0")) return { analysis,
              report: "SystemVerilog line 7, column 8: assertion failed\nAssertions: 0 passed, 1 failed" };
            return { analysis, report };
          }
        }
        return snapshot;
      },
    } });
  }, { empty: emptySnapshot, bench, report });
  await page.goto("/");
});

function state(page: Page)
{
  return page.evaluate(() => (window as unknown as { benchState: { runs: unknown[]; saved: string[] } }).benchState);
}

test("SystemVerilog file actions protect unsaved edits and keep the draft through close", async ({ page }) => {
  const dialog = await open(page);
  const source = dialog.getByLabel("SystemVerilog source");
  const example = await source.inputValue();
  expect(example).toContain("module ");
  await expect(dialog.getByLabel("End time [s]")).toHaveValue("80n");
  await expect(dialog.getByLabel("Top module")).toHaveValue("");
  await dialog.getByRole("button", { name: "Load .sv…" }).click();
  await expect(source).toHaveValue(bench);
  await expect(dialog.locator('pre[data-language="verilog"] [data-token="keyword"]').filter({ hasText: "assert" })).toHaveCount(1);
  const edited = bench + "// <tag> still text\n";
  await source.fill(edited);
  await dialog.getByLabel("Top module").fill("Probe");
  await dialog.getByLabel("End time [s]").fill("12n");
  await dialog.getByRole("button", { name: "Load .sv…" }).click();
  await expect(dialog.getByRole("alert")).toContainText("unsaved");
  await dialog.getByRole("button", { name: "Keep editing" }).click();
  await dialog.getByRole("button", { name: "Save as…" }).click();
  await expect(dialog).toContainText("Unsaved edits");
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await open(page);
  await expect(source).toHaveValue(edited);
  await expect(dialog.getByLabel("Top module")).toHaveValue("Probe");
  await expect(dialog.getByLabel("End time [s]")).toHaveValue("12n");
  await page.evaluate(() => Object.assign((window as unknown as { benchState: object }).benchState, { save: true, loaded: null }));
  await dialog.getByRole("button", { name: "Load .sv…" }).click();
  await expect(source).toHaveValue(edited);
  await source.press("Control+s");
  await expect(dialog).toContainText("Source saved.");
  expect((await state(page)).saved).toEqual([edited, edited]);
  await source.fill(bench);
  await dialog.getByRole("button", { name: "Reset to example" }).click();
  await dialog.getByRole("button", { name: "Replace source" }).click();
  await expect(source).toHaveValue(example);
  await expect(dialog.getByLabel("End time [s]")).toHaveValue("80n");
  await expect(dialog.getByLabel("Top module")).toHaveValue("");
});

test("compiler and assertion locations select Unicode source correctly and edits invalidate previous waves", async ({ page }) => {
  const dialog = await open(page);
  const source = dialog.getByLabel("SystemVerilog source");
  const run = dialog.getByRole("button", { name: "Run", exact: true });
  const show = dialog.getByRole("button", { name: "Show waveforms" });
  await source.fill("");
  await expect(run).toBeDisabled();
  const broken = "\n".repeat(44) + "/*🔬*/   broken\n";
  await source.fill(broken);
  await source.press("F5");
  await expect(dialog.getByRole("alert")).toContainText("unsupported statement");
  await expect(show).toBeDisabled();
  await dialog.getByRole("button", { name: "Go to line 45, column 9" }).click();
  await expect(source).toBeFocused();
  await expect(source).toHaveJSProperty("selectionStart", broken.indexOf("broken"));
  await expect(source).toHaveJSProperty("selectionEnd", broken.indexOf("broken") + 1);
  expect(await source.evaluate(field => field.scrollTop)).toBeGreaterThan(0);
  await source.fill(bench.replace("a == 1", "a == 0"));
  await run.click();
  await expect(dialog.getByRole("status")).toContainText("1 failed");
  await dialog.getByRole("button", { name: "Go to line 7, column 8" }).click();
  await expect(source).toHaveJSProperty("selectionStart", bench.indexOf("assert"));
  await expect(show).toBeEnabled();
  await source.fill(bench);
  await expect(show).toBeDisabled();
  await dialog.getByLabel("Top module").fill(" Probe ");
  await dialog.getByLabel("End time [s]").fill("15n");
  await run.click();
  await expect(dialog.getByRole("status")).toHaveText(report);
  expect((await state(page)).runs.at(-1)).toEqual({ owner: "a:[]", source: bench, top: "Probe", endTime: "15n" });
  await show.click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByRole("img", { name: "Digital waveforms", exact: true }).first()).toContainText("Probe.a");
});

test("the light editor fits a narrow window and keeps the gutter aligned at the last line", async ({ page }) => {
  await page.getByRole("button", { name: "Toggle theme" }).click();
  await expect(page.locator(".workbench")).toHaveAttribute("data-theme", "light");
  const dialog = await open(page);
  await page.setViewportSize({ width: 610, height: 850 });
  const source = dialog.getByLabel("SystemVerilog source");
  await source.fill(bench + ("// " + "Long comment. ".repeat(20) + "\n").repeat(60));
  const top = await source.evaluate(field => {
    field.scrollTop = field.scrollHeight;
    field.scrollLeft = 150;
    return field.scrollTop;
  });
  expect(top).toBeGreaterThan(0);
  await expect(dialog.locator(".sv-lines pre")).toHaveCSS("transform", `matrix(1, 0, 0, 1, 0, -${top})`);
  const layer = dialog.locator(".source-editor pre");
  await expect(layer).toHaveJSProperty("scrollTop", top);
  await expect(layer).toHaveJSProperty("scrollLeft", 150);
  expect(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
  await source.press("F5");
  await expect(dialog.getByRole("status")).toHaveText(report);
  await expect(source).toBeFocused();
});
