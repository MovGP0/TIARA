import { expect, test, type Page } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

async function open(page: Page, emptySheet = false)
{
  await mockTauri(page, ({ empty, emptySheet }) =>
  {
    const original = { id: "original", name: "Original", modified: true };
    const imported = { id: "imported", name: "Divider", modified: true };
    const state = {
      ...empty, format: "tsm", access: "edit", documentId: original.id, name: original.name, modified: true,
      interactiveOwner: "original:[]", pictureSource: emptySheet ? undefined : "0123456789abcdef",
      documents: [original], selected: emptySheet ? [] : [1],
      wires: emptySheet ? [] : [{ id: 1, kind: "Wire", from: { x: 1, y: 1 }, to: { x: 5, y: 1 } }],
    };
    const requests: unknown[] = [];
    Object.assign(window, { isTauri: true, __xml: requests,
      __TAURI_INTERNALS__: { invoke: async (command: string, args: unknown) =>
      {
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "analysis_status") { return { sources: [], result: null, canRepeat: false, helpAvailable: false }; }
        if (command === "import_schematic_xml" || command === "export_schematic_xml")
        {
          requests.push({ command, args });
          if (requests.length === 1) { return null; }
          if (requests.length === 2) { throw new Error(command === "import_schematic_xml" ?
            "invalid.xml: Unsupported schematic XML element <unknown>." : "XML export cannot preserve buses or wire identifiers"); }
          if (command === "export_schematic_xml") { return "D:/Circuits/Divider.xml"; }
          return { ...state, name: imported.name, documentId: imported.id, documents: [original, imported], selected: [],
            interactiveOwner: "imported:[]", pictureSource: "fedcba9876543210" };
        }
        return structuredClone(state);
      } } });
  }, { empty: emptySnapshot, emptySheet });
  await page.goto("/");
  await expect(page.getByRole("tab", { name: /Original/ })).toHaveAttribute("aria-selected", "true");
}

async function entry(page: Page, operation: "Import" | "Export")
{
  await page.getByRole("menuitem", { name: "File", exact: true }).click();
  await page.getByRole("menu", { name: "File", exact: true }).locator(`[data-command-id="${operation}"]`).click();
  const item = page.getByRole("menu", { name: operation, exact: true }).locator(`[data-command-id="${operation}XML"]`);
  await expect(item.locator(".menu-caption")).toHaveText("XML...");
  return item;
}

for (const operation of ["Import", "Export"] as const)
{
  test(`XML ${operation} keeps the original tab on cancel and failure and permits a retry`, async ({ page }) =>
  {
    await open(page);
    const importing = operation === "Import";
    const requests = () => page.evaluate(() => (window as unknown as { __xml: unknown[] }).__xml);
    const request = importing ? { command: "import_schematic_xml", args: { owner: "original:[]" } } :
      { command: "export_schematic_xml", args: { source: "0123456789abcdef" } };
    const tabs = page.getByRole("tablist", { name: "Open circuits" });
    await (await entry(page, operation)).click();
    await expect.poll(requests).toEqual([request]);
    await expect(page.getByRole("alert")).toHaveCount(0);
    await expect(tabs.getByRole("tab")).toHaveCount(1);
    await (await entry(page, operation)).click();
    await expect(page.getByRole("alert")).toContainText(importing ? "invalid.xml" : "buses");
    await expect(page.locator('[data-wire-id="1"]')).toHaveClass(/selected/);
    await expect(tabs.getByRole("tab")).toHaveCount(1);
    await (await entry(page, operation)).click();
    await expect.poll(requests).toEqual([request, request, request]);
    await expect(page.getByRole("alert")).toHaveCount(0);
    await expect(tabs.getByRole("tab", { name: /Original/ })).toHaveAttribute("aria-selected", String(!importing));
    if (importing)
    {
      await expect(tabs.getByRole("tab", { name: /Divider/ })).toHaveAttribute("aria-selected", "true");
      await expect(tabs.getByRole("tab")).toHaveCount(2);
    }
    else
    {
      await expect(page.getByRole("tabpanel", { name: "Output" })).toContainText("D:/Circuits/Divider.xml");
      await expect(page.locator('[data-wire-id="1"]')).toHaveClass(/selected/);
    }
  });
}

test("an empty sheet allows XML import and disables XML export", async ({ page }) =>
{
  await open(page, true);
  await expect(await entry(page, "Export")).toBeDisabled();
  await page.keyboard.press("Escape");
  await page.keyboard.press("Escape");
  await expect(await entry(page, "Import")).toBeEnabled();
});

