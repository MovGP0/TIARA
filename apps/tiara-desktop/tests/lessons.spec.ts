import { expect, test, type Page } from "@playwright/test";
import { emptySnapshot, type Part } from "../src/types";
import type { Answer, LessonAction, LessonState, StudentView, TaskSet } from "../src/lessons/types";
import { mockTauri } from "./fixtures/tauri";

const shots = process.env.TIARA_WIKI_SHOTS === "1";
const folder = "../../.temp/work106/";
const set: TaskSet = {
  title: "Voltage divider",
  tasks: [
    { name: "Midpoint voltage", prompt: "What voltage will you measure across R2 with a 10 V supply?",
      file: "Divider.tsm", version: 1, advisor: true, points: 10, kind: { type: "choice" } },
    { name: "Find the fault", prompt: "Which component changed? Compare the midpoint voltage with the expected reading.",
      file: "Divider.tsm", version: 1, advisor: false, points: 20, kind: { type: "troubleshooting" } },
    { name: "Original circuit", prompt: "Calculate the divider current in amperes.",
      file: "Divider.tsm", version: 0, advisor: false, points: 10, kind: { type: "dc", value: 0.005, unit: "A", tolerance: 1 } },
    { name: "AC response", prompt: "What is the midpoint phasor for an input of 10 V peak at 0 degrees?",
      file: "Divider.tsm", version: 0, advisor: false, points: 10, kind: { type: "ac", value: 5, phase: 0, unit: "V", tolerance: 1 } },
  ],
};

function divider()
{
  const parts: Part[] = [];
  function part(kind: string, label: string, value: string, x: number, y: number, pins: [number, number][])
  {
    parts.push({ id: parts.length + 1, kind, label, value, at: { x, y }, rotation: kind === "R" ? "Quarter" : "None",
      mirrored: false, hidden: false, locked: false, pins: pins.map(([x, y], i) => ({
        name: kind === "GND" ? "0" : kind === "V" ? ["+", "-"][i] : String(i + 1), offset: { x, y },
      })) });
  }
  part("V", "V1", "10", 10, 22, [[0, -3], [0, 3]]);
  part("R", "R1", "1k", 32, 16, [[-3, 0], [3, 0]]);
  part("R", "R2", "1k", 32, 28, [[-3, 0], [3, 0]]);
  part("GND", "GND1", "", 32, 34, [[0, 0]]);
  const wires = [[10, 19, 10, 10], [10, 10, 32, 10], [32, 10, 32, 13], [32, 19, 32, 25], [32, 31, 32, 34],
    [32, 34, 10, 34], [10, 34, 10, 25]].map(([x, y, x2, y2], i) =>
      ({ id: i + 5, from: { x, y }, to: { x: x2, y: y2 }, kind: "Wire" }));
  return { ...emptySnapshot, parts, wires, name: "Divider.tsm", documentId: "divider", interactiveOwner: "divider:[]" };
}

