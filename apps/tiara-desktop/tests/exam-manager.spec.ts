import { expect, test, type Page } from "@playwright/test";
import { join } from "node:path";
import { emptySnapshot, type ExamAction, type ExamManagerState } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

async function setup(page: Page, format: "tsm" | "tsc" = "tsm")
{
  await mockTauri(page, ({ empty, format }) =>
  {
    const documents = [{ id: "exam", name: "Divider." + format, modified: false }];
    let active = documents[0];
    const parts = [1, 2].map(id => ({
      id, label: "R" + id, kind: "R", value: "1k", at: { x: 16 * id, y: 12 },
      rotation: "None", mirrored: false, hidden: false, locked: false,
      pins: [{ name: "1", offset: { x: -3, y: 0 } }, { name: "2", offset: { x: 3, y: 0 } }],
    }));
    const exam: ExamManagerState = { token: "", version: 0, versions: [], eligible: [1, 2], faults: [], hints: [], answers: [] };
    const calls: ExamAction[] = [];
    const masks = new Map<number, number>();
    type Mapping = { owner: string; token: string; mask: number; reservation: string | null };
    const hardware = { connected: false, fail: false, writes: [] as Mapping[], hold: null as Promise<void> | null };
    Reflect.set(window, "examHardware", hardware);
    let visible = false;
    Object.assign(window, { isTauri: true, examCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { owner: string; token: string | null; action: ExamAction | Mapping; id?: string }) =>
      {
        if (command === "analysis_status") { return { sources: [], result: null, canRepeat: false }; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "activate_document") { active = documents.find(doc => doc.id === args.id)!; }
        if (command === "read_fault_mapping" || command === "map_exam_fault")
        {
          const action = args.action;
          if (!("owner" in action) || action.owner !== "exam:[]" || !visible || action.token !== exam.token) { throw new Error("Stale exam"); }
          if (command === "read_fault_mapping")
          {
            const mask = masks.get(exam.version) ?? 0;
            return hardware.connected
              ? { mask, device: "Training board", reservation: "device-1", unavailable: null }
              : { mask, device: null, reservation: null, unavailable: "No device is reserved." };
          }
          hardware.writes.push(action);
          await hardware.hold;
          if (action.reservation && hardware.fail) { throw new Error("Device disconnected. Reopen this mapping."); }
          masks.set(exam.version, action.mask);
          exam.token = "mapping-" + hardware.writes.length;
        }
        if (command === "exam_manager")
        {
          if (args.owner !== "exam:[]" || args.token !== (visible ? exam.token : null)) { throw new Error("Stale exam"); }
          const action = args.action;
          if (!("type" in action)) { throw new Error("Expected an exam action."); }
          calls.push(action);
          switch (action.type)
          {
            case "toggle": visible = !visible; break;
            case "newVersion": exam.version = 1; exam.versions = [1]; break;
            case "deleteVersion": exam.version = 0; exam.versions = []; break;
            case "selectVersion": exam.version = action.version; break;
            case "setFault":
              if (action.value === "invalid") { throw new Error("Expected a numeric replacement."); }
              exam.faults = [{ id: action.id, value: action.value }];
              break;
            case "revert": case "revertAll": exam.faults = []; break;
            case "testVersion":
              active = { id: "test", name: "Test version 1", modified: true };
              documents.push(active);
              break;
            case "saveAnswer":
              if (action.correct) { exam.answers.forEach(answer => { answer.correct = false; }); }
              exam.answers[action.index ?? exam.answers.length] = { text: action.text, correct: action.correct };
              break;
            case "deleteAnswer": exam.answers.splice(action.index, 1); break;
            case "saveHint":
              exam.hints.splice(action.index ?? exam.hints.length, action.insert ? 0 : 1, { text: action.text, penalty: action.penalty });
              break;
            case "deleteHint": exam.hints.splice(action.index, 1); break;
          }
          exam.token = "revision-" + calls.length;
        }
        return structuredClone({ ...empty, format, parts, documents, name: active.name, documentId: active.id,
          interactiveOwner: active.id + ":[]", examManager: visible && active.id === "exam" ? exam : undefined });
      },
    } });
  }, { empty: emptySnapshot, format });
  await page.goto("http://127.0.0.1:1422/");
  const view = page.getByRole("menuitem", { name: "View", exact: true });
  const command = page.locator('[data-command-id="mnFaultManager"]');
  await view.click();
  await page.locator('[data-command-id="view-tools"]').click();
  await expect(command.locator("kbd")).toBeEmpty();
  if (format === "tsm") { await command.click(); }
  const panel = page.getByRole("complementary", { name: "Exam Manager" });
  const button = (name: string) => panel.getByRole("button", { name, exact: true });
  const dialog = page.getByRole("dialog");
  const ok = dialog.getByRole("button", { name: "OK" });
  const r1 = page.locator('[data-part-id="1"]');
  const value = dialog.getByLabel("Replacement value");
  async function insertFault()
  {
    await button("Insert fault").click();
    await expect(page.locator("svg.tool-insertFault")).toBeVisible();
    await r1.locator(".part-hit").click();
    await expect(value).toBeFocused();
  }
  return { view, command, panel, button, dialog, ok, r1, value, insertFault };
}

