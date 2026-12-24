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
