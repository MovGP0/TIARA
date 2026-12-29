import { expect, test, type Page } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";
import type { BlockSpec } from "../src/block-wizard/BlockWizard";

type Mode = "normal" | "macro-editor" | "preview-error" | "commit-error" | "begin-error";
type Guard = "native" | "inspect" | "no-owner" | "unselected" | "multiple" | "not-macro" | "locked" | "hidden" | "unavailable" | "unsupported";
type Call = { command: string; args: { token?: string; owner?: string; id?: number; spec?: BlockSpec } };

/** The block the host hands back from begin_symbol_edit: 6 pins. */
const initial: BlockSpec = { name: "Flip Flop", top: "Vcc", right: "Q\n~Q~", bottom: "GND", left: "D\nCLK" };

async function open(page: Page, mode: Mode = "normal", guard?: Guard)
{
  await mockTauri(page, ({ empty, mode, guard, initial }) =>
  {
    const recorded = ["begin_symbol_edit", "preview_block", "commit_symbol_edit", "discard_macro_wizard",
      "begin_block_wizard", "stage_block", "place_new_macro"];
    const calls: { command: string; args: Record<string, unknown> }[] = [];
    const pinsOf = (spec: Record<string, string>) => ["top", "right", "bottom", "left"]
      .flatMap(edge => spec[edge].split("\n").filter(Boolean)).map((name, i) => ({ name, offset: { x: i % 2 ? 6 : 0, y: i } }));
    const part = (id: number, spec: Record<string, string>) => ({ id, kind: guard === "not-macro" ? "Resistor" : "Macro",
      at: { x: 10 * id, y: 10 }, rotation: "None", mirrored: false, label: `U${id}`, value: spec.name,
      hidden: guard === "hidden", locked: guard === "locked", pins: pinsOf(spec) });
    const symbol = (id: number, name: string) => ({ id, name, available: guard !== "unavailable", class: null,
      symbolEditor: guard === "unsupported" ? null : mode === "macro-editor" ? "macro" : "block",
      bounds: { left: 0, top: 0, right: 6, bottom: 4 }, notices: [], primitives: [
        { type: "shape", mode: "rectangle", from: { x: 0, y: 0 }, to: { x: 6, y: 4 }, stroke: [0, 0, 0], fill: null, width: 1 }] });
    const ids = guard === "multiple" ? [1, 2] : [1];
    let snapshot: Record<string, unknown> = { ...empty, format: guard === "native" ? "tsc" : "tsm",
      access: guard === "inspect" ? "inspect" : "edit", name: "Circuit", documentId: "a",
      documents: [{ id: "a", name: "Circuit", modified: false }],
      parts: ids.map(id => part(id, initial)), symbols: ids.map(id => symbol(id, initial.name)),
      selected: guard === "unselected" ? [] : ids };
    if (guard !== "no-owner") { snapshot.interactiveOwner = "a:[]"; }
    const preview = (spec: Record<string, string>) => ({ part: part(1, spec), symbol: symbol(1, spec.name) });
    Object.assign(window, { isTauri: true, __symbolCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        if (recorded.includes(command)) { calls.push({ command, args: JSON.parse(JSON.stringify(args)) }); }
        switch (command)
        {
          case "analysis_status": return { sources: [], canRepeat: false, result: null };
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          case "begin_symbol_edit":
            if (mode === "begin-error") { throw new Error("The macro symbol is no longer editable."); }
            return { token: "symbol-1", spec: initial };
          case "preview_block":
            if (mode === "preview-error") { throw new Error("The block builder rejected the pin list."); }
            return preview(args.spec as Record<string, string>);
          case "commit_symbol_edit":
          {
            if (mode === "commit-error") { throw new Error("The symbol could not be saved because the sheet changed."); }
            const spec = args.spec as Record<string, string>;
            snapshot = { ...snapshot, parts: [part(1, spec)], symbols: [symbol(1, spec.name)], selected: [1], documents: [{ id: "a", name: "Circuit", modified: true }] };
            return snapshot;
          }
          case "discard_macro_wizard": return null;
          default: return snapshot;
        }
      }
    } });
  }, { empty: emptySnapshot, mode, guard, initial });
  await page.goto("/");
}

async function calls(page: Page, name: string)
{
  return page.evaluate(command => (window as unknown as { __symbolCalls: Call[] })
    .__symbolCalls.filter(c => c.command === command).map(c => c.args), name);
}

const dialog = (page: Page) => page.getByRole("dialog", { name: "Edit Symbol" });
const pins = (page: Page, edge: "Top" | "Right" | "Bottom" | "Left") => dialog(page).getByLabel(`${edge} pins`, { exact: true });
const apply = (page: Page) => dialog(page).getByRole("button", { name: "Apply", exact: true });
const cancel = (page: Page) => dialog(page).getByRole("button", { name: "Cancel", exact: true });
const previewFigure = (page: Page) => dialog(page).getByRole("figure", { name: "Block symbol preview" });
const component = (page: Page, id = 1) => page.locator(`[data-part-id="${id}"]`);
const contextItem = (page: Page) => page.getByRole("menu", { name: "Schematic component actions" }).getByRole("menuitem", { name: "Symbol…" });

