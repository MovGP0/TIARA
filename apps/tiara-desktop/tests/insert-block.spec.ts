import { expect, test, type Page } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";
import type { BlockSpec } from "../src/block-wizard/BlockWizard";

type Mode = "normal" | "native" | "inspect" | "no-owner" | "begin-error" | "preview-error" | "stage-error" | "deferred";
type Call = { command: string; args: { token?: string; owner?: string; spec?: BlockSpec; at?: unknown } };

async function open(page: Page, mode: Mode = "normal")
{
  await mockTauri(page, ({ empty, mode }) =>
  {
    const recorded = ["begin_block_wizard", "preview_block", "stage_block", "place_new_macro", "discard_macro_wizard"];
    const calls: { command: string; args: Record<string, unknown> }[] = [];
    const held: { resolve: () => void; reject: (error: Error) => void }[] = [];
    const tabs = [{ id: "a", name: "Circuit", modified: false }];
    const snapshot: Record<string, unknown> = { ...empty, format: mode === "native" ? "tsc" : "tsm",
      access: mode === "inspect" ? "inspect" : "edit", name: "Circuit", documentId: "a", documents: tabs };
    if (mode !== "no-owner") { snapshot.interactiveOwner = "a:[]"; }
    const preview = (spec: { name: string }) => ({ part: { id: 1, kind: "Macro", at: { x: 0, y: 0 }, rotation: "None", mirrored: false,
      label: "U1", value: spec.name, hidden: false, locked: false, pins: [] }, symbol: { id: 1, name: spec.name, available: true, class: null,
        bounds: { left: 0, top: 0, right: 6, bottom: 4 }, notices: [], primitives: [
          { type: "shape", mode: "rectangle", from: { x: 0, y: 0 }, to: { x: 6, y: 4 }, stroke: [0,0,0], fill: null, width: 1 }] } });
    Object.assign(window, { isTauri: true, __blockCalls: calls, __heldPreviews: held, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        if (recorded.includes(command)) { calls.push({ command, args: JSON.parse(JSON.stringify(args)) }); }
        switch (command)
        {
          case "analysis_status": return { sources: [], canRepeat: false, result: null };
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          case "begin_block_wizard":
            if (mode === "begin-error") { throw new Error("The sheet is not open for editing."); }
            return { token: "block-1", name: "Block 1" };
          case "preview_block":
          {
            const spec = args.spec as { name: string };
            if (mode === "preview-error") { throw new Error("The block builder rejected the pin list."); }
            if (mode === "deferred")
            {
              return new Promise((resolve, reject) => held.push({ resolve: () => resolve(preview(spec)), reject }));
            }
            return preview(spec);
          }
          case "stage_block":
            if (mode === "stage-error") { throw new Error("The block could not be staged because the sheet changed."); }
            return preview(args.spec as { name: string });
          case "place_new_macro":
          {
            const staged = [...calls].reverse().find(c => c.command === "stage_block")!.args.spec as { name: string };
            const { part, symbol } = preview(staged);
            return { ...snapshot, parts: [{ ...part, at: args.at }], symbols: [symbol], selected: [1] };
          }
          case "discard_macro_wizard": return null;
          default: return snapshot;
        }
      }
    } });
  }, { empty: emptySnapshot, mode });
  await page.goto("/");
}

async function calls(page: Page, name: string)
{
  return page.evaluate(command => (window as unknown as { __blockCalls: Call[] })
    .__blockCalls.filter(c => c.command === command).map(c => c.args), name);
}

async function release(page: Page, index: number)
{
  await page.evaluate(i => (window as unknown as { __heldPreviews: { resolve: () => void }[] }).__heldPreviews[i].resolve(), index);
}