async function review(page: Page, outcome: "apply" | "stale" | "wrong tab" = "apply")
{
  await mockTauri(page, ({ empty, outcome }) =>
  {
    const changes = [
      { id: "Text_A37", before: "Voltage divider", after: "Spannungsteiler" },
      { id: "Text_B19", before: "Measure the voltage across R2.\nUse the lower terminal as ground.",
        after: "Messen Sie die Spannung an R2.\nDer untere Anschluss ist Masse." },
    ];
    if (outcome === "stale") { changes[0].after = "<img src=x onerror=alert(1)>"; }
    const tab = { name: "Divider.tsc", id: "divider", modified: false };
    const sheet = (modified: boolean) => ({
      ...empty, name: tab.name, documentId: tab.id, documents: [{ ...tab, modified }], modified, canUndo: modified,
      format: "tsc", access: "edit", interactiveOwner: "divider:[]", pictureSource: "a1b2c3",
      notes: changes.map(({ before, after }, i) => ({
        id: i + 1, kind: "Text", at: { x: 8, y: 8 + i * 6 }, text: modified ? after : before,
      })),
    });
    const requests: unknown[] = [];
    Object.assign(window, { isTauri: true, __xml: requests,
      __TAURI_INTERNALS__: { invoke: async (command: string, args: { apply?: boolean; edit?: { type: string } } = {}) =>
      {
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "analysis_status") { return { sources: [], result: null, canRepeat: false, helpAvailable: false }; }
        if (command === "import_schematic_xml")
        {
          return { translation: { token: "check-17", filename: "Divider.de.xml", changes } };
        }
        if (command === "finish_xml_translation")
        {
          requests.push(args);
          if (!args.apply) { return null; }
          if (outcome === "stale") { throw new Error("The note changed. Import the translation again."); }
          if (outcome === "wrong tab") { return { ...sheet(true), interactiveOwner: "other:[]" }; }
          return sheet(true);
        }
        if (command === "edit" && args.edit?.type === "undo") { requests.push(args); }
        return sheet(false);
      } } });
  }, { empty: emptySnapshot, outcome });
  await page.goto("/");
  await expect(page.getByRole("tab", { name: /Divider.tsc/ })).toHaveAttribute("aria-selected", "true");
  await (await entry(page, "Import")).click();
  const dialog = page.getByRole("dialog", { name: "Review XML translation" });
  await expect(dialog).toBeVisible();
  return dialog;
}

test("XML translation compares exact text IDs, discards on Escape and applies in one undoable edit", async ({ page }) =>
{
  const dialog = await review(page);
  const requests = () => page.evaluate(() => (window as unknown as { __xml: unknown[] }).__xml);
  const note = page.locator('[data-note-id="1"]');
  const changes = dialog.getByRole("listitem");
  await expect(changes).toHaveCount(2);
  await expect(changes.nth(0)).toContainText("Text_A37");
  await expect(changes.nth(0)).toContainText("Voltage divider");
  await expect(changes.nth(0)).toContainText("Spannungsteiler");
  await expect(changes.nth(1)).toContainText("Text_B19");
  await expect(changes.nth(1)).toContainText("Der untere Anschluss ist Masse.");
  await expect(dialog.getByRole("list", { name: "Note changes" })).toBeFocused();
  await expect(note).toContainText("Voltage divider");
  expect(await requests()).toEqual([]);
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(note).toContainText("Voltage divider");
  expect(await requests()).toEqual([{ token: "check-17", apply: false }]);
  await (await entry(page, "Import")).click();
  await dialog.getByRole("button", { name: "Apply translation" }).click();
  await expect(dialog).toHaveCount(0);
  await expect(note).toContainText("Spannungsteiler");
  await expect(page.locator('[data-note-id="2"]')).toContainText("Messen Sie die Spannung");
  const tabs = page.getByRole("tablist", { name: "Open circuits" });
  await expect(tabs.getByRole("tab")).toHaveCount(1);
  await expect(tabs.getByLabel("Unsaved changes")).toBeVisible();
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await expect(note).toContainText("Voltage divider");
  await expect(page.locator('[data-note-id="2"]')).toContainText("Measure the voltage");
  await expect(tabs.getByLabel("Unsaved changes")).toHaveCount(0);
  expect(await requests()).toEqual([{ token: "check-17", apply: false }, { token: "check-17", apply: true },
    { edit: { type: "undo" } }]);
});

for (const outcome of ["stale", "wrong tab"] as const)
{
  test(`XML translation rejects a ${outcome} reply without replacing the open sheet`, async ({ page }) =>
  {
    const dialog = await review(page, outcome);
    if (outcome === "stale")
    {
      await expect(dialog).toContainText("<img src=x onerror=alert(1)>");
      await expect(dialog.locator("img")).toHaveCount(0);
    }
    await page.setViewportSize({ width: 390, height: 640 });
    expect(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
    await dialog.getByRole("button", { name: "Apply translation" }).click();
    await expect(dialog).toHaveCount(0);
    await expect(page.getByRole("alert")).toContainText("Import the translation again.");
    await expect(page.locator('[data-note-id="1"]')).toContainText("Voltage divider");
    await expect(page.getByRole("tab", { name: /Divider.tsc/ })).toHaveAttribute("aria-selected", "true");
    await expect(page.getByRole("button", { name: "Undo", exact: true })).toBeDisabled();
  });
}
