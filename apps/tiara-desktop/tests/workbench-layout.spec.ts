import { expect, test } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import { WORKBENCH_LAYOUT_KEY } from "../src/workbenchLayout";
import { mockTauri } from "./fixtures/tauri";

test.beforeEach(async ({ page }) =>
{
  await mockTauri(page, (empty) =>
  {
    const tabs = [{ id: "first", name: "First circuit", modified: false }, { id: "second", name: "Second circuit", modified: false }];
    let active = tabs[0];
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      switch (command)
      {
        case "activate_document": active = tabs.find((tab) => tab.id === args.id) ?? active; break;
        case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
        case "analysis_status": return { sources: [], canRepeat: false, result: null, helpAvailable: false };
      }
      return { ...empty, name: active.name, documentId: active.id, documents: tabs };
    } } });
  }, emptySnapshot);
  await page.goto("/");
});

test("panel and toolbar choices survive circuit switches and a workbench reload", async ({ page }) =>
{
  const left = page.getByRole("separator", { name: "Resize left panel" });
  const right = page.getByRole("separator", { name: "Resize right panel" });
  const bottom = page.getByRole("separator", { name: "Resize bottom panel" });
  const properties = page.getByRole("button", { name: "Properties", exact: true });
  const results = page.getByRole("button", { name: "Results panel", exact: true });
  const toolbar = page.getByRole("toolbar", { name: "Editor toolbar" });

  await left.press("ArrowRight");
  await right.press("ArrowLeft");
  await bottom.press("ArrowUp");
  await properties.click();
  await results.click();
  await page.getByRole("menuitem", { name: "View", exact: true }).click();
  await page.locator('[data-command-id="view-appearance"]').click();
  await page.locator('[data-command-id="mnToolBar"]').click();
  const second = page.getByRole("tab", { name: "Second circuit" });
  await second.click();
  await expect(second).toHaveAttribute("aria-selected", "true");
  await expect(left).toHaveAttribute("aria-valuenow", "234");
  await expect(right).toHaveCount(0);
  await expect(bottom).toHaveCount(0);
  await expect(toolbar).toHaveCount(0);

  await page.reload();
  await expect(left).toHaveAttribute("aria-valuenow", "234");
  await expect(properties).toHaveAttribute("aria-pressed", "false");
  await expect(results).toHaveAttribute("aria-pressed", "false");
  await expect(toolbar).toHaveCount(0);
  await properties.click();
  await results.click();
  await expect(right).toHaveAttribute("aria-valuenow", "226");
  await expect(bottom).toHaveAttribute("aria-valuenow", "180");
});

test("invalid saved settings fall back to usable panel sizes and visibility", async ({ page }) =>
{
  await page.evaluate((key) => window.localStorage.setItem(key, JSON.stringify({
    library: "hidden", properties: false, sizes: { left: "large", right: 900, bottom: 1 },
  })), WORKBENCH_LAYOUT_KEY);
  await page.reload();
  await expect(page.getByRole("separator", { name: "Resize left panel" })).toHaveAttribute("aria-valuenow", "224");
  await expect(page.getByRole("separator", { name: "Resize bottom panel" })).toHaveAttribute("aria-valuenow", "100");
  const properties = page.getByRole("button", { name: "Properties", exact: true });
  await expect(properties).toHaveAttribute("aria-pressed", "false");
  await properties.click();
  await expect(page.getByRole("separator", { name: "Resize right panel" })).toHaveAttribute("aria-valuenow", "360");
});
