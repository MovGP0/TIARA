import { expect, test, type Locator, type Page } from "@playwright/test";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

async function open(page: Page, zoom: boolean)
{
  await mockTauri(page, ({ snapshot, analysis, zoom }) =>
  {
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { options: unknown }) =>
      {
        if (command === "analysis_status") { return analysis; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "schematic_editor_options")
        {
          return JSON.parse(sessionStorage.getItem("test-options") ?? "null") ?? {
            acBaseFunction: "sine", autosaveMinutes: 5, autosaveHistory: 5, renumberOnPaste: false,
            savePictureAsGif: false, mouseWheelZooming: zoom,
          };
        }
        if (command === "set_schematic_editor_options")
        {
          if (Reflect.get(window, "rejectSettings")) { throw new Error("Cannot save preferences"); }
          sessionStorage.setItem("test-options", JSON.stringify(args.options));
          return;
        }
        return snapshot;
      },
    } });
  }, { snapshot: { ...emptySnapshot, documentId: "wheel", interactiveOwner: "wheel:[]" }, analysis: emptyAnalysis, zoom });
  await page.goto("/");
  const sheet = page.getByRole("application", { name: "Schematic sheet" });
  await expect(sheet).toBeVisible();
  return sheet;
}

async function camera(sheet: Locator)
{
  return sheet.evaluate(node => ({ x: Number(node.getAttribute("data-camera-x")),
    y: Number(node.getAttribute("data-camera-y")), scale: Number(node.getAttribute("data-zoom")) }));
}

async function wheel(sheet: Locator, event: Pick<WheelEventInit, "deltaX" | "deltaY" | "deltaMode" | "shiftKey" | "ctrlKey">)
{
  await sheet.evaluate((node, init) => {
    const rect = node.getBoundingClientRect();
    node.dispatchEvent(new WheelEvent("wheel", { bubbles: true, cancelable: true,
      clientX: rect.left + 180, clientY: rect.top + 144, ...init }));
  }, event);
}

async function checkZoom(sheet: Locator, ctrlKey: boolean)
{
  const before = await camera(sheet);
  await wheel(sheet, { deltaY: -120, ctrlKey });
  await expect.poll(async () => (await camera(sheet)).scale).toBeGreaterThan(before.scale);
  const after = await camera(sheet);
  expect((180 - after.x) / after.scale).toBeCloseTo((180 - before.x) / before.scale, 1);
  expect((144 - after.y) / after.scale).toBeCloseTo((144 - before.y) / before.scale, 1);
}

test("search, save and reload scroll mode, with pointer-anchored zoom in both modes", async ({ page }) =>
{
  const sheet = await open(page, true);
  await checkZoom(sheet, false);
  await sheet.press("Control+,");
  const dialog = page.getByRole("dialog", { name: "Editor Options" });
  await dialog.getByRole("searchbox").fill("wheel scroll");
  await expect(dialog.getByRole("radio", { name: "Zoom" })).toBeChecked();
  await dialog.getByRole("radio", { name: "Scroll" }).check();
  await dialog.getByRole("button", { name: "OK" }).click();
  await expect(dialog).toBeHidden();
  const before = await camera(sheet);
  await wheel(sheet, { deltaY: 72, deltaX: -12 });
  await expect.poll(() => camera(sheet)).toEqual({ x: before.x + 12, y: before.y - 72, scale: before.scale });
  await checkZoom(sheet, true);
  await page.evaluate(() => localStorage.clear());
  await page.reload();
  await expect(sheet).toBeVisible();
  await sheet.press("Control+,");
  await expect(dialog.getByRole("radio", { name: "Scroll" })).toBeChecked();
  await dialog.getByRole("button", { name: "Cancel" }).click();
  const start = await camera(sheet);
  await wheel(sheet, { deltaY: 3, deltaMode: 1, shiftKey: true });
  await expect.poll(() => camera(sheet)).toEqual({ ...start, x: start.x - 48 });
  const height = await sheet.evaluate(node => node.getBoundingClientRect().height);
  await wheel(sheet, { deltaY: -1, deltaMode: 2 });
  await expect.poll(() => camera(sheet)).toEqual({ ...start, x: start.x - 48, y: start.y + height });
});

test("failed saves and cancellation preserve scroll, Apply enables zoom immediately", async ({ page }) =>
{
  const sheet = await open(page, false);
  const start = await camera(sheet);
  const dialog = page.getByRole("dialog", { name: "Editor Options" });
  for (const fail of [true, false])
  {
    await sheet.press("Control+,");
    await dialog.getByRole("radio", { name: "Zoom" }).check();
    await page.evaluate(fail => Reflect.set(window, "rejectSettings", fail), fail);
    await dialog.getByRole("button", { name: "Apply" }).click();
    await expect(fail ? dialog.getByText("Cannot save preferences") : dialog.getByRole("status")).toBeVisible();
    await dialog.getByRole("button", { name: "Cancel" }).click();
    await expect(dialog).toBeHidden();
    if (fail)
    {
      await sheet.hover({ position: { x: 180, y: 144 } });
      await page.mouse.wheel(0, 60);
      await expect.poll(() => camera(sheet)).toEqual({ ...start, y: start.y - 60 });
      await expect(page.locator(".coordinates")).toHaveText("X 11 Y 13");
    }
  }
  await checkZoom(sheet, false);
});
