import { test, expect, type Page, type Locator } from "@playwright/test";
import { join } from "node:path";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

const divider = "Vin := 12;\nR1 := 1k;\nR2 := 2k;\nVout := Vin*R2/(R1+R2);\nVout =";

interface Session
{
  runs: { source: string; evaluate: boolean }[];
  saves: { source: string; saveAs: boolean }[];
  resets: number;
  helps: number;
  stops: number;
  dirty: boolean;
  clipboard: string;
  holdOpen: boolean;
  finishOpen?: () => void;
  finishRun?: () => void;
}
type Browser = Window & typeof globalThis & { interpreterFixture: Session };

async function capture(window: Locator, name: string)
{
  const path = process.env.TIARA_TEXT_SCREENSHOTS;
  if (path) { await window.screenshot({ path: join(path, name + ".png") }); }
}

async function setup(page: Page, shortcut = false)
{
  await mockTauri(page, ({ snapshot, divider }) =>
  {
    const analysis = { sources: [], result: null, canRepeat: false, helpAvailable: true, pages: [] };
    const session: Session = { runs: [], saves: [], resets: 0, helps: 0, stops: 0, dirty: false, clipboard: "", holdOpen: false };
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: {
      readText: async () => session.clipboard,
      writeText: async (text: string) => { session.clipboard = text; },
    } });
    Object.assign(window, { isTauri: true, interpreterFixture: session, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { source: string; evaluate: boolean; saveAs: boolean; dirty: boolean; draft?: { body: string } }) =>
      {
        switch (command)
        {
          case "snapshot": return snapshot;
          case "analysis_status": return analysis;
          case "interactive_status": return { owner: snapshot.interactiveOwner, epoch: "1", mode: "dc",
            page: null, running: false, busy: false, session: null, notice: null, analysis };
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          case "open_interpreter":
            if (session.holdOpen) { await new Promise<void>(resolve => { session.finishOpen = resolve; }); }
            return { source: divider.replaceAll("\n", "\r\n"), path: "D:\\Examples\\Divider.ipr" };
          case "new_interpreter": session.resets++; return;
          case "interpreter_dirty": session.dirty = args.dirty; return;
          case "save_interpreter":
            session.saves.push({ source: args.source, saveAs: args.saveAs });
            if (args.source === "Cancel") { return null; }
            if (args.source === "Stale" && !args.saveAs) { throw new Error("The program changed on disk. Use Save As to keep your edits."); }
            return args.saveAs ? "D:\\Examples\\Updated.ipr" : "D:\\Examples\\Divider.ipr";
          case "help_interpreter": session.helps++; return;
          case "run_interpreter":
            session.runs.push({ source: args.source, evaluate: args.evaluate });
            if (args.source === "Busy")
            {
              await new Promise<void>(resolve => { session.finishRun = resolve; });
              return { output: "", diagnostic: { line: 1, column: 1, message: "Execution stopped." } };
            }
            if (args.evaluate && args.source === "6*7") { return { output: "42" }; }
            if (!args.evaluate && args.source === divider) { return { output: "Vout = [8]" }; }
            return { output: "", diagnostic: { line: 2, column: 9, message: "Division by zero." } };
          case "stop_interpreter": session.stops++; session.finishRun?.(); return;
          case "translate_equation": return "Vout := 8;\nVout =";
          case "equation_capabilities": return { windowsHelp: false, nativeClipboard: false, mathcad: false };
          case "prepare_result_text": return {
            lines: [[{ type: "text", value: args.draft!.body }]], lineHeight: 1, exponentSize: 0.7,
            exponentOverlap: 0.1, indexSize: 0.7, indexOverlap: 0.1, fractionDistance: 0.2, specialOverlap: 0.1,
          };
          default: return null;
        }
      },
    } });
  }, { snapshot: { ...emptySnapshot, interactiveOwner: "interpreter-owner" }, divider });
  await page.goto("/");
  const tools = page.getByRole("menuitem", { name: "Tools", exact: true });
  await expect(tools).toBeVisible();
  if (shortcut) { await page.keyboard.press("Control+Shift+i"); }
  else
  {
    await tools.click();
    await page.locator('[data-command-id="mnInterpreter"]').click();
  }
  const panel = page.getByRole("dialog", { name: "Interpreter", exact: true });
  const source = panel.getByLabel("Interpreter source");
  await expect(source).toBeFocused();
  const output = panel.getByRole("region", { name: "Interpreter output" });
  const prompt = page.getByRole("dialog", { name: "Replace Interpreter program?" });
  const state = () => page.evaluate(() =>
  {
    const { runs, saves, resets, helps, stops, dirty, clipboard } = (window as Browser).interpreterFixture;
    return { runs, saves, resets, helps, stops, dirty, clipboard };
  });
  const button = (name: string) => panel.getByRole("button", { name, exact: true });
  const select = (start: number, end: number) => source.evaluate((pane: HTMLTextAreaElement, range) =>
  {
    pane.focus();
    pane.setSelectionRange(range.start, range.end);
    pane.dispatchEvent(new Event("select", { bubbles: true }));
  }, { start, end });
  const selected = () => source.evaluate((pane: HTMLTextAreaElement) => pane.value.slice(pane.selectionStart, pane.selectionEnd));
  return { panel, source, output, prompt, button, state, tools, select, selected };
}

