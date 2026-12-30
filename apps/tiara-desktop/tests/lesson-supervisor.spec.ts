import { expect, test, type Page } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import type { Grade, LessonAction, LessonState, Roster, StudentProgress, StudentView } from "../src/lessons/types";
import { mockTauri } from "./fixtures/tauri";

function attempt(student: string, status: StudentProgress["status"]): StudentProgress
{
  const finished = status === "finished";
  const ready = status === "ready";
  const tasks: Grade[] = [
    { name: "Midpoint voltage", points: 10, choices: ["5 V", "2.5 V"], labels: {}, expected: { type: "choice", index: 1 } },
    { name: "Find the fault", points: 20, choices: [], labels: { 2: "R1" }, expected: { type: "troubleshooting", ids: [2] } },
    { name: "Original circuit", points: 10, choices: [], labels: {}, expected: { type: "dc", value: 0.005, unit: "A" } },
    { name: "AC response", points: 10, choices: [], labels: {}, expected: { type: "ac", value: 5, phase: 0, unit: "V" } },
  ].map((task, index) =>
  {
    const correct = finished || (!ready && index < 2);
    const hints = !finished && !ready && !index ? 1 : 0;
    return { ...task, attempts: Number(correct) + hints, correct, hints, penalty: hints * 10,
      earned: correct ? task.points * (1 - hints / 10) : 0, answer: correct ? task.expected : null };
  }) as Grade[];
  return { status, elapsed: finished ? 322 : ready ? 0 : 151, current: finished ? 3 : 0,
    visited: tasks.map(task => task.correct), report: { student, title: "Voltage divider", mode: "training",
      possible: 50, earned: tasks.reduce((sum, task) => sum + task.earned, 0), tasks } };
}

async function setup(page: Page, initial: "student" | "report")
{
  const roster: Roster = { title: "Voltage divider", mode: "training", active: initial === "student" ? 0 : 1,
    exported: false, students: [attempt("Alex", "paused"), attempt("Jordan", "finished")] };
  await mockTauri(page, ({ sheet, roster, initial, ready }) =>
  {
    let panel = false;
    let token: string | null = null;
    const calls: LessonAction[] = [];
    Object.assign(window, { isTauri: true, lessonCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { owner: string; token: string | null; action: LessonAction }) =>
      {
        if (command === "analysis_status") { return { sources: [], result: null, canRepeat: false }; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "exam_manager") { panel = true; }
        if (command !== "lesson")
        {
          return structuredClone({ ...sheet, examManager: panel ? { token: "panel", version: 0, versions: [1],
            eligible: [], faults: [], hints: [], answers: [] } : undefined });
        }
        if (args.owner !== sheet.interactiveOwner || args.token !== token) { throw new Error("Stale lesson request"); }
        const { action } = args;
        calls.push(action);
        function reply(state: Omit<LessonState, "token">)
        {
          token = String(calls.length);
          return structuredClone({ token, ...state });
        }
        switch (action.type)
        {
          case "open":
          case "resume": {
            if (action.type === "resume") { roster.active = action.index; }
            const { report, visited, elapsed } = roster.students[roster.active];
            if (action.type === "open" && initial === "report")
            { return reply({ stage: "report", report, elapsed, classSize: roster.students.length }); }
            const { choices, answer, penalty } = report.tasks[0];
            const view: StudentView = { student: report.student, title: report.title, mode: report.mode, current: 0,
              tasks: report.tasks.map(({ name, points, answer }, i) => ({ name, points, visited: visited[i], submitted: !!answer })),
              kind: "choice", choices, candidates: [], answer, prompt: "What is the midpoint voltage?",
              hints: [], nextPenalty: null, feedback: null, penalty };
            return reply({ stage: "student", sheet, view, elapsed });
          }
          case "supervise":
            if (action.code !== "8432") { throw new Error("Incorrect supervisor code."); }
            break;
          case "roster": break;
          case "enroll":
            ready.report.student = action.student;
            roster.students.push(ready);
            break;
          case "finalize": roster.students[action.index].status = "finished"; break;
          case "export":
            if (calls.filter(a => a.type === "export").length === 1) { return null; }
            roster.exported = true;
            break;
          case "back": return reply({ stage: "author" });
          default: throw new Error("Unexpected action");
        }
        return reply({ stage: "supervisor", roster });
      },
    } });
  }, { sheet: { ...emptySnapshot, name: "Divider.tsm", documentId: "divider", interactiveOwner: "divider:[]" },
    roster, initial, ready: attempt("", "ready") });
  await page.goto("http://127.0.0.1:1422/");
  await page.getByRole("menuitem", { name: "View", exact: true }).click();
  await page.locator('[data-command-id="view-tools"]').click();
  await page.locator('[data-command-id="mnFaultManager"]').click();
  await page.getByRole("complementary", { name: "Exam Manager" }).getByRole("button", { name: "Task sets" }).click();
  const dialog = page.getByRole("dialog", { name: "Task sets", exact: true });
  const button = (name: string) => dialog.getByRole("button", { name, exact: true });
  const student = (name: RegExp) => dialog.getByRole("region", { name: "Students" }).getByRole("button", { name });
  const calls = () => page.evaluate(() => (window as unknown as { lessonCalls: LessonAction[] }).lessonCalls);
  return { dialog, button, student, calls };
}

