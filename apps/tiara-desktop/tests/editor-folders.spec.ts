import { expect, test, type Page } from "@playwright/test";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

async function start(page: Page)
{
  await mockTauri(page, ({ snapshot, analysis }) => {
    const calls: unknown[] = [];
    Object.assign(window, { isTauri: true, folderCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) => {
        if (command === "analysis_status") { return analysis; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "schematic_editor_options") {
          return { acBaseFunction: "sine", autosaveMinutes: 5, autosaveHistory: 5, renumberOnPaste: false, savePictureAsGif: false };
        }
        if (command === "set_schematic_editor_options") { calls.push(args); }
        if (command === "editor_folders") {
          return { settings: "/home/Δ", privateCatalog: "/home/Δ/Catalog", sharedCatalog: "", temporary: "/tmp" };
        }
        if (command === "editor_folder_action") {
          calls.push(args.request);
          if (Reflect.get(window, "fail")) { throw new Error("Folder unavailable"); }
          return;
        }
        return snapshot;
      },
    } });
  }, { snapshot: emptySnapshot, analysis: emptyAnalysis });
  await page.goto("/");
  await page.getByRole("application", { name: "Schematic sheet" }).press("Control+,");
  const options = page.getByRole("dialog", { name: "Editor Options" });
  const trigger = options.getByRole("button", { name: "Environment variables…" });
  const dialog = page.getByRole("dialog", { name: "Environment Variables" });
  const calls = () => page.evaluate(() => Reflect.get(window, "folderCalls"));
  return { options, trigger, dialog, calls };
}

test("folder snapshot preserves staged settings and Cancel discards them", async ({ page }) => {
  const { options, trigger, dialog, calls } = await start(page);
  const rename = options.getByRole("checkbox", { name: "Renumber Components on Paste" });
  await rename.check();
  const search = options.getByRole("searchbox");
  await search.fill("shared catalog");
  await search.press("Enter");
  await expect(trigger).toBeFocused();
  await trigger.press("Enter");
  await expect(dialog.getByRole("rowheader")).toHaveText([
    "Settings folder", "Private catalog folder", "Shared catalog folder", "Temporary folder",
  ]);
  await expect(dialog.locator("[data-folder]")).toHaveText(["/home/Δ", "/home/Δ/Catalog", "", "/tmp"]);
  await expect(dialog.getByRole("textbox")).toHaveCount(0);
  await expect(dialog.getByRole("button", { name: "Copy shared catalog folder path" })).toBeDisabled();
  await expect(dialog.getByRole("button", { name: "Open shared catalog folder" })).toBeDisabled();
  await dialog.locator('[data-folder="sharedCatalog"]').dblclick();
  await page.keyboard.press("Escape");
  await expect(trigger).toBeFocused();
  await expect(search).toHaveValue("shared catalog");
  await search.fill("");
  await expect(rename).toBeChecked();
  await options.getByRole("button", { name: "Cancel" }).click();
  expect(await calls()).toEqual([]);
});

test("copy, open and errors stay scoped to the selected folder", async ({ page }) => {
  const { trigger, dialog, calls } = await start(page);
  await trigger.click();
  const privatePath = dialog.getByText("/home/Δ/Catalog", { exact: true });
  await privatePath.click({ button: "right" });
  const copy = dialog.getByRole("menuitem", { name: "Copy as text" });
  await expect(copy).toBeFocused();
  await copy.press("Escape");
  await expect(privatePath).toBeFocused();
  await privatePath.click({ button: "right" });
  await copy.click();
  await expect(dialog.getByText("Path copied")).toBeVisible();
  await dialog.getByText("/tmp").dblclick();
  await dialog.getByText("/home/Δ", { exact: true }).press("Control+c");
  await page.evaluate(() => Reflect.set(window, "fail", true));
  await dialog.getByRole("button", { name: "Open settings folder" }).click();
  await expect(dialog.getByRole("alert")).toContainText("Folder unavailable");
  await dialog.getByRole("button", { name: "Close", exact: true }).click();
  await expect(trigger).toBeFocused();
  expect(await calls()).toEqual([
    { folder: "privateCatalog", action: "copy" }, { folder: "temporary", action: "open" },
    { folder: "settings", action: "copy" }, { folder: "settings", action: "open" },
  ]);
});
