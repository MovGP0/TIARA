import { expect, test, type Page } from "@playwright/test";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot } from "../src/types";
import type { BlockSpec, FlowAction, FlowBlock, FlowView } from "../src/flowchart/bridge";
import { mockTauri } from "./fixtures/tauri";

function block(id: number, title: string, spec: BlockSpec): FlowBlock {
  return {
    id, kind: spec.kind, spec, x: 160, y: 60 + id * 120, userLabel: "", label: "flowchart_label" + (id + 1),
    paths: [], captions: [title], delay: spec.kind === "delay" ? 10 : null, unit: "ms", lines: [],
  };
}

const sample: FlowView = {
  target: "PIC16F84A", session: "chart1", revision: 0, name: "Untitled.tfc", dirty: false, canUndo: false, canRedo: false,
  problem: "", notice: "",
  blocks: [block(0, "START", { kind: "start" }), block(1, "Delay 10 ms", { kind: "delay", duration: 10, micros: false }),
    block(2, "STOP", { kind: "stop" })],
  connections: [0, 1].map(source => ({ source, branch: 0, input: 0, destination: source + 1, paths: [] })),
  generated: { asm: "fc_1:\n        MOVLW   0x0C\n", lst: "0004  300C    MOVLW   0x0C\n", hex: ":00000001FF\n" },
};

interface Request { session: string | null; revision: number; action: FlowAction }
interface State {
  requests: Request[];
  dirty: boolean;
  cancel?: string;
  hold?: boolean;
  release?: () => void;
}

async function start(page: Page, initial = sample) {
  await mockTauri(page, ({ initial, empty, analysis }) => {
    const state: State = { requests: [], dirty: false };
    let view: FlowView | null = null;
    const history: FlowView[] = [];
    const redo: FlowView[] = [];
    let serial = 0;
    Object.assign(window, {
      isTauri: true, chartFixture: state,
      __TAURI_INTERNALS__: { invoke: async (command: string, args: Request & { request: Request; dirty: boolean }) => {
        if (command === "analysis_status") { return analysis; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "set_flowchart_draft") { state.dirty = args.dirty; return; }
        if (command !== "flowchart") { return structuredClone(empty); }
        const { session, revision, action: a } = args.request;
        state.requests.push(structuredClone(args.request));
        if ((view?.session ?? null) !== session || (view?.revision ?? 0) !== revision) { throw new Error("Stale chart"); }
        if (state.hold) { await new Promise<void>(resolve => { state.release = () => { state.hold = false; resolve(); }; }); }
        if (state.cancel === a.type) { state.cancel = undefined; return null; }
        if (a.type === "new" || a.type === "open") {
          view = structuredClone(initial);
          view.session = "chart" + ++serial;
          if (a.type === "open") { view.name = "Loop.tfc"; }
          state.dirty = false;
          history.length = 0; redo.length = 0;
          return structuredClone(view);
        }
        if (!view) { throw new Error("No chart"); }
        if (a.type === "close") { view = null; return null; }
        view.notice = "";
        if (a.type === "target") {
          view.target = a.target;
        } else if (a.type === "undo" || a.type === "redo") {
          (a.type === "undo" ? redo : history).push(view);
          view = (a.type === "undo" ? history : redo).pop()!;
        } else if (a.type === "save" || a.type === "saveAs") {
          view.dirty = false;
          view.name = "Timer.tfc";
          view.notice = "Saved Timer.tfc";
        } else if (a.type === "export") {
          view.notice = "Saved timer." + a.format;
        } else {
          const previous = structuredClone(view);
          const target = "id" in a ? view.blocks.find(b => b.id === a.id)! : null;
          if (a.type === "label" && target) {
            if (a.text === "λ") { throw new Error("TFC cannot represent λ in Windows-1252."); }
            target.userLabel = a.text;
          }
          if (a.type === "update" && target) { target.spec = a.block; }
          if (a.type === "update" && target && a.block.kind === "delay") {
            target.captions = ["Delay " + a.block.duration + (a.block.micros ? " us" : " ms")];
          }
          if (a.type === "move" && target) { target.x = a.x; target.y = a.y; }
          if (a.type === "delete") { view.blocks = view.blocks.filter(b => b.id !== a.id); }
          if (a.type === "add") {
            view.blocks.push({ ...view.blocks[1], kind: a.block.kind, spec: a.block, captions: ["Added"], id: 5, x: a.x, y: a.y });
            view.generated = null; view.problem = "Block 5 is unreachable from Start.";
          }
          if (a.type === "connect" || a.type === "disconnect") {
            view.connections = view.connections.filter(c => !(c.source === a.source && c.branch === a.branch));
            if (a.type === "connect") { view.connections.push({ ...a, input: 0, paths: [] }); }
          }
          history.push(previous); redo.length = 0; view.dirty = true;
        }
        view.canUndo = !!history.length; view.canRedo = !!redo.length;
        view.revision = revision + 1;
        return structuredClone(view);
      } },
    });
  }, { empty: emptySnapshot, analysis: emptyAnalysis, initial });
  await page.goto("/");
  await page.getByRole("menuitem", { name: "Tools", exact: true }).click();
  await page.locator('[data-command-id="mnFlowchartEditor"]').click();
  const panel = page.getByRole("region", { name: "Flowchart Editor", exact: true });
  await expect(panel).toBeVisible();
  return {
    panel,
    button: (name: string) => panel.getByRole("button", { name, exact: true }),
    tab: page.locator('[data-dock-tab="flowchart"]').getByRole("tab"),
  };
}