async function editMenuItem(page: Page)
{
  await page.getByRole("menuitem", { name: "Edit", exact: true }).click();
  return page.locator('[data-command-id="mnEditSymbol"]');
}

async function openEditor(page: Page, mode: Mode = "normal")
{
  await open(page, mode);
  await (await editMenuItem(page)).click();
  await expect(dialog(page)).toBeVisible();
}

test("Edit > Symbol… has no shortcut and opens the selected block directly on the symbol step", async ({ page }) =>
{
  await open(page);
  const item = await editMenuItem(page);
  await expect(item).toBeEnabled();
  await expect(item).not.toContainText("Ctrl");
  await item.click();
  await expect(dialog(page)).toBeVisible();
  expect(await calls(page, "begin_symbol_edit")).toStrictEqual([{ owner: "a:[]", id: 1 }]);
  await expect(dialog(page).getByLabel("Block name")).toHaveValue("Flip Flop");
  await expect(pins(page, "Top")).toHaveValue("Vcc");
  await expect(pins(page, "Right")).toHaveValue("Q\n~Q~");
  await expect(pins(page, "Bottom")).toHaveValue("GND");
  await expect(pins(page, "Left")).toHaveValue("D\nCLK");
  await expect.poll(() => calls(page, "preview_block")).toStrictEqual([{ token: "symbol-1", spec: initial }]);
  await expect(previewFigure(page)).toContainText("6 pins");
  await expect(apply(page)).toBeEnabled();
  for (const name of ["Skip Wizard", "Back", "OK", "Place"])
  {
    await expect(dialog(page).getByRole("button", { name, exact: true })).toHaveCount(0);
  }
  expect(await calls(page, "begin_block_wizard")).toHaveLength(0);
});

test("the component context menu opens the symbol editor for the selected block", async ({ page }) =>
{
  await open(page, "macro-editor");
  await component(page).click({ button: "right" });
  await expect(contextItem(page)).toBeEnabled();
  await contextItem(page).click();
  await expect(dialog(page)).toBeVisible();
  expect(await calls(page, "begin_symbol_edit")).toStrictEqual([{ owner: "a:[]", id: 1 }]);
  await expect(dialog(page).getByLabel("Block name")).toHaveValue("Flip Flop");
});

test("Apply commits a rename and pin edit, updates the document and closes without a pending placement", async ({ page }) =>
{
  await openEditor(page);
  await expect(apply(page)).toBeEnabled();
  await dialog(page).getByLabel("Block name").fill("  Counter ");
  await pins(page, "Right").fill("Q, ~Q~, EN");
  const edited: BlockSpec = { ...initial, name: "Counter", right: "Q\n~Q~\nEN" };
  await expect.poll(async () => (await calls(page, "preview_block")).at(-1)).toStrictEqual({ token: "symbol-1", spec: edited });
  await expect(previewFigure(page)).toContainText("7 pins");
  await expect(apply(page)).toBeEnabled();
  await apply(page).click();

  await expect(dialog(page)).toHaveCount(0);
  expect(await calls(page, "commit_symbol_edit")).toStrictEqual([{ token: "symbol-1", spec: edited }]);
  await expect(component(page).locator(".part-value")).toHaveText("Counter");
  await expect(component(page).locator(".pin")).toHaveCount(7);
  await expect(component(page)).toHaveClass(/selected/);
  await expect(page.locator(".pending-macro")).toHaveCount(0);
  expect(await calls(page, "discard_macro_wizard")).toHaveLength(0);
  expect(await calls(page, "stage_block")).toHaveLength(0);
  expect(await calls(page, "place_new_macro")).toHaveLength(0);
});

test("invalid changes disable Apply without asking the host until they are fixed", async ({ page }) =>
{
  await page.clock.install();
  await openEditor(page);
  await expect.poll(async () => (await calls(page, "preview_block")).length).toBe(1);
  const name = dialog(page).getByLabel("Block name");
  await name.fill("   ");
  await expect(dialog(page)).toContainText("Enter a block name.");
  await expect(name).toHaveAttribute("aria-invalid", "true");
  await expect(apply(page)).toBeDisabled();
  await page.clock.fastForward(1000);

  await pins(page, "Bottom").fill("GND, vcc");
  await name.fill("Flip Flop");
  await expect(pins(page, "Bottom")).toHaveAttribute("aria-invalid", "true");
  await expect(previewFigure(page)).toContainText("Fix the problems to update the preview.");
  await expect(apply(page)).toBeDisabled();
  await page.clock.fastForward(1000);

  // Clearing Top resolves the duplicate. Keep the name invalid until the
  // last pin is gone so no intermediate layout qualifies for a preview.
  await name.fill("");
  for (const edge of ["Top", "Right", "Bottom", "Left"] as const)
  {
    await pins(page, edge).fill("");
    await page.clock.fastForward(1000);
  }
  await name.fill("Flip Flop");
  await expect(previewFigure(page)).toContainText("Add pin names to an edge");
  await expect(apply(page)).toBeDisabled();
  await page.clock.fastForward(1000);
  expect(await calls(page, "preview_block")).toHaveLength(1);

  await pins(page, "Left").fill("IN");
  const fixed: BlockSpec = { name: "Flip Flop", top: "", right: "", bottom: "", left: "IN" };
  await expect.poll(async () => (await calls(page, "preview_block")).at(-1)).toStrictEqual({ token: "symbol-1", spec: fixed });
  await expect(apply(page)).toBeEnabled();
  expect(await calls(page, "commit_symbol_edit")).toHaveLength(0);
});

