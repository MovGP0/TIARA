import { expect, test, type Page } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

async function openSheet(page: Page, content: "wire" | "note" | "empty")
{
  await mockTauri(page, ({ empty, content }) =>
  {
    const state = {
      ...empty, access: "edit", format: "tsm", name: "Divider.tsm", documentId: "export", interactiveOwner: "export:[]",
      modified: true, pictureSource: content === "empty" ? undefined : "fedcba9876543210",
      selected: content === "wire" ? [1] : [],
      wires: content === "wire" ? [{ id: 1, kind: "Wire", from: { x: 1, y: 1 }, to: { x: 5, y: 1 } }] : [],
      notes: content === "empty" ? [] : [{ id: 2, kind: "Text", at: { x: 3, y: 5 }, text: "Check gain" }],
    };
    const requests: unknown[] = [];
    Object.assign(window, { isTauri: true, __altiumRequests: requests,
      __TAURI_INTERNALS__: { invoke: async (command: string, args: unknown) =>
      {
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "analysis_status") { return { sources: [], result: null, canRepeat: false, helpAvailable: false }; }
        if (command === "export_altium_schematic")
        {
          requests.push(args);
          if (requests.length === 1) { return null; }
          if (requests.length === 2) { throw new Error("SchDoc needs split wires at intermediate connections"); }
          return "D:/Circuits/Divider.SchDoc";
        }
        return structuredClone(state);
      } } });
  }, { empty: emptySnapshot, content });
  await page.goto("/");
}

async function menuItem(page: Page)
{
  await page.getByRole("menuitem", { name: "File", exact: true }).click();
  await page.getByRole("menu", { name: "File", exact: true }).locator('[data-command-id="Export"]').click();
  const item = page.getByRole("menu", { name: "Export", exact: true }).locator('[data-command-id="ExportAltiumSchematic"]');
  await expect(item.locator(".menu-caption")).toHaveText("Altium schematic...");
  return item;
}

function requests(page: Page)
{
  return page.evaluate(() => (window as unknown as { __altiumRequests: unknown[] }).__altiumRequests);
}

test("Altium export sends only the active drawing identity and reports omissions after a successful retry", async ({ page }) =>
{
  await openSheet(page, "wire");
  await expect(page.locator('[data-wire-id="1"]')).toHaveClass(/selected/);
  const request = { source: "fedcba9876543210" };
  await (await menuItem(page)).click();
  await expect.poll(() => requests(page)).toEqual([request]);
  await expect(page.getByRole("alert")).toHaveCount(0);
  await expect(page.getByText(/Exported Altium schematic/)).toHaveCount(0);
  await (await menuItem(page)).click();
  await expect(page.getByRole("alert")).toContainText("split wires");
  await (await menuItem(page)).click();
  await expect(page.getByRole("alert")).toHaveCount(0);
  await expect(page.getByText(/Divider\.SchDoc/)).toContainText("Graphics and simulation settings are omitted");
  expect(await requests(page)).toEqual([request, request, request]);
  await expect(page.locator('[data-wire-id="1"]')).toHaveClass(/selected/);
});

for (const content of ["empty", "note"] as const)
{
  test(`Altium export is disabled without electrical content (${content})`, async ({ page }) =>
  {
    await openSheet(page, content);
    await expect(await menuItem(page)).toBeDisabled();
    expect(await requests(page)).toEqual([]);
  });
}