const requests = (page: Page) => page.evaluate(() => (window as unknown as { chartFixture: State }).chartFixture.requests);
const configure = (page: Page, patch: Partial<State>) => page.evaluate(data => {
  Object.assign((window as unknown as { chartFixture: State }).chartFixture, data);
}, patch);

test("edits use the owning tab's current revision and keyboard save applies drafts", async ({ page }) => {
  const { panel, button, tab } = await start(page);
  await button("Delay 10 ms · #1").click();
  await panel.getByLabel("Duration").fill("24");
  await panel.getByLabel("Unit").selectOption("us");
  await panel.getByLabel("User label").fill("Sample");
  await expect(tab.getByLabel("Unsaved changes")).toBeVisible();
  await page.keyboard.press("Control+s");
  await expect(tab).toHaveText(/Timer.tfc/);
  await expect(tab.getByLabel("Unsaved changes")).toHaveCount(0);
  expect(await requests(page)).toEqual([
    { session: null, revision: 0, action: { type: "new", discard: false } },
    { session: "chart1", revision: 0, action: { type: "update", id: 1, block: { kind: "delay", micros: true, duration: 24 } } },
    { session: "chart1", revision: 1, action: { type: "label", id: 1, text: "Sample" } },
    { session: "chart1", revision: 2, action: { type: "save" } },
  ]);
  await button("Undo").click();
  await expect(button("Delay 24 us · #1")).toBeVisible();
  await button("Redo").click();
  await expect(button("Sample · #1")).toBeVisible();
  await page.keyboard.press("Control+Shift+s");
  await expect.poll(async () => (await requests(page)).at(-1)?.action.type).toBe("saveAs");
});