test("Exam Manager is unavailable on native circuits", async ({ page }) =>
{
  const { command } = await setup(page, "tsc");
  await expect(command).toBeDisabled();
});

test("fault switches belong to a version and cancel never writes a mapping", async ({ page }) =>
{
  const { panel, button, dialog, ok } = await setup(page);
  const open = button("Map to hardware…");
  const first = dialog.getByRole("switch", { name: "Switch 1" });
  const last = dialog.getByRole("switch", { name: "Switch 8" });
  const close = dialog.getByRole("button", { name: "Cancel" });
  const writes = () => page.evaluate(() => Reflect.get(window, "examHardware").writes);
  await open.click();
  await expect(dialog).toHaveAccessibleName("Map Fault to Hardware");
  await expect(dialog.getByRole("switch", { checked: true })).toHaveCount(8);
  await expect(dialog.getByRole("checkbox")).toHaveCount(0);
  await expect(dialog).toContainText("No device is reserved.");
  await expect(first).toBeFocused();
  await first.press("Space");
  await expect(dialog.getByLabel("Switch summary")).toContainText("0x01");
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await open.click();
  await expect(first).toBeChecked();
  await last.click();
  await expect(dialog.getByLabel("Switch summary")).toContainText("0x80");
  await close.click();
  expect(await writes()).toEqual([]);
  await button("New version").click();
  await open.click();
  await expect(dialog).toContainText("Version 1");
  await first.click();
  await last.click();
  await expect(dialog.getByLabel("Switch summary")).toHaveText("6 on · 2 off · 0x81");
  const path = process.env.TIARA_TEXT_SCREENSHOTS;
  if (path) { await dialog.screenshot({ path: join(path, "fault-mapping-offline.png") }); }
  await ok.click();
  await expect(dialog).toHaveCount(0);
  expect(await writes()).toEqual([{ owner: "exam:[]", token: "revision-2", mask: 129, reservation: null }]);
  await panel.getByLabel("Current circuit").selectOption("0");
  await open.click();
  await expect(dialog.getByRole("switch", { checked: true })).toHaveCount(8);
  await close.click();
  await panel.getByLabel("Current circuit").selectOption("1");
  await open.click();
  await expect(first).not.toBeChecked();
  await expect(last).not.toBeChecked();
  await expect(dialog.getByRole("switch", { checked: true })).toHaveCount(6);
});

test("hardware output requires opt-in on each open and a failed send keeps the draft", async ({ page }) =>
{
  const { button, dialog, ok } = await setup(page);
  await page.evaluate(() => { Reflect.get(window, "examHardware").connected = true; });
  const writes = () => page.evaluate(() => Reflect.get(window, "examHardware").writes);
  const open = button("Map to hardware…");
  const output = dialog.getByRole("checkbox", { name: "Also send to Training board" });
  const send = dialog.getByRole("button", { name: "Save and send" });
  const second = dialog.getByRole("switch", { name: "Switch 2" });
  await button("New version").click();
  await open.click();
  await expect(output).not.toBeChecked();
  await dialog.getByRole("switch", { name: "Switch 5" }).click();
  await ok.click();
  await expect(dialog).toHaveCount(0);
  expect(await writes()).toEqual([{ owner: "exam:[]", token: "revision-2", mask: 16, reservation: null }]);
  await open.click();
  await second.click();
  await output.check();
  await expect(dialog).toContainText("Undo cannot reverse");
  const path = process.env.TIARA_TEXT_SCREENSHOTS;
  if (path) { await dialog.screenshot({ path: join(path, "fault-mapping.png") }); }
  await page.evaluate(() => { Reflect.get(window, "examHardware").fail = true; });
  await send.click();
  await expect(dialog.getByRole("alert")).toContainText("Device disconnected");
  await expect(second).not.toBeChecked();
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await page.evaluate(() => { Reflect.get(window, "examHardware").fail = false; });
  await open.click();
  await expect(output).not.toBeChecked();
  await expect(second).toBeChecked();
  await second.click();
  await output.check();
  await send.click();
  await expect(dialog).toHaveCount(0);
  expect((await writes()).slice(1)).toEqual(Array(2).fill({ owner: "exam:[]", token: "mapping-1", mask: 18, reservation: "device-1" }));
});