async function setup(page: Page, capture = false)
{
  await mockTauri(page, ({ sheet, set }) =>
  {
    const calls: LessonAction[] = [];
    let trial = structuredClone(sheet);
    let assigned = 1;
    let next = 12;
    let panel = false;
    let token: string | null = null;
    const owner = sheet.interactiveOwner;
    const choices = ["5 V", "2.5 V", "7.5 V"];
    const draft: StudentView = {
      title: set.title, student: "Alex", mode: "training", current: 0, prompt: set.tasks[0].prompt, kind: "choice", choices, candidates: [],
      tasks: set.tasks.map(({ name, points }, index) => ({ name, points, visited: !index, submitted: false })),
      answer: null, feedback: null, hints: [], nextPenalty: 10, penalty: 0,
    };
    const views: StudentView[] = set.tasks.map(({ kind, prompt, advisor }, i) => ({
      ...draft, current: i, kind: kind.type, prompt, nextPenalty: advisor ? 10 : null, hints: [],
      candidates: i === 1 ? [1, 2, 3] : [], choices: i === 0 ? choices : [],
    }));
    Object.assign(window, { isTauri: true, lessonCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { owner: string; token: string | null; action: LessonAction }) =>
      {
        if (command === "analysis_status") { return { sources: [], result: null, canRepeat: false }; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "exam_manager") { panel = true; }
        if (command !== "lesson")
        {
          return structuredClone({ ...sheet, examManager: panel ? { token: "panel", version: 0, versions: [1], eligible: [1, 2, 3],
            faults: [], hints: [], answers: [] } : undefined });
        }
        if (args.owner !== owner || args.token !== token) { throw new Error("Stale lesson request"); }
        const { action } = args;
        calls.push(action);
        function reply(state: Omit<LessonState, "token">)
        {
          token = String(calls.length);
          return structuredClone({ token, ...state });
        }
        const author = { stage: "author", folder: "Exercises" } as const;
        switch (action.type)
        {
          case "open": case "reset": return reply({ stage: "author" });
          case "close": return null;
          case "load": case "back": return reply({ ...author, set });
          case "browse": return reply({ ...author, picked: { file: "Divider.tsm", versions: [0, 1] } });
          case "save": return reply({ ...author, set: action.set });
          case "start":
          {
            views.forEach(view => { view.mode = action.mode; view.student = action.student; });
            const task = action.set.tasks[1];
            if (task?.kind.type === "troubleshooting")
            {
              assigned = task.kind.random ? 2 : task.version;
              const { faultsEnabled = true, locked = true, editing = false } = task.kind;
              views[1].troubleshooting = { enabled: faultsEnabled, locked, editing, replacements: [] };
            }
            break;
          }
          case "faults": views[1].troubleshooting!.enabled = action.enabled; break;
          case "replace": views[1].troubleshooting!.replacements.push(action.id); break;
          case "addMeter":
          {
            const volts = action.kind === "Voltmeter";
            trial.parts.push({ id: next++, kind: action.kind, label: volts ? "VM1" : "AM1", at: action.at,
              value: "", mirrored: false, locked: false, hidden: false, rotation: "None",
              pins: [{ name: "+", offset: { x: -3, y: volts ? -1 : 0 } }, { name: "-", offset: { x: volts ? -3 : 3, y: volts ? 1 : 0 } }] });
            break;
          }
          case "addWire":
          {
            const { from, to } = action;
            const corner = { x: to.x, y: from.y };
            if (from.x !== to.x) { trial.wires.push({ id: next++, kind: "Wire", from, to: corner }); }
            if (from.y !== to.y) { trial.wires.push({ id: next++, kind: "Wire", from: corner, to }); }
            break;
          }
          case "remove":
            trial.parts = trial.parts.filter(p => p.id !== action.id);
            trial.wires = trial.wires.filter(w => w.id !== action.id);
            break;
          case "restoreWiring": trial = structuredClone(sheet); break;
          case "select": draft.current = action.index; draft.tasks[action.index].visited = true; break;
          case "reveal":
            if (action.index !== views[0].hints.length || (action.index === 0) !== action.confirm) { throw new Error("Invalid hint"); }
            views[0].hints.push(action.index ? "Multiply 10 V by R2 / (R1 + R2)." : "Check the value of R1. How does it affect the current through R2?");
            views[0].nextPenalty = action.index ? null : 0;
            views[0].penalty = 10;
            break;
          case "submit":
            draft.tasks[draft.current].submitted = true;
            views[draft.current].answer = action.answer;
            if (views[draft.current].mode === "training")
            {
              views[draft.current].feedback = action.answer.type !== "choice" || action.answer.index === 1;
            }
            break;
          case "finish": return reply({ stage: "finished", elapsed: 215 });
          case "review":
            if (action.code !== "8432") { throw new Error("Incorrect supervisor code."); }
            return reply({ stage: "report", elapsed: 215, report: {
              student: draft.student, title: draft.title, mode: views[0].mode, possible: 50, earned: 29,
              tasks: set.tasks.map(({ name, points }, i) => ({
                name, points, earned: [9, 20, 0, 0][i], penalty: !i ? 10 : 0, hints: !i ? 2 : 0, attempts: [2, 1, 0, 0][i],
                correct: i < 2, answer: views[i].answer, choices, labels: { 1: "V1", 2: "R1", 3: "R2" },
                version: i === 1 ? assigned : undefined, replacements: views[i].troubleshooting?.replacements,
                expected: ([{ type: "choice", index: 1 }, { type: "troubleshooting", ids: [2] }, { type: "dc", value: 0.005, unit: "A" },
                  { type: "ac", value: 5, unit: "V", phase: 0 }] as Answer[])[i],
              })),
            } });
        }
        const view = views[draft.current];
        if (view.troubleshooting)
        {
          const { enabled, replacements } = view.troubleshooting;
          const midpoint = enabled && !replacements.includes(2) ? "2.500000" : "5.000000";
          const meter = trial.parts.some(p => p.kind === "Voltmeter")
            ? `VM1  ${trial.wires.length > sheet.wires.length + 2 ? midpoint + " V" : "Check connections"}\n` : "";
          return reply({ stage: "student", view, sheet: trial, elapsed: 62,
            measurements: `${meter}DC operating point\nV(1)            10.000000\nV(2)            ${midpoint}` });
        }
        const parts = sheet.parts.map(part => !draft.current && part.id === 2 ? { ...part, value: "3k" } : part);
        return reply({ stage: "student", view, sheet: { ...sheet, parts }, elapsed: 62 });
      },
    } });
  }, { sheet: divider(), set });
  await page.goto("http://127.0.0.1:1422/");
  await page.getByRole("menuitem", { name: "View", exact: true }).click();
  await page.locator('[data-command-id="view-tools"]').click();
  await page.locator('[data-command-id="mnFaultManager"]').click();
  const panel = page.getByRole("complementary", { name: "Exam Manager" });
  if (shots && capture) { await panel.screenshot({ path: folder + "lesson-entry.png" }); }
  await panel.getByRole("button", { name: "Task sets" }).click();
  const dialog = page.getByRole("dialog", { name: "Task sets", exact: true });
  const button = (name: string) => dialog.getByRole("button", { name, exact: true });
  const field = (name: string) => ["Mode", "Type", "Version", "Unit", "From pin", "To pin", "Wire or meter", "Component to replace"].includes(name)
    ? dialog.getByRole("combobox", { name, exact: true }) : dialog.getByLabel(name, { exact: true });
  const calls = () => page.evaluate(() => (window as unknown as { lessonCalls: LessonAction[] }).lessonCalls);
  async function start(mode: "training" | "exam")
  {
    await button("Open…").click();
    if (shots && capture) { await dialog.screenshot({ path: folder + "lesson-author.png" }); }
    await button("Start session…").click();
    await field("Student name").fill("Alex");
    await field("Mode").selectOption(mode);
    await field("Set supervisor code").fill("8432");
    await button("Start " + mode).click();
    await expect(dialog.getByRole("heading", { name: "Your answer" })).toBeVisible();
  }
  return { dialog, button, field, calls, start };
}