test("Cancel and Escape discard the edit token without committing", async ({ page }) =>
{
  await openEditor(page);
  await dialog(page).getByLabel("Block name").fill("Counter");
  await cancel(page).click();
  await expect(dialog(page)).toHaveCount(0);
  await expect.poll(() => calls(page, "discard_macro_wizard")).toStrictEqual([{ token: "symbol-1" }]);
  await expect(component(page).locator(".part-value")).toHaveText("Flip Flop");

  await (await editMenuItem(page)).click();
  await expect(dialog(page)).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toHaveCount(0);
  await expect.poll(async () => (await calls(page, "discard_macro_wizard")).length).toBe(2);
  expect(await calls(page, "begin_symbol_edit")).toHaveLength(2);
  expect(await calls(page, "commit_symbol_edit")).toHaveLength(0);
});

test("a host error on preview keeps the dialog and the edits with Apply disabled", async ({ page }) =>
{
  await openEditor(page, "preview-error");
  await expect(dialog(page).getByRole("alert")).toContainText("rejected the pin list");
  await pins(page, "Top").fill("Vcc, VEE");
  await expect.poll(async () => (await calls(page, "preview_block")).at(-1))
    .toStrictEqual({ token: "symbol-1", spec: { ...initial, top: "Vcc\nVEE" } });
  await expect(dialog(page).getByRole("alert")).toContainText("rejected the pin list");
  await expect(pins(page, "Top")).toHaveValue("Vcc, VEE");
  await expect(apply(page)).toBeDisabled();
  expect(await calls(page, "commit_symbol_edit")).toHaveLength(0);
  expect(await calls(page, "discard_macro_wizard")).toHaveLength(0);
});

test("a host error on commit keeps the dialog, the edits and the token", async ({ page }) =>
{
  await openEditor(page, "commit-error");
  await dialog(page).getByLabel("Block name").fill("Counter");
  const edited: BlockSpec = { ...initial, name: "Counter" };
  await expect.poll(async () => (await calls(page, "preview_block")).at(-1)).toStrictEqual({ token: "symbol-1", spec: edited });
  await expect(apply(page)).toBeEnabled();
  await apply(page).click();
  await expect(dialog(page).getByRole("alert")).toContainText("could not be saved");
  await expect(dialog(page)).toBeVisible();
  await expect(dialog(page).getByLabel("Block name")).toHaveValue("Counter");
  await expect(apply(page)).toBeEnabled();
  await expect(component(page).locator(".part-value")).toHaveText("Flip Flop");
  expect(await calls(page, "commit_symbol_edit")).toStrictEqual([{ token: "symbol-1", spec: edited }]);
  expect(await calls(page, "discard_macro_wizard")).toHaveLength(0);

  await cancel(page).click();
  await expect(dialog(page)).toHaveCount(0);
  await expect.poll(() => calls(page, "discard_macro_wizard")).toStrictEqual([{ token: "symbol-1" }]);
});

test("a host error when starting shows the error without opening the dialog", async ({ page }) =>
{
  await open(page, "begin-error");
  await (await editMenuItem(page)).click();
  await expect(page.getByRole("alert")).toContainText("no longer editable");
  await expect(dialog(page)).toHaveCount(0);
  expect(await calls(page, "preview_block")).toHaveLength(0);
  expect(await calls(page, "discard_macro_wizard")).toHaveLength(0);
});

for (const guard of ["native", "inspect", "no-owner", "unselected", "multiple", "not-macro", "locked", "hidden", "unavailable", "unsupported"] as const)
{
  test(`Edit > Symbol… is disabled for an unsupported selection (${guard})`, async ({ page }) =>
  {
    await open(page, "normal", guard);
    await expect(await editMenuItem(page)).toBeDisabled();
    await page.keyboard.press("Escape");
    await expect(dialog(page)).toHaveCount(0);
    expect(await calls(page, "begin_symbol_edit")).toHaveLength(0);
  });
}

for (const guard of ["locked", "not-macro", "unavailable", "unsupported"] as const)
{
  test(`the context menu Symbol… is disabled for a selected component that cannot be edited (${guard})`, async ({ page }) =>
  {
    await open(page, "normal", guard);
    await component(page).click({ button: "right" });
    await expect(contextItem(page)).toBeDisabled();
    expect(await calls(page, "begin_symbol_edit")).toHaveLength(0);
  });
}