test("a pending switch command ignores duplicate submissions and Escape", async ({ page }) =>
{
  const { button, dialog } = await setup(page);
  await page.evaluate(() => {
    const hardware = Reflect.get(window, "examHardware");
    hardware.connected = true;
    hardware.hold = new Promise<void>(resolve => { hardware.release = resolve; });
  });
  await button("Map to hardware…").click();
  await dialog.getByRole("checkbox").check();
  await dialog.getByRole("switch", { name: "Switch 3" }).click();
  await dialog.locator("form").evaluate((form: HTMLFormElement) => {
    form.requestSubmit();
    form.requestSubmit();
  });
  await expect(dialog).toHaveAttribute("aria-busy", "true");
  await expect(dialog.getByRole("button", { name: "Cancel" })).toBeDisabled();
  await page.keyboard.press("Escape");
  await expect(dialog).toBeVisible();
  await page.evaluate(() => Reflect.get(window, "examHardware").release());
  await expect(dialog).toHaveCount(0);
  expect(await page.evaluate(() => Reflect.get(window, "examHardware").writes)).toEqual([
    { owner: "exam:[]", token: "revision-1", mask: 4, reservation: "device-1" },
  ]);
});

test("inserting, editing, reverting and testing faults leave the original intact", async ({ page }) =>
{
  const { panel, command, view, button, r1, insertFault, dialog, value, ok } = await setup(page);
  const version = panel.getByLabel("Current circuit");
  await expect(version).toHaveValue("0");
  await expect(button("Delete version")).toBeDisabled();
  await expect(button("Insert fault")).toBeDisabled();
  await button("New version").click();
  await expect(version).toHaveValue("1");
  await button("Insert fault").click();
  await page.keyboard.press("Escape");
  await expect(button("Insert fault")).toHaveAttribute("aria-pressed", "false");
  await insertFault();
  await expect(ok).toBeDisabled();
  await value.fill("invalid");
  await ok.click();
  await expect(dialog.getByRole("alert")).toContainText("numeric replacement");
  await value.fill("3k");
  await ok.click();
  await expect(r1).toHaveAttribute("data-exam-fault", "3k");
  await expect(panel.getByRole("status")).toContainText("Analysis here uses the original values");
  await panel.getByTitle("Edit fault").click();
  await expect(value).toHaveValue("3k");
  await value.fill("4k");
  await ok.click();
  await expect(r1).toHaveAttribute("data-exam-fault", "4k");
  await button("Test version in new tab").click();
  await expect(page.getByRole("tab", { name: /Test version 1/ })).toHaveAttribute("aria-selected", "true");
  await expect(panel).toBeHidden();
  await page.getByRole("tab", { name: /Divider.tsm/ }).click();
  await expect(r1).toHaveAttribute("data-exam-fault", "4k");
  await button("Revert").click();
  await r1.locator(".part-hit").click();
  await expect(button("Revert")).toBeDisabled();
  await expect(r1).not.toHaveAttribute("data-exam-fault");
  await insertFault();
  await value.fill("5k");
  await ok.click();
  await button("Revert all").click();
  await expect(button("Revert all")).toBeDisabled();
  await version.selectOption("0");
  await expect(button("Delete version")).toBeDisabled();
  await version.selectOption("1");
  await button("Delete version").click();
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(version).toHaveValue("1");
  await button("Delete version").click();
  await dialog.getByRole("button", { name: "Delete version", exact: true }).click();
  await expect(version).toHaveValue("0");
  await button("Close Exam Manager").click();
  await expect(panel).toBeHidden();
  await view.click();
  await page.locator('[data-command-id="view-tools"]').click();
  await command.click();
  await expect(version).toHaveValue("0");
  const calls = await page.evaluate(() => (window as unknown as { examCalls: ExamAction[] }).examCalls);
  expect(calls).toEqual([
    { type: "toggle" }, { type: "newVersion" }, { type: "setFault", id: 1, value: "invalid" },
    { type: "setFault", id: 1, value: "3k" }, { type: "setFault", id: 1, value: "4k" },
    { type: "testVersion" }, { type: "revert", id: 1 }, { type: "setFault", id: 1, value: "5k" },
    { type: "revertAll" }, { type: "selectVersion", version: 0 }, { type: "selectVersion", version: 1 },
    { type: "deleteVersion" }, { type: "toggle" }, { type: "toggle" },
  ]);
});