test("cancelled open, failed edit and cancelled save on close preserve the chart", async ({ page }) => {
  const { panel, button, tab } = await start(page);
  await button("START · #0").click();
  const field = panel.getByLabel("User label");
  await field.fill("λ");
  await button("Apply").click();
  await expect(panel.getByRole("alert")).toContainText("Windows-1252");
  await expect(field).toHaveValue("λ");
  await configure(page, { cancel: "open" });
  await button("Open…").click();
  const dialog = page.getByRole("dialog", { name: "Save flowchart changes?" });
  await dialog.getByRole("button", { name: "Discard" }).click();
  await expect(field).toHaveValue("λ");
  await expect(tab).toContainText("Untitled.tfc");
  await field.fill("Begin");
  await configure(page, { cancel: "save" });
  await page.keyboard.press("Control+w");
  await dialog.getByRole("button", { name: "Save", exact: true }).click();
  await expect(button("Begin · #0")).toBeVisible();
  await expect(tab.getByLabel("Unsaved changes")).toBeVisible();
  await page.keyboard.press("Control+w");
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(panel).toBeVisible();
  await page.keyboard.press("Control+w");
  await dialog.getByRole("button", { name: "Discard" }).click();
  await expect(tab).toHaveCount(0);
  expect((await requests(page)).at(-1)?.action).toEqual({ type: "close", discard: true });
});

test("split view highlights generated formats and prevents duplicate exports", async ({ page }) => {
  const { panel, button } = await start(page);
  await button("Split").click();
  await button("Delay 10 ms · #1").click();
  await expect(panel.locator('pre[data-language="asm"] [data-current]')).toHaveText(/fc_1:/);
  await expect(panel.locator('pre[data-language="asm"] [data-token="keyword"]')).toHaveText("MOVLW");
  await button("LST").click();
  await expect(panel.getByLabel("LST output")).toContainText("300C");
  await button("HEX").click();
  await expect(panel.getByLabel("HEX output")).toContainText(":00000001FF");
  await configure(page, { hold: true });
  await button("Export HEX…").click();
  await expect(button("Save")).toBeDisabled();
  await page.keyboard.press("Control+s");
  await page.keyboard.press("Control+w");
  await page.evaluate(() => (window as unknown as { chartFixture: State }).chartFixture.release!());
  await expect(panel.getByRole("status").filter({ hasText: "Saved timer.hex" })).toBeVisible();
  expect((await requests(page)).map(r => r.action)).toEqual([{ type: "new", discard: false }, { type: "export", format: "hex" }]);
});

test("placement, connections, drag and named generation failures in a docked chart", async ({ page }) => {
  const { panel, button } = await start(page);
  await button("Assignment").click();
  const canvas = panel.getByRole("group", { name: "Flowchart canvas" });
  await canvas.click({ position: { x: 200, y: 120 } });
  await expect(button("Added · #5")).toHaveAttribute("aria-pressed", "true");
  await panel.getByRole("combobox", { name: "Next", exact: true }).selectOption("2");
  expect((await requests(page)).at(-1)?.action).toEqual({ type: "connect", source: 5, destination: 2, branch: 0 });
  await panel.getByRole("combobox", { name: "Next", exact: true }).selectOption("");
  expect((await requests(page)).at(-1)?.action).toEqual({ type: "disconnect", source: 5, branch: 0 });
  const box = (await button("Added · #5").boundingBox())!;
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + 120, box.y + 110, { steps: 4 });
  await page.mouse.up();
  await expect.poll(async () => (await requests(page)).at(-1)?.action.type).toBe("move");
  await button("Split").click();
  await expect(panel.getByText("Block 5 is unreachable from Start.")).toBeVisible();
  await expect(button("Export ASM…")).toBeDisabled();
  await button("Delete block").click();
  await expect(button("Added · #5")).toHaveCount(0);
});

