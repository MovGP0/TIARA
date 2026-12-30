import { expect, test } from "@playwright/test";
import { calls, openBoard } from "./fixtures/pcb";

test("returning to PCB Design restores its owning schematic without restarting the board", async ({ page }) => {
  const { board, button } = await openBoard(page, "tabs");
  await page.getByRole("tab", { name: "Other.tsm" }).click();
  await expect(board).toBeHidden();
  const pcb = page.locator('[data-dock-tab="pcb"]').getByRole("tab");
  await pcb.click();
  await expect(board).toBeVisible();
  await button("Unplace").click();
  await expect(pcb.getByLabel("Unsaved changes")).toBeVisible();
  await page.getByRole("button", { name: "Schematic", exact: true }).click();
  await expect(page.locator('[data-dock-tab="sensor"]').getByRole("tab")).toHaveAttribute("aria-selected", "true");
  expect((await calls(page)).map(action => action.kind)).toEqual(["open", "start", "edit"]);
});

test("PCB Design and Gerber Viewer can share a split and close independently", async ({ page }) => {
  await page.setViewportSize({ width: 1690, height: 900 });
  const { board, button } = await openBoard(page, "tracks");
  const pcb = page.locator('[data-dock-tab="pcb"]').getByRole("tab");
  const viewer = page.getByRole("region", { name: "Gerber Viewer" });
  await page.getByRole("button", { name: "Open Gerber…" }).click();
  await expect(board).toBeHidden();
  await expect(viewer.getByRole("img")).toBeVisible();
  const gerber = page.locator('[data-dock-tab="gerber"]').getByRole("tab");
  await gerber.click({ button: "right" });
  await expect(page.getByRole("menuitem", { name: "Move to new window" })).toHaveCount(0);
  await page.getByRole("menuitem", { name: "Split right" }).click();
  await expect(board).toBeVisible();
  await expect(viewer).toBeVisible();
  await expect(page.locator(".dock-divider")).toHaveCount(1);
  await button("Clear tracks").click();
  await expect(pcb.getByLabel("Unsaved changes")).toBeVisible();
  await viewer.getByRole("button", { name: "Zoom in" }).click();
  await page.keyboard.press("Control+w");
  await expect(gerber).toHaveCount(0);
  await expect(pcb).toHaveAttribute("aria-selected", "true");
  await expect(button("Undo")).toBeEnabled();
  await page.keyboard.press("Control+w");
  const dialog = page.getByRole("dialog", { name: "Save PCB changes?" });
  await dialog.getByRole("button", { name: "Discard" }).click();
  await expect(pcb).toHaveCount(0);
  expect((await calls(page)).map(action => action.kind)).toEqual(["open", "start", "edit", "close"]);
});