test("order and save linked tasks, cancel discarding changes and close", async ({ page }) =>
{
  const { button, calls, field, dialog } = await setup(page);
  await field("Set title").fill(set.title);
  await button("Add task").click();
  await field("Task name").fill(set.tasks[0].name);
  await field("Question").fill(set.tasks[0].prompt);
  await expect(button("Save as…")).toBeDisabled();
  await button("Browse…").click();
  await field("Version").selectOption("1");
  await button("Add task").click();
  const ac = set.tasks[3];
  await field("Task name").fill(ac.name);
  await field("Question").fill(ac.prompt);
  await field("Version").selectOption("0");
  await field("Type").selectOption("ac");
  await field("Peak amplitude").fill("5");
  await field("Allow Advisor hints from this version").uncheck();
  await button("Move up").click();
  await page.keyboard.press("Escape");
  await page.getByRole("dialog", { name: "Discard unsaved changes?" }).getByRole("button", { name: "Cancel" }).click();
  await expect(field("Task name")).toHaveValue(ac.name);
  await button("Save as…").click();
  await expect(dialog.getByText(/Unsaved changes/)).toHaveCount(0);
  expect((await calls()).find(action => action.type === "save")).toEqual({
    type: "save", set: { title: set.title, tasks: [ac, set.tasks[0]] },
  });
  await button("Close task sets").click();
  await expect(dialog).toHaveCount(0);
});