test("PIC16F73 adder edits allow full port masks, variable operands and a feedback loop", async ({ page }) => {
  const adder: FlowView = { ...sample,
    blocks: [
      block(0, "START", { kind: "start" }),
      block(1, "Read A", { kind: "read", variable: "a", mask: 255, port: "PORTA" }),
      block(2, "Read B", { kind: "read", variable: "b", mask: 255, port: "PORTB" }),
      block(3, "Copy", { kind: "copy", variable: "sum", source: "a" }),
      block(4, "Add", { kind: "add", variable: "sum", source: "b" }),
      block(5, "Output", { kind: "writeVariable", variable: "sum", port: "PORTB", mask: 255 }),
    ],
    generated: null,
    connections: [0, 1, 2, 3, 4].map(source => ({ source, branch: 0, input: 0, destination: source + 1, paths: [] })),
  };
  const { panel, button, tab } = await start(page, adder);
  const target = panel.getByLabel("Target MCU");
  await target.selectOption("PIC16F73");
  await expect(tab.getByLabel("Unsaved changes")).toHaveCount(0);
  for (const [label, variable, source] of [
    ["Read A · #1", "x", ""], ["Read B · #2", "y", ""],
    ["Copy · #3", "z", "x"], ["Add · #4", "z", "y"], ["Output · #5", "z", ""],
  ]) {
    await button(label).click();
    await panel.getByRole("textbox", { name: "Variable" }).fill(variable);
    await expect(target).toBeDisabled();
    if (source) { await panel.getByRole("textbox", { name: "Source" }).fill(source); }
    if (label === "Output · #5") { await panel.getByRole("combobox", { name: "Port" }).selectOption("PORTC"); }
    await button("Apply").click();
    await expect(target).toBeEnabled();
  }
  await panel.getByRole("combobox", { name: "Next" }).selectOption("1");
  await button("Save as…").click();
  await expect(tab).toHaveText(/Timer.tfc/);
  expect((await requests(page)).slice(1).map(r => r.action)).toEqual([
    { type: "target", target: "PIC16F73" },
    { type: "update", id: 1, block: { kind: "read", port: "PORTA", variable: "x", mask: 255 } },
    { type: "update", id: 2, block: { kind: "read", port: "PORTB", variable: "y", mask: 255 } },
    { type: "update", id: 3, block: { kind: "copy", variable: "z", source: "x" } },
    { type: "update", id: 4, block: { kind: "add", variable: "z", source: "y" } },
    { type: "update", id: 5, block: { kind: "writeVariable", port: "PORTC", variable: "z", mask: 255 } },
    { type: "connect", source: 5, destination: 1, branch: 0 },
    { type: "saveAs" },
  ]);
});

test("keyboard selection and nudging stay scoped to the focused chart", async ({ page }) => {
  const { panel, button } = await start(page);
  await button("Delay 10 ms · #1").focus();
  await page.keyboard.press("Enter");
  await page.keyboard.press("Shift+ArrowLeft");
  await expect.poll(async () => (await requests(page)).at(-1)?.action)
    .toEqual({ type: "move", id: 1, x: 120, y: 180 });
  await button("STOP · #2").focus();
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Delete");
  expect(await requests(page)).toHaveLength(2);
  await button("Delay 10 ms · #1").focus();
  await page.keyboard.press("Delete");
  await expect(panel.getByLabel("Duration")).toHaveCount(0);
  expect((await requests(page)).at(-1)?.action).toEqual({ type: "delete", id: 1 });
});

test("splitting a chart preserves pending fields and only offers supported tab actions", async ({ page }) => {
  const { panel, button, tab } = await start(page);
  await button("Delay 10 ms · #1").click();
  await panel.getByLabel("Duration").fill("32");
  await tab.click({ button: "right" });
  const actions = page.getByRole("menu", { name: "Tab actions" });
  await expect(actions).toBeVisible();
  await expect(actions.getByRole("menuitem", { name: "Move to new window" })).toHaveCount(0);
  await actions.getByRole("menuitem", { name: "Split right" }).click();
  await expect(page.getByRole("separator", { name: "Resize editor groups" })).toBeVisible();
  await expect(panel.getByLabel("Duration")).toHaveValue("32");
  await button("Revert").click();
  await page.keyboard.press("Control+w");
  await expect(tab).toHaveCount(0);
  expect((await requests(page)).at(-1)?.action).toEqual({ type: "close", discard: false });
});