const sheet = (page: Page) => page.getByRole("application", { name: "Schematic sheet" });
const ghost = (page: Page) => page.locator(".pending-macro");
const wizard = (page: Page) => page.getByRole("dialog", { name: "Block Wizard" });
const pins = (page: Page, edge: "Top" | "Right" | "Bottom" | "Left") => wizard(page).getByLabel(`${edge} pins`, { exact: true });
const ok = (page: Page) => wizard(page).getByRole("button", { name: "OK", exact: true });
const place = (page: Page) => wizard(page).getByRole("button", { name: "Place", exact: true });
const heading = (page: Page) => wizard(page).locator(".block-wizard-title");
const previewFigure = (page: Page) => wizard(page).getByRole("figure", { name: "Block symbol preview" });

/** Vcc on top, A and B on the left, Q and ~Q~ on the right, GND at the bottom; entered with stray separators and blanks. */
const sample: BlockSpec = { name: "Block 1", top: "Vcc", right: "Q\n~Q~", bottom: "GND", left: "A\nB" };

async function insertFromMenu(page: Page)
{
  await page.getByRole("menuitem", { name: "Insert", exact: true }).click();
  await page.locator('[data-command-id="mnBlock"]').click();
}

async function openWizard(page: Page, mode: Mode = "normal")
{
  await open(page, mode);
  await insertFromMenu(page);
  await expect(wizard(page)).toBeVisible();
  await expect(wizard(page).getByLabel("Block name")).toHaveValue("Block 1");
  await expect(heading(page)).toHaveText("Name the block and its pins");
}

async function fillSample(page: Page)
{
  await pins(page, "Top").fill("  Vcc , ");
  await pins(page, "Left").fill(" A ,, B ");
  await pins(page, "Right").fill("Q\n\n  ~Q~  \n");
  await pins(page, "Bottom").fill("GND");
  await expect(wizard(page).getByText("6 pins", { exact: true })).toBeVisible();
}

async function toSymbolStep(page: Page)
{
  await fillSample(page);
  await ok(page).click();
  await expect(heading(page)).toHaveText("Edit the block symbol");
}

test("Insert > Block… has no shortcut and starts the wizard for the interactive owner", async ({ page }) =>
{
  await open(page);
  await page.getByRole("menuitem", { name: "Insert", exact: true }).click();
  const item = page.locator('[data-command-id="mnBlock"]');
  await expect(item).toBeEnabled();
  await expect(item).not.toContainText("Ctrl");
  await item.click();
  await expect(wizard(page)).toBeVisible();
  expect(await calls(page, "begin_block_wizard")).toStrictEqual([{ owner: "a:[]" }]);
  await expect(wizard(page).getByLabel("Block name")).toBeFocused();
  expect(await calls(page, "preview_block")).toHaveLength(0);
});

test("the sample block previews with normalized pin lists, places after editing and ends selected", async ({ page }) =>
{
  await openWizard(page);
  await toSymbolStep(page);
  const [first] = await calls(page, "preview_block");
  expect(first).toStrictEqual({ token: "block-1", spec: sample });
  expect(Object.keys(first.spec!).sort()).toEqual(["bottom", "left", "name", "right", "top"]);
  await expect(previewFigure(page)).toContainText("6 pins");
  await expect(previewFigure(page).locator(".model-symbol-preview")).toBeVisible();
  await expect(place(page)).toBeEnabled();

  await wizard(page).getByLabel("Block name").fill("  Flip Flop ");
  await pins(page, "Right").fill("Q, ~Q~, EN");
  const edited: BlockSpec = { ...sample, name: "Flip Flop", right: "Q\n~Q~\nEN" };
  await expect.poll(async () => (await calls(page, "preview_block")).at(-1)).toStrictEqual({ token: "block-1", spec: edited });
  await expect(previewFigure(page)).toContainText("7 pins");
  await place(page).click();

  await expect(wizard(page)).toHaveCount(0);
  await expect(ghost(page)).toBeVisible();
  await expect(page.locator(".canvas-hint")).toHaveCount(0);
  expect(await calls(page, "stage_block")).toStrictEqual([{ token: "block-1", spec: edited }]);
  expect(await calls(page, "place_new_macro")).toHaveLength(0);

  await sheet(page).click({ position: { x: 200, y: 160 } });
  await expect(ghost(page)).toHaveCount(0);
  await expect(page.locator('[data-part-id="1"]')).toHaveClass(/selected/);
  expect(await calls(page, "place_new_macro")).toEqual([expect.objectContaining({ token: "block-1" })]);
  expect(await calls(page, "discard_macro_wizard")).toHaveLength(0);
});