test("training gives feedback, confirms hint costs and gates results behind supervisor review", async ({ page }) =>
{
  const { dialog, button, calls, field, start } = await setup(page, true);
  await start("training");
  await page.keyboard.press("Escape");
  await expect(dialog).toBeVisible();
  await expect(dialog.locator(".unknown-symbol")).toHaveCount(0);
  expect(await dialog.evaluate(el => getComputedStyle(el, "::backdrop").backgroundColor)).toBe("rgb(25, 27, 32)");
  await field("5 V").check();
  await button("Submit answer").click();
  await expect(dialog.getByRole("status")).toContainText("Incorrect");
  await button("Open hint 1 · 10% penalty").click();
  const confirm = page.getByRole("dialog", { name: "Open hint?" });
  await confirm.getByRole("button", { name: "Cancel" }).click();
  await expect(dialog).not.toContainText("Check the value of R1.");
  await button("Open hint 1 · 10% penalty").click();
  await confirm.getByRole("button", { name: "Open hint", exact: true }).click();
  await expect(dialog).toContainText("Check the value of R1.");
  await field("2.5 V").check();
  await button("Submit answer").click();
  await expect(dialog.getByRole("status")).toHaveText("Correct.");
  if (shots) { await dialog.screenshot({ path: folder + "lesson-training.png" }); }
  await button("Open hint 2 · Free").click();
  await button("Previous").click();
  await expect(dialog).toContainText("Check the value of R1.");
  await button("Next").click();
  await expect(dialog).toContainText("Multiply 10 V");
  expect((await calls()).filter(action => action.type === "reveal")).toHaveLength(2);
  await dialog.getByRole("button", { name: /Find the fault/ }).click();
  await expect(dialog).toContainText("2.500000");
  await expect(field("Faults enabled")).toBeChecked();
  await expect(field("Faults enabled")).toBeDisabled();
  await expect(dialog.getByLabel("Circuit tools")).toHaveCount(0);
  await expect(button("Replace with nominal")).toHaveCount(0);
  await expect(dialog.getByLabel("Advisor")).toHaveCount(0);
  await field("R1").check();
  await button("Submit answer").click();
  await expect(dialog.getByRole("status")).toHaveText("Correct.");
  if (shots) { await dialog.screenshot({ path: folder + "lesson-troubleshooting.png" }); }
  await button("Finish session").click();
  const finish = page.getByRole("dialog", { name: "Finish this session?" });
  await expect(finish).toContainText("2 of 4 tasks unanswered");
  await finish.getByRole("button", { name: "Finish session", exact: true }).click();
  await field("Supervisor code").fill("1111");
  await button("Review results").click();
  await expect(dialog.getByRole("alert")).toContainText("Incorrect supervisor code");
  await expect(dialog.getByRole("table")).toHaveCount(0);
  await page.keyboard.press("Escape");
  await field("Supervisor code").fill("8432");
  await button("Review results").click();
  await expect(dialog).toContainText("29 / 50 points");
  await expect(dialog.getByRole("row", { name: /Midpoint voltage/ })).toContainText("9 / 10");
  await expect(dialog.getByRole("row", { name: /Find the fault/ })).toContainText("Fault version 1");
  if (shots) { await dialog.screenshot({ path: folder + "lesson-report.png" }); }
  await button("Back to task set").click();
  await expect(field("Set title")).toHaveValue(set.title);
});

test("exam withholds correctness, preserves unsubmitted edits and sends numeric units and phase", async ({ page }) =>
{
  const { dialog, start, button, field, calls } = await setup(page);
  await start("exam");
  await expect(dialog.locator("input[type=password]")).toHaveCount(0);
  await expect(dialog.getByText("Task name")).toHaveCount(0);
  await dialog.getByRole("button", { name: /Original circuit/ }).click();
  await field("Value").fill("0.005");
  await expect(button("Submit answer")).toBeDisabled();
  await dialog.getByRole("button", { name: /AC response/ }).click();
  await field("Peak amplitude").fill("5");
  await field("Phase (°)").fill("-360");
  await field("Unit").selectOption("V");
  await button("Submit answer").click();
  await expect(dialog.getByRole("status")).toHaveText("Answer submitted.");
  if (shots) { await dialog.screenshot({ path: folder + "lesson-exam.png" }); }
  await dialog.getByRole("button", { name: /Original circuit/ }).click();
  await expect(field("Value")).toHaveValue("0.005");
  await field("Unit").selectOption("A");
  await button("Submit answer").click();
  await expect(dialog.getByRole("status")).toHaveText("Answer submitted.");
  expect((await calls()).filter(action => action.type === "submit")).toEqual([
    { type: "submit", answer: { type: "ac", value: 5, phase: -360, unit: "V" } },
    { type: "submit", answer: { type: "dc", value: 0.005, unit: "A" } },
  ]);
});