test("the Interpreter shortcut runs the unsaved divider, evaluates a selection and focuses the diagnostic", async ({ page }) =>
{
  const { source, panel, output, button, state, select } = await setup(page, true);
  await source.fill(divider);
  await source.press("F9");
  await expect(output).toContainText("Vout = [8]");
  await expect(panel.getByRole("status")).toHaveText("Successfully compiled");
  expect(await source.evaluate((pane: HTMLTextAreaElement) => pane.selectionStart)).toBe(divider.lastIndexOf("\n") + 1);
  expect((await state()).saves).toHaveLength(0);
  await capture(panel, "interpreter-divider");
  await source.fill("expression 6*7");
  await select(11, 14);
  await button("Evaluate").click();
  await expect(output).toContainText("42");
  expect((await state()).runs).toEqual([{ source: divider, evaluate: false }, { source: "6*7", evaluate: true }]);
  await source.fill("R := 10;\n  I := 8/0;");
  await button("Run").click();
  await expect(output.getByRole("alert")).toContainText("Line 2, column 9 · Division by zero.");
  await expect(source).toBeFocused();
  expect(await source.evaluate((pane: HTMLTextAreaElement) => pane.selectionStart)).toBe(17);
  await capture(panel, "interpreter-diagnostic");
  await source.press("F1");
  await expect.poll(async () => (await state()).helps).toBe(1);
});

test("Interpreter IPR commands preserve dirty edits on cancellation, hide and save failure", async ({ page }) =>
{
  const { source, panel, prompt, button, state, tools } = await setup(page);
  await source.press("Control+o");
  await expect(source).toHaveValue(divider);
  await expect(panel.locator("header")).toContainText("Divider.ipr");
  await source.fill("Cancel");
  await source.press("Control+n");
  await prompt.getByRole("button", { name: "Save first" }).click();
  await expect(button("New")).toBeEnabled();
  await expect(source).toHaveValue("Cancel");
  await expect.poll(async () => (await state()).dirty).toBe(true);
  await button("Close Interpreter").click();
  await expect(panel).toBeHidden();
  await tools.click();
  await page.locator('[data-command-id="mnInterpreter"]').click();
  await expect(source).toHaveValue("Cancel");
  await source.fill("Stale");
  await source.press("Control+s");
  await expect(panel.getByRole("alert")).toContainText("changed on disk");
  await expect(source).toHaveValue("Stale");
  await button("Save As…").click();
  await expect(panel.locator("header")).toContainText("Updated.ipr");
  await expect.poll(async () => (await state()).dirty).toBe(false);
  expect((await state()).saves).toEqual([{ source: "Cancel", saveAs: false }, { source: "Stale", saveAs: false },
    { source: "Stale", saveAs: true }]);
  await button("New").click();
  await expect(source).toHaveValue("");
  expect((await state()).resets).toBe(1);
});