test("Enter places the staged block", async ({ page }) =>
{
  await openWizard(page);
  await toSymbolStep(page);
  await place(page).click();
  await expect(ghost(page)).toBeVisible();
  await page.keyboard.press("Enter");
  await expect(ghost(page)).toHaveCount(0);
  await expect(page.locator('[data-part-id="1"]')).toHaveClass(/selected/);
  expect(await calls(page, "place_new_macro")).toEqual([expect.objectContaining({ token: "block-1" })]);
});

test("validation explains a missing name, missing pins and duplicate pins without asking the host", async ({ page }) =>
{
  await openWizard(page);
  const name = wizard(page).getByLabel("Block name");
  await name.fill("   ");
  await expect(wizard(page)).toContainText("Enter a block name.");
  await expect(name).toHaveAttribute("aria-invalid", "true");
  await ok(page).click();
  await expect(wizard(page).getByRole("alert")).toHaveText("Add at least one pin name to an edge.");
  await expect(heading(page)).toHaveText("Name the block and its pins");

  await name.fill("Block 1");
  await pins(page, "Left").fill("A, B");
  await pins(page, "Right").fill("b");
  await expect(wizard(page).getByRole("alert")).toHaveCount(0);
  await expect(pins(page, "Left")).toHaveAttribute("aria-invalid", "true");
  await expect(pins(page, "Right")).toHaveAttribute("aria-invalid", "true");
  await expect(wizard(page).locator(".block-wizard-left .block-wizard-problem")).toHaveText("Use unique pin names. Check B for duplicates, ignoring case.");
  await expect(wizard(page).locator(".block-wizard-right .block-wizard-problem")).toHaveText("Use unique pin names. Check b for duplicates, ignoring case.");
  await ok(page).click();
  await expect(heading(page)).toHaveText("Name the block and its pins");

  await pins(page, "Right").fill("Q");
  await expect(pins(page, "Left")).not.toHaveAttribute("aria-invalid", "true");
  await expect(wizard(page).locator(".block-wizard-problem")).toHaveCount(0);
  expect(await calls(page, "preview_block")).toHaveLength(0);
  expect(await calls(page, "stage_block")).toHaveLength(0);
});

test("a duplicate pin added on the symbol step disables Place until it is fixed", async ({ page }) =>
{
  await openWizard(page);
  await toSymbolStep(page);
  await pins(page, "Bottom").fill("GND, vcc");
  await expect(previewFigure(page)).toContainText("Fix the problems to update the preview.");
  await expect(place(page)).toBeDisabled();
  await pins(page, "Bottom").fill("GND");
  await expect(place(page)).toBeEnabled();
  expect(await calls(page, "preview_block")).toHaveLength(1);
});

test("a host error on OK keeps the first step and the wizard token", async ({ page }) =>
{
  await openWizard(page, "preview-error");
  await fillSample(page);
  await ok(page).click();
  await expect(wizard(page).getByRole("alert")).toContainText("rejected the pin list");
  await expect(heading(page)).toHaveText("Name the block and its pins");
  await expect(ok(page)).toBeEnabled();
  await wizard(page).getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(wizard(page)).toHaveCount(0);
  await expect.poll(() => calls(page, "discard_macro_wizard")).toStrictEqual([{ token: "block-1" }]);
  expect(await calls(page, "stage_block")).toHaveLength(0);
});

test("a host error while staging keeps the wizard open without a pending block", async ({ page }) =>
{
  await openWizard(page, "stage-error");
  await toSymbolStep(page);
  await place(page).click();
  await expect(wizard(page).getByRole("alert")).toContainText("could not be staged");
  await expect(wizard(page)).toBeVisible();
  await expect(ghost(page)).toHaveCount(0);
  await expect(place(page)).toBeEnabled();
  expect(await calls(page, "stage_block")).toHaveLength(1);
  expect(await calls(page, "place_new_macro")).toHaveLength(0);
  expect(await calls(page, "discard_macro_wizard")).toHaveLength(0);
});