test("teachers control fault versions, wiring, measurements and replacement review", async ({ page }) =>
{
  const { button, calls, field, dialog } = await setup(page);
  const faultTask = dialog.getByRole("button", { name: /Find the fault/ });
  await button("Open…").click();
  await faultTask.click();
  await field("Version (0 for original)").fill("0");
  await expect(button("Start session…")).toBeDisabled();
  await field("Random fault version per attempt").check();
  await expect(field("Version")).toBeDisabled();
  await field("Lock fault switch").uncheck();
  await field("Enable faults at start").uncheck();
  await field("Allow meters, wires and component replacement").check();
  await button("Save as…").click();
  const saved = (await calls()).find(action => action.type === "save");
  expect(saved?.set.tasks[1]).toEqual({ ...set.tasks[1], version: 0,
    kind: { type: "troubleshooting", random: true, faultsEnabled: false, locked: false, editing: true } });
  await button("Start session…").click();
  await field("Student name").fill("Alex");
  await field("Set supervisor code").fill("8432");
  await button("Start training").click();
  await faultTask.click();
  await expect(dialog).not.toContainText("Fault version");
  await expect(field("Faults enabled")).not.toBeChecked();
  await expect(dialog.getByLabel("Measurements")).toContainText("5.000000");
  await field("Faults enabled").check();
  await expect(dialog.getByLabel("Measurements")).toContainText("2.500000");
  await button("Zoom out").click();
  await button("Voltmeter").click();
  const canvas = dialog.getByRole("application", { name: "Schematic sheet" });
  async function clickAt(x: number, y: number)
  {
    const position = await canvas.evaluate((svg, { x, y }) =>
    {
      const local = svg.querySelector<SVGGElement>("[data-testid=world]")!.getCTM()!;
      const point = new DOMPoint(x * 12, y * 12).matrixTransform(local);
      return { x: point.x, y: point.y };
    }, { x, y });
    await canvas.click({ position });
  }
  await clickAt(48, 27);
  await expect(button("Wire")).toHaveAttribute("aria-pressed", "true");
  await expect(dialog.getByLabel("Measurements")).toContainText("VM1  Check connections");
  await clickAt(32, 25);
  await expect(dialog.locator(".wire-preview")).toHaveCount(1);
  await clickAt(45, 26);
  await button("Connect pins…").click();
  await field("From pin").selectOption({ label: "GND1 · 0 (32, 34)" });
  await field("To pin").selectOption({ label: "VM1 · - (45, 28)" });
  await button("Add wire").click();
  await expect(dialog.getByLabel("Measurements")).toContainText("VM1  2.500000 V");
  await button("Fit").click();
  expect((await calls()).filter(action => action.type === "addMeter" || action.type === "addWire")).toEqual([
    { type: "addMeter", kind: "Voltmeter", at: { x: 48, y: 27 } },
    { type: "addWire", from: { x: 32, y: 25 }, to: { x: 45, y: 26 } },
    { type: "addWire", from: { x: 32, y: 34 }, to: { x: 45, y: 28 } },
  ]);
  await button("Remove").click();
  await clickAt(32, 16);
  await expect(dialog).toContainText("Choose an unlocked meter or a wire.");
  await clickAt(37, 25);
  await expect(canvas.locator("[data-wire-id='13']")).toHaveCount(0);
  await button("Choose item…").click();
  await field("Wire or meter").selectOption("12");
  await page.getByRole("dialog", { name: "Remove a wire or meter" }).getByRole("button", { name: "Remove", exact: true }).click();
  expect((await calls()).filter(action => action.type === "remove")).toEqual([{ type: "remove", id: 13 }, { type: "remove", id: 12 }]);
  await button("Ammeter").click();
  await button("Coordinates…").click();
  await field("Grid X").fill("22");
  await field("Grid Y").fill("10");
  await button("Place").click();
  await expect(canvas.locator("[data-part-id='17']")).toBeVisible();
  await field("Component to replace").selectOption("2");
  await button("Replace with nominal").click();
  await expect(dialog.getByLabel("Replacement")).toContainText("Replaced R1");
  await expect(dialog.getByLabel("Measurements")).toContainText("5.000000");
  await button("Restore…").click();
  await button("Restore").click();
  await expect(canvas.locator("[data-part-id='17']")).toHaveCount(0);
  await expect(canvas.locator("[data-wire-id]")).toHaveCount(7);
  await dialog.getByRole("button", { name: /Original circuit/ }).click();
  await expect(dialog.getByLabel("Circuit tools")).toHaveCount(0);
  await faultTask.click();
  await expect(field("Faults enabled")).toBeChecked();
  await expect(field("Component to replace").locator("option[value='2']")).toHaveCount(0);
  await field("R1").check();
  await button("Submit answer").click();
  await button("Finish session").click();
  await page.getByRole("dialog", { name: "Finish this session?" }).getByRole("button", { name: "Finish session", exact: true }).click();
  await field("Supervisor code").fill("8432");
  await button("Review results").click();
  const row = dialog.getByRole("row", { name: /Find the fault/ });
  await expect(row).toContainText("Fault version 2");
  await expect(row).toContainText("Replaced R1");
});