test("Interpreter edit commands target only the program and group confirmed replacement", async ({ page }) =>
{
  const { source, panel, select, selected, state } = await setup(page);
  await source.fill("R R1 R R");
  await select(0, 1);
  await panel.getByRole("menuitem", { name: "Edit", exact: true }).click();
  await panel.locator('[data-command-id="miCut"]').click();
  await expect(source).toHaveValue(" R1 R R");
  expect((await state()).clipboard).toBe("R");
  await source.press("Control+z");
  await expect(source).toHaveValue("R R1 R R");
  await source.press("Control+f");
  const find = page.getByRole("dialog", { name: "Find", exact: true });
  await find.getByLabel("Search for").fill("R");
  await find.getByLabel("Whole words only").check();
  await find.getByRole("button", { name: "OK", exact: true }).click();
  await expect.poll(selected).toBe("R");
  await source.press("F3");
  expect(await source.evaluate((pane: HTMLTextAreaElement) => pane.selectionStart)).toBe(5);
  await source.press("Control+r");
  const replace = page.getByRole("dialog", { name: "Replace", exact: true });
  await replace.getByLabel("Replace with").fill("Load");
  await replace.getByRole("button", { name: "OK", exact: true }).click();
  await page.getByRole("dialog", { name: "Replace this match?" }).getByRole("button", { name: "Yes to all" }).click();
  await expect(source).toHaveValue("Load R1 Load Load");
  await source.press("Control+z");
  await expect(source).toHaveValue("R R1 R R");
});

test("Interpreter stop requests cancellation once and keeps the source", async ({ page }) =>
{
  const { source, output, panel, button, state } = await setup(page);
  await source.fill("Busy");
  await button("Run").click();
  await expect(button("Stop")).toBeEnabled();
  await expect(source).not.toBeEditable();
  await source.press("F9");
  await button("Stop").click();
  await expect(output).toContainText("Execution stopped.");
  await expect(panel.getByRole("status")).toHaveText("Stopped");
  expect((await state()).runs).toHaveLength(1);
  expect((await state()).stops).toBe(1);
  await expect(source).toHaveValue("Busy");
});

test("Equation Editor translation waits for an active Open and never runs the generated program", async ({ page }) =>
{
  const { source, tools, prompt, state, panel, button } = await setup(page);
  await page.evaluate(() => { (window as Browser).interpreterFixture.holdOpen = true; });
  await button("Open…").click();
  await expect(source).not.toBeEditable();
  await tools.click();
  await page.locator('[data-command-id="mnSymbolicResults"]').click();
  const equation = page.getByRole("dialog", { name: "Equation Editor" });
  await equation.getByLabel("Equation source").fill("Vout = 8");
  await equation.getByRole("button", { name: "View", exact: true }).click();
  const generate = equation.locator('[data-command-id="EEInterpreterBtn"]');
  await generate.click();
  await expect(source).toBeFocused();
  await expect(prompt).toHaveCount(0);
  await page.evaluate(() => (window as Browser).interpreterFixture.finishOpen?.());
  await expect(prompt).toBeVisible();
  await expect(source).toHaveValue(divider);
  await prompt.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(source).toHaveValue(divider);
  await source.fill("Unsaved work");
  await generate.click();
  await prompt.getByRole("button", { name: "Discard changes" }).click();
  await expect(source).toHaveValue("Vout := 8;\nVout =");
  await expect(panel.locator("header")).toContainText("noname.ipr *");
  expect((await state()).runs).toHaveLength(0);
  expect((await state()).resets).toBe(1);
  await expect(equation.getByLabel("Equation source")).toHaveValue("Vout = 8");
});