test("a host error when starting shows the error without opening the wizard", async ({ page }) =>
{
  await open(page, "begin-error");
  await insertFromMenu(page);
  await expect(page.getByRole("alert")).toContainText("not open for editing");
  await expect(wizard(page)).toHaveCount(0);
  await expect(ghost(page)).toHaveCount(0);
  expect(await calls(page, "discard_macro_wizard")).toHaveLength(0);
});

test("Cancel, the close button and Escape discard the wizard", async ({ page }) =>
{
  await openWizard(page);
  await fillSample(page);
  await wizard(page).getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(wizard(page)).toHaveCount(0);
  await expect.poll(() => calls(page, "discard_macro_wizard")).toStrictEqual([{ token: "block-1" }]);

  await insertFromMenu(page);
  await expect(wizard(page)).toBeVisible();
  await wizard(page).getByRole("button", { name: "Close Block Wizard" }).click();
  await expect(wizard(page)).toHaveCount(0);
  await expect.poll(async () => (await calls(page, "discard_macro_wizard")).length).toBe(2);

  await insertFromMenu(page);
  await expect(wizard(page)).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(wizard(page)).toHaveCount(0);
  await expect.poll(async () => (await calls(page, "discard_macro_wizard")).length).toBe(3);
  expect(await calls(page, "begin_block_wizard")).toHaveLength(3);
  expect(await calls(page, "stage_block")).toHaveLength(0);
  expect(await calls(page, "place_new_macro")).toHaveLength(0);
});

test("Escape discards the pending block", async ({ page }) =>
{
  await openWizard(page);
  await toSymbolStep(page);
  await place(page).click();
  await expect(ghost(page)).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(ghost(page)).toHaveCount(0);
  await expect.poll(() => calls(page, "discard_macro_wizard")).toStrictEqual([{ token: "block-1" }]);
  expect(await calls(page, "place_new_macro")).toHaveLength(0);
});

test("switching tools discards the pending block", async ({ page }) =>
{
  await openWizard(page);
  await toSymbolStep(page);
  await place(page).click();
  await expect(ghost(page)).toBeVisible();
  await page.getByRole("menuitem", { name: "Insert", exact: true }).click();
  await page.locator('[data-command-id="mnShape"]').hover();
  await page.locator('[data-command-id="mnRectangle"]').click();
  await expect(ghost(page)).toHaveCount(0);
  await expect.poll(() => calls(page, "discard_macro_wizard")).toStrictEqual([{ token: "block-1" }]);
  expect(await calls(page, "place_new_macro")).toHaveLength(0);
});

test("Skip Wizard opens an empty symbol step that previews once pins are added", async ({ page }) =>
{
  await openWizard(page);
  await fillSample(page);
  await wizard(page).getByRole("button", { name: "Skip Wizard" }).click();
  await expect(heading(page)).toHaveText("Edit the block symbol");
  await expect(heading(page)).toBeFocused();
  await expect(wizard(page).getByLabel("Block name")).toHaveValue("Block 1");
  for (const edge of ["Top", "Right", "Bottom", "Left"] as const) { await expect(pins(page, edge)).toHaveValue(""); }
  await expect(previewFigure(page)).toContainText("Add pin names to an edge to preview the block.");
  await expect(place(page)).toBeDisabled();
  expect(await calls(page, "preview_block")).toHaveLength(0);

  await pins(page, "Left").fill("IN");
  await expect.poll(() => calls(page, "preview_block"))
    .toStrictEqual([{ token: "block-1", spec: { name: "Block 1", top: "", right: "", bottom: "", left: "IN" } }]);
  await expect(previewFigure(page)).toContainText("1 pin");
  await expect(place(page)).toBeEnabled();
  await place(page).click();
  await expect(ghost(page)).toBeVisible();
  expect(await calls(page, "stage_block"))
    .toStrictEqual([{ token: "block-1", spec: { name: "Block 1", top: "", right: "", bottom: "", left: "IN" } }]);
});

