import { readFileSync } from "node:fs";
import { expect, test, type Page } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import type { Answer, LessonAction, LessonState, Mode, StudentView, TaskSet } from "../src/lessons/types";
import { mockTauri } from "./fixtures/tauri";

const dc = "i := 10 / (1k + 1k)\nResult(i [A])";
const ac = "peak := 10 / 2\nResult2(peak [V], 0 [deg])";
const direct = "i := 5\nSubmit(i [mA])";
const phasor = "v := 10 / 2\nSubmit2(v [V], 0 [rad])";

async function setup(page: Page, mode: Mode)
{
  const { parts, wires } = JSON.parse(readFileSync("examples/training/Divider.tsm", "utf8")).circuit;
  const set: TaskSet = JSON.parse(readFileSync("examples/training/Divider.tiara-exam", "utf8")).set;
  const sheet = { ...emptySnapshot, parts, wires, documentId: "divider", interactiveOwner: "divider:[]" };
  await mockTauri(page, ({ sheet, set, mode, dc, ac, direct, phasor }) =>
  {
    let panel = false;
    const calls: LessonAction[] = [];
    let token: string | null = null;
    let current = 2;
    const tasks = set.tasks.map(({ name, points }, index) => ({ name, points, visited: current === index, submitted: false }));
    const views: StudentView[] = set.tasks.map(({ kind, prompt }, index) => ({
      title: set.title, student: "Alex", mode, tasks, current: index, kind: kind.type, prompt, choices: [], candidates: [],
      answer: null, feedback: null, hints: [], nextPenalty: null, penalty: 0,
    }));
    Object.assign(window, { isTauri: true, lessonCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { owner: string; token: string | null; action: LessonAction }) =>
      {
        if (command === "analysis_status") { return { sources: [], result: null, canRepeat: false }; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "exam_manager") { panel = true; }
        if (command !== "lesson")
        {
          return structuredClone({ ...sheet, examManager: panel ? { token: "panel", version: 0, versions: [1], eligible: [],
            faults: [], hints: [], answers: [] } : undefined });
        }
        if (args.owner !== sheet.interactiveOwner || args.token !== token) { throw new Error("Stale exercise"); }
        const { action } = args;
        calls.push(action);
        let interpreted: LessonState["interpreted"];
        let submitted: Answer | undefined;
        if (action.type === "select") { current = action.index; tasks[current].visited = true; }
        if (action.type === "submit") { submitted = action.answer; }
        if (action.type === "interpret")
        {
          const answer: Answer = current === 2 ? { type: "dc", value: 10 / 2000, unit: "A" }
            : { type: "ac", value: 10 / 2, unit: "V", phase: 0 };
          if (![dc, ac, direct, phasor].includes(action.source)) { throw new Error("Missing result unit."); }
          interpreted = { answer, submit: action.source === direct || action.source === phasor };
          if (interpreted.submit) { submitted = answer; }
        }
        if (submitted)
        {
          tasks[current].submitted = true;
          views[current].answer = submitted;
          views[current].feedback = mode === "training" ? true : null;
        }
        token = String(calls.length);
        return structuredClone({ token, stage: "student", view: views[current], sheet, interpreted, elapsed: 62 });
      },
    } });
  }, { sheet, set, mode, dc, ac, direct, phasor });
  await page.goto("http://127.0.0.1:1422/");
  await page.getByRole("menuitem", { name: "View", exact: true }).click();
  await page.locator('[data-command-id="view-tools"]').click();
  await page.locator('[data-command-id="mnFaultManager"]').click();
  await page.getByRole("button", { name: "Task sets", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Task sets", exact: true });
  const button = (name: string | RegExp) => dialog.getByRole("button", { name, exact: true });
  const program = dialog.getByRole("textbox", { name: "Interpreter program" });
  const unit = dialog.getByRole("combobox", { name: "Unit" });
  const run = button(/Run program/);
  const calls = () => page.evaluate(() => (window as unknown as { lessonCalls: LessonAction[] }).lessonCalls);
  await button("Interpreter").click();
  await expect(program).toBeFocused();
  return { dialog, button, program, unit, run, calls };
}

test("Result fills editable fields, preserves drafts by task and leaves them intact on errors", async ({ page }) =>
{
  const { dialog, button, program, unit, run, calls } = await setup(page, "training");
  const value = dialog.getByLabel("Value", { exact: true });
  await expect(run).toBeDisabled();
  await program.fill(dc);
  await program.press("Control+Enter");
  await expect(value).toHaveValue("0.005");
  await expect(unit).toHaveValue("A");
  await expect(dialog).toContainText("0 of 4 submitted");
  if (process.env.TIARA_WIKI_SHOTS === "1") { await dialog.screenshot({ path: "../../.temp/work107/interpreter.png" }); }
  await value.fill("0.004");
  await button(/AC response/).click();
  await button("Interpreter").click();
  await expect(program).toHaveValue("");
  await program.fill(ac);
  await run.click();
  await expect(dialog.getByLabel("Peak amplitude")).toHaveValue("5");
  await expect(dialog.getByLabel("Phase (°)")).toHaveValue("0");
  await expect(unit).toHaveValue("V");
  await button(/Midpoint voltage/).click();
  await expect(button("Interpreter")).toHaveCount(0);
  await button(/Original circuit/).click();
  await expect(value).toHaveValue("0.004");
  await expect(program).toHaveValue(dc);
  await program.fill("Submit(4)");
  await run.click();
  await expect(dialog.getByRole("alert")).toContainText("Missing result unit");
  await expect(value).toHaveValue("0.004");
  await expect(dialog).toContainText("0 of 4 submitted");
  await value.fill("0.005");
  await button("Submit answer").click();
  await expect(dialog.getByRole("status")).toHaveText("Correct.");
  expect((await calls()).filter(c => c.type === "submit")).toEqual([{ type: "submit", answer: { type: "dc", value: 0.005, unit: "A" } }]);
});

test("Submit and Submit2 record exactly once and keep exam correctness hidden", async ({ page }) =>
{
  const { dialog, button, program, unit, run, calls } = await setup(page, "exam");
  await dialog.getByLabel("Value", { exact: true }).fill("8");
  await program.fill(direct);
  await run.click();
  await expect(dialog.getByLabel("Value", { exact: true })).toHaveValue("0.005");
  await expect(unit).toHaveValue("A");
  await expect(dialog.getByRole("status")).toHaveText("Answer submitted.");
  await button(/AC response/).click();
  await button("Interpreter").click();
  await program.fill(phasor);
  await program.press("Meta+Enter");
  await expect(dialog.getByRole("status")).toHaveText("Answer submitted.");
  await expect(dialog.getByLabel("Peak amplitude")).toHaveValue("5");
  await expect(dialog).toContainText("2 of 4 submitted");
  expect((await calls()).filter(c => c.type === "submit" || c.type === "interpret")).toEqual([
    { type: "interpret", source: direct }, { type: "interpret", source: phasor },
  ]);
});
