import { expect, test } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

test("the editor lock keeps floating tools in front without locking document edits", async ({ page }) =>
{
  await mockTauri(page, (snapshot) =>
  {
    let locked = true;
    let changes = 0;
    const edits: string[] = [];
    Object.assign(window, { isTauri: true, edits, __TAURI_INTERNALS__: { invoke: async (command: string, args?: { edit: { type: string } }) =>
    {
      switch (command)
      {
        case "snapshot": return snapshot;
        case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
        case "schematic_locked": return locked;
        case "toggle_schematic_lock":
          if (++changes === 3) { throw new Error("Could not save the schematic editor lock."); }
          locked = !locked;
          return locked;
        case "edit": edits.push(args!.edit.type); return snapshot;
        default: return null;
      }
    } } });
  }, emptySnapshot);
  await page.goto("/");
  const tools = page.getByRole("menuitem", { name: "Tools", exact: true });
  const lock = page.getByRole("button", { name: "Lock Schematic Editor" });
  const item = page.locator('[data-command-id="FixSchematicEditor"]');
  const sheet = page.getByRole("application", { name: "Schematic sheet" });
  await expect(lock).toHaveAttribute("aria-pressed", "true");
  await tools.click();
  await expect(item).toBeChecked();
  await page.locator('[data-command-id="mnSymbolicResults"]').click();
  const equations = page.getByRole("dialog", { name: "Equation Editor" });
  await expect(equations).toBeVisible();
  const onTop = () => equations.evaluate((element) =>
  {
    const front = element.getBoundingClientRect();
    const back = document.querySelector(".schematic")!.getBoundingClientRect();
    const x = (Math.max(front.left, back.left) + Math.min(front.right, back.right)) / 2;
    const y = (Math.max(front.top, back.top) + Math.min(front.bottom, back.bottom)) / 2;
    const hit = document.elementFromPoint(x, y);
    return element.contains(hit) ? "equations" : hit?.closest(".schematic") ? "sheet" : "other";
  });
  await sheet.focus();
  await expect(sheet).toBeFocused();
  expect(await onTop()).toBe("equations");
  await tools.click();
  if (process.env.TIARA_LOCK_SCREENSHOTS)
  {
    await item.scrollIntoViewIfNeeded();
    await item.hover();
    await page.screenshot({ path: process.env.TIARA_LOCK_SCREENSHOTS + "/schematic-lock.png" });
  }
  await item.press("l");
  await expect(lock).toHaveAttribute("aria-pressed", "false");
  await sheet.focus();
  expect(await onTop()).toBe("sheet");
  await equations.getByRole("textbox", { name: "Equation source" }).focus();
  expect(await onTop()).toBe("equations");
  await lock.click();
  await expect(lock).toHaveAttribute("aria-pressed", "true");
  await sheet.focus();
  expect(await onTop()).toBe("equations");
  await lock.click();
  await expect(page.getByRole("alert")).toContainText("Could not save the schematic editor lock");
  await tools.click();
  await expect(item).toBeChecked();
  const edits = () => page.evaluate(() => (window as unknown as { edits: string[] }).edits);
  expect(await edits()).toEqual([]);
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: /Resistor/ }).click();
  await sheet.click({ position: { x: 90, y: 120 } });
  await expect.poll(edits).toEqual(["place"]);
});