test("supervisor access, class progress and handing over a fresh attempt", async ({ page }) =>
{
  const { dialog, button, student, calls } = await setup(page, "student");
  await button("Supervisor").click();
  const access = page.getByRole("dialog", { name: "Supervisor access" });
  const code = access.getByLabel("Supervisor code");
  await code.fill("1234");
  await access.getByRole("button", { name: "Class overview" }).click();
  await expect(access.getByRole("alert")).toContainText("Incorrect supervisor code");
  await expect(code).toHaveValue("");
  await expect(dialog.getByText("Jordan")).toHaveCount(0);
  await code.fill("8432");
  await code.press("Enter");
  await expect(student(/Alex.*Paused/)).toHaveAttribute("aria-current", "true");
  const name = dialog.getByLabel("New student name");
  await name.fill(" alex ");
  await expect(button("Add student")).toBeDisabled();
  await name.fill(" Sam ");
  await button("Add student").click();
  await expect(student(/Sam.*Ready/)).toHaveAttribute("aria-current", "true");
  await expect(button("Finish attempt")).toHaveCount(0);
  await student(/Jordan.*Finished/).click();
  await expect(dialog.getByText("50 / 50 points")).toBeVisible();
  await expect(button("Resume attempt")).toHaveCount(0);
  await student(/Alex.*Paused/).click();
  await expect(dialog.getByText("29 / 50 points")).toBeVisible();
  await expect(dialog.getByRole("table", { name: "Task results" })).toContainText("10%");
  await expect(dialog.getByText("No submission")).toHaveCount(2);
  if (process.env.TIARA_WIKI_SHOTS === "1")
  {
    await page.mouse.move(0, 0);
    await dialog.screenshot({ path: "../../.temp/work107/supervisor.png" });
  }
  await student(/Sam.*Ready/).click();
  await button("Start attempt").click();
  await expect(dialog.locator("header")).toContainText("Sam");
  await expect(dialog.getByRole("radio", { checked: true })).toHaveCount(0);
  await expect(dialog.getByText("Alex")).toHaveCount(0);
  expect((await calls()).slice(-2)).toEqual([{ type: "enroll", student: "Sam" }, { type: "resume", index: 2 }]);
});

test("returning from a report resumes another student's work", async ({ page }) =>
{
  const { dialog, button, student, calls } = await setup(page, "report");
  await expect(button("Back to task set")).toHaveCount(0);
  await button("Class overview").click();
  await expect(student(/Jordan/)).toHaveAttribute("aria-current", "true");
  await student(/Alex/).click();
  await button("Resume attempt").click();
  await expect(dialog.locator("header")).toContainText("Alex");
  await expect(dialog.getByRole("radio", { name: "2.5 V" })).toBeChecked();
  expect((await calls()).slice(-2)).toEqual([{ type: "roster" }, { type: "resume", index: 0 }]);
});

test("confirm finalizing an attempt, export the class and confirm ending it", async ({ page }) =>
{
  const { dialog, button, student, calls } = await setup(page, "report");
  await button("Class overview").click();
  await student(/Alex/).click();
  await button("Finish attempt").click();
  const finish = page.getByRole("dialog", { name: "Finish this attempt?" });
  await expect(finish).toContainText("Alex has submitted 2 of 4");
  await finish.getByRole("button", { name: "Cancel" }).click();
  await button("Finish attempt").click();
  await finish.getByRole("button", { name: "Finish attempt", exact: true }).click();
  await expect(student(/Alex.*Finished/)).toBeVisible();
  await expect(button("Resume attempt")).toHaveCount(0);
  await button("Export CSV…").click();
  await expect(dialog.getByRole("status")).toContainText("Export all student results");
  await button("End class").click();
  const end = page.getByRole("dialog", { name: "End this class?" });
  await expect(end).toContainText("not been exported");
  await end.getByRole("button", { name: "Cancel" }).click();
  for (const format of ["CSV", "JSON"])
  {
    await button("Export " + format + "…").click();
    await expect(dialog.getByRole("status")).toHaveText("Class results saved as " + format + ".");
  }
  await button("End class").click();
  await expect(end).not.toContainText("not been exported");
  await end.getByRole("button", { name: "End class", exact: true }).click();
  await expect(dialog).toHaveAttribute("data-stage", "author");
  expect((await calls()).slice(2)).toEqual([{ type: "finalize", index: 0 }, { type: "export", format: "csv" },
    { type: "export", format: "csv" }, { type: "export", format: "json" }, { type: "back" }]);
});