test("Exam Manager edits a single correct choice and orders hints within the penalty budget", async ({ page }) =>
{
  const { panel, button, dialog, ok, value, insertFault } = await setup(page);
  await button("New version").click();
  await insertFault();
  await value.fill("3k");
  await ok.click();

  const content = panel.getByRole("tabpanel");
  const answer = dialog.getByRole("textbox", { name: "Answer" });
  const correct = dialog.getByLabel("Correct answer");
  const choices = content.getByRole("listitem");
  for (const text of ["5 V", "2 V", "7.5 V"])
  {
    await button("Add answer").click();
    await expect(ok).toBeDisabled();
    await answer.fill(text);
    if (text === "5 V") { await correct.check(); }
    await ok.click();
  }
  await choices.nth(1).getByRole("button").click();
  await content.getByRole("button", { name: "Edit" }).click();
  await expect(answer).toHaveValue("2 V");
  await answer.fill("2.5 V");
  await correct.check();
  await expect(dialog).toContainText("replaces the previous correct answer");
  await ok.click();
  await expect(choices.filter({ hasText: "Correct" })).toHaveCount(1);
  await expect(choices.nth(1)).toContainText("2.5 V");
  await expect(choices.nth(1)).toContainText("Correct");
  if (process.env.TIARA_WIKI_SHOTS === "1") { await panel.screenshot({ path: "../../.temp/work105/exam-selection.png" }); }
  await choices.last().getByRole("button").click();
  await content.getByRole("button", { name: "Delete" }).click();
  await expect(choices).toHaveCount(2);
  await panel.getByRole("tab", { name: "Selection" }).press("ArrowRight");
  await expect(panel.getByRole("tab", { name: "Advisor" })).toBeFocused();
  await expect(button("Insert")).toBeDisabled();
  const hint = dialog.getByRole("textbox", { name: "Hint" });
  const penalty = dialog.getByLabel("Penalty (%)");
  await button("Add hint").click();
  await hint.fill("Multiply 10 V by R2 / (R1 + R2).");
  await penalty.fill("20");
  await ok.click();
  await button("Insert").click();
  await expect(hint).toHaveValue("");
  await hint.fill("Which resistor changed?");
  await penalty.fill("81");
  await expect(dialog.getByRole("alert")).toContainText("cannot exceed 100%");
  await expect(ok).toBeDisabled();
  await penalty.fill("10");
  await ok.click();
  await expect(content).toContainText("Hint 1 of 2");
  await expect(button("Previous")).toBeDisabled();
  await button("Next").click();
  await expect(button("Next")).toBeDisabled();
  await expect(content).toContainText("Multiply 10 V");
  await button("Previous").click();
  await button("Edit").click();
  await expect(hint).toHaveValue("Which resistor changed?");
  await expect(penalty).toHaveValue("10");
  await hint.fill("Check the value of R1. How does it affect the current through R2?");
  await ok.click();
  await expect(content).toContainText("Using all hints costs 30%.");
  if (process.env.TIARA_WIKI_SHOTS === "1") { await panel.screenshot({ path: "../../.temp/work105/exam-advisor.png" }); }
  await content.getByRole("button", { name: "Delete" }).click();
  await expect(content).toContainText("Hint 1 of 1");
  await expect(content).toContainText("Multiply 10 V");
  await expect(content).toContainText("Using all hints costs 20%.");
});