test("Back keeps the pins and OK previews the changed block again", async ({ page }) =>
{
  await openWizard(page);
  await toSymbolStep(page);
  await wizard(page).getByRole("button", { name: "Back", exact: true }).click();
  await expect(heading(page)).toHaveText("Name the block and its pins");
  await expect(wizard(page).getByLabel("Block name")).toBeFocused();
  await expect(pins(page, "Right")).toHaveValue("Q\n\n  ~Q~  \n");
  await pins(page, "Top").fill("Vcc, VEE");
  await ok(page).click();
  await expect(heading(page)).toHaveText("Edit the block symbol");
  expect((await calls(page, "preview_block")).at(-1)).toStrictEqual({ token: "block-1", spec: { ...sample, top: "Vcc\nVEE" } });
  await expect(previewFigure(page)).toContainText("7 pins");
  await place(page).click();
  expect(await calls(page, "stage_block")).toStrictEqual([{ token: "block-1", spec: { ...sample, top: "Vcc\nVEE" } }]);
});

test("stale preview results are dropped on both steps", async ({ page }) =>
{
  await openWizard(page, "deferred");
  await pins(page, "Left").fill("A");
  await ok(page).click();
  await expect(wizard(page).getByRole("button", { name: "Checking…" })).toBeDisabled();
  await expect(wizard(page)).toContainText("Checking the block…");

  // Editing while OK is checking supersedes that request; its late answer must not advance the wizard.
  await pins(page, "Left").fill("A, B");
  await expect(ok(page)).toBeEnabled();
  await release(page, 0);
  await expect(heading(page)).toHaveText("Name the block and its pins");

  await ok(page).click();
  await expect.poll(async () => (await calls(page, "preview_block")).length).toBe(2);
  await release(page, 1);
  await expect(heading(page)).toHaveText("Edit the block symbol");
  await expect(place(page)).toBeEnabled();

  // On the symbol step only the preview for the current fields may enable Place.
  await pins(page, "Right").fill("Q");
  await expect(previewFigure(page)).toContainText("Updating preview…");
  await expect(place(page)).toBeDisabled();
  await expect.poll(async () => (await calls(page, "preview_block")).length).toBe(3);
  await pins(page, "Right").fill("Q, R");
  await expect.poll(async () => (await calls(page, "preview_block")).length).toBe(4);
  await release(page, 2);
  await expect(previewFigure(page)).toContainText("Updating preview…");
  await expect(place(page)).toBeDisabled();
  await release(page, 3);
  await expect(previewFigure(page)).toContainText("4 pins");
  await expect(place(page)).toBeEnabled();

  const requested = await calls(page, "preview_block");
  expect(requested.map(r => r.spec)).toStrictEqual([
    { name: "Block 1", top: "", right: "", bottom: "", left: "A" },
    { name: "Block 1", top: "", right: "", bottom: "", left: "A\nB" },
    { name: "Block 1", top: "", right: "Q", bottom: "", left: "A\nB" },
    { name: "Block 1", top: "", right: "Q\nR", bottom: "", left: "A\nB" },
  ]);
  await place(page).click();
  expect((await calls(page, "stage_block"))[0].spec).toStrictEqual(requested[3].spec);
});

for (const mode of ["native", "inspect", "no-owner"] as const)
{
  test(`Insert > Block… is disabled without an editable interactive draft (${mode})`, async ({ page }) =>
  {
    await open(page, mode);
    await page.getByRole("menuitem", { name: "Insert", exact: true }).click();
    await expect(page.locator('[data-command-id="mnBlock"]')).toBeDisabled();
    await page.keyboard.press("Escape");
    await expect(wizard(page)).toHaveCount(0);
    expect(await calls(page, "begin_block_wizard")).toHaveLength(0);
  });
}
