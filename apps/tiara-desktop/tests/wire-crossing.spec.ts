import { expect, test } from "@playwright/test";
import { GRID } from "../src/geometry";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

test("native Hide/Reconnect uses the clicked crossing and updates the junction dot", async ({ page }) =>
{
  await mockTauri(page, (empty) =>
  {
    const crossing = { x: 16, y: 12 };
    const separate = [
      { id: 1, kind: "Wire", from: { x: 8, y: 12 }, to: { x: 24, y: 12 } },
      { id: 2, kind: "Wire", from: { x: 16, y: 6 }, to: { x: 16, y: 18 } },
    ];
    const joined = separate.flatMap((wire) => [
      { ...wire, to: crossing }, { ...wire, id: wire.id + 2, from: crossing },
    ]);
    let active = false;
    let canUndo = false;
    let canRedo = false;
    const edits: unknown[] = [];
    Object.assign(window, { isTauri: true, crossingEdits: edits, __TAURI_INTERNALS__: {
      invoke: async (command: string, args?: { edit?: { type: string; at?: typeof crossing } }) =>
      {
        if (command === "analysis_status") { return { sources: [], result: null, canRepeat: false }; }
        if (command === "library_snapshot") { return { installed: false, categories: [], groups: [] }; }
        const edit = args?.edit;
        if (command === "edit" && edit?.type === "toggleWireCrossing")
        {
          edits.push(edit);
          if (edit.at?.x === crossing.x && edit.at.y === crossing.y)
          {
            active = !active; canUndo = true; canRedo = false;
          }
        }
        if (command === "edit" && edit?.type === "undo") { active = !active; canUndo = false; canRedo = true; }
        if (command === "edit" && edit?.type === "redo") { active = !active; canUndo = true; canRedo = false; }
        return { ...empty, format: "tsc", documentId: "crossing", interactiveOwner: "crossing", name: "Crossing.TSC",
          wires: active ? joined : separate, canUndo, canRedo };
      },
    } });
  }, emptySnapshot);

  await page.goto("/");
  const tool = page.getByRole("button", { name: "Hide/Reconnect", exact: true });
  const dots = page.locator(".wire-junction");
  await expect(tool).toBeEnabled();
  await expect(dots).toHaveCount(0);
  const crossing = await page.getByTestId("world").evaluate((element, grid) =>
  {
    const point = new DOMPoint(16 * grid, 12 * grid).matrixTransform((element as SVGGraphicsElement).getScreenCTM()!);
    return { x: point.x, y: point.y };
  }, GRID);

  await page.getByRole("menuitem", { name: "Edit", exact: true }).click();
  await page.locator('[data-command-id="mnHideReconnect"]').click();
  await expect(tool).toHaveAttribute("aria-pressed", "true");
  await page.mouse.click(crossing.x, crossing.y);
  await expect(dots).toHaveCount(1);
  await expect(dots).toHaveAttribute("cx", String(16 * GRID));
  await page.keyboard.press("Escape");
  await expect(tool).toHaveAttribute("aria-pressed", "false");

  await tool.click();
  await page.mouse.click(crossing.x, crossing.y);
  await expect(dots).toHaveCount(0);
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await expect(dots).toHaveCount(1);
  await page.getByRole("button", { name: "Redo", exact: true }).click();
  await expect(dots).toHaveCount(0);
  expect(await page.evaluate(() => (window as unknown as { crossingEdits: unknown[] }).crossingEdits)).toEqual([
    { type: "toggleWireCrossing", at: { x: 16, y: 12 } },
    { type: "toggleWireCrossing", at: { x: 16, y: 12 } },
  ]);
});
