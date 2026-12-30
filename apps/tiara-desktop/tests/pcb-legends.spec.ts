import { expect, test, type Locator, type Page } from "@playwright/test";
import { calls, openBoard } from "./fixtures/pcb";

async function location(board: Locator, x: number, y: number)
{
  return board.locator(".pcb-svg").evaluate((node, coords) =>
  {
    const matrix = (node as SVGSVGElement).getScreenCTM()!;
    const point = new DOMPoint(coords.x, coords.y).matrixTransform(matrix);
    return { x: point.x, y: point.y };
  }, { x, y });
}

async function start(page: Page, text: string)
{
  await page.getByRole("button", { name: "Text…", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Add board text" });
  await dialog.getByLabel("Text", { exact: true }).fill(text);
  return dialog;
}

async function screenshot(page: Page, target: Locator, file: string)
{
  if (!process.env.TIARA_PCB_SCREENSHOTS) { return; }
  await page.mouse.move(8, 8);
  await target.screenshot({ path: process.env.TIARA_PCB_SCREENSHOTS + "/" + file + ".png" });
}

test("PCB Text previews a centered silkscreen label, snaps to the board grid and supports undo", async ({ page }) =>
{
  const { board, button } = await openBoard(page, "tracks");
  const initial = await calls(page);
  const dialog = await start(page, "SENSOR DIVIDER");
  await dialog.getByLabel("Height (mm)").fill("1.8");
  await expect(dialog.getByLabel("Layer")).toHaveValue("frontSilk");
  await expect(dialog.getByLabel("Mirror text")).not.toBeChecked();
  await screenshot(page, dialog, "pcb-text-dialog");
  await dialog.getByRole("button", { name: "Place on board" }).click();
  const point = await location(board, 25.56, 3.06);
  await page.mouse.move(point.x, point.y);
  await expect(board.locator("[data-text-preview] text")).toHaveText("SENSOR DIVIDER");
  await expect(button("Print…")).toBeDisabled();
  await page.keyboard.press("Control+p");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  expect(await calls(page)).toEqual(initial);
  await page.mouse.click(point.x, point.y);
  const label = board.locator('[data-legend="0"]');
  await expect(label.locator("text")).toHaveAttribute("font-size", "1.8");
  expect((await calls(page)).at(-1)).toMatchObject({
    kind: "edit", edit: { kind: "legend", index: null, legend: {
      text: "SENSOR DIVIDER", at: [25.5, 3], rotation: 0, height: 1.8, mirrored: false, layer: "frontSilk",
    } },
  });
  await expect(board.locator("[data-track]")).toHaveCount(5);
  await button("Undo").click();
  await expect(label).toHaveCount(0);
  await button("Redo").click();
  await expect(label).toBeVisible();

  const exact = await start(page, "REV B");
  await exact.getByLabel("Layer").selectOption("frontAssembly");
  await exact.getByLabel("Enter coordinates").check();
  await exact.getByLabel("Center X").fill("44");
  await exact.getByLabel("Center Y").fill("22");
  await exact.getByRole("button", { name: "Add", exact: true }).click();
  await expect(board.locator('[data-legend-layer="frontAssembly"] text')).toHaveText("REV B");
  await screenshot(page, board, "pcb-board-text");
});

test("PCB Text edits position and back layer independently, including mirrored Unicode text", async ({ page }) =>
{
  const { board, button } = await openBoard(page, "tracks");
  const dialog = await start(page, "R1 • 10 kΩ");
  await dialog.getByLabel("Layer").selectOption("backAssembly");
  await expect(dialog.getByLabel("Mirror text")).toBeChecked();
  await dialog.getByLabel("Rotation").fill("90");
  await dialog.getByLabel("Enter coordinates").check();
  await dialog.getByLabel("Center X").fill("10.13");
  await dialog.getByLabel("Center Y").fill("12.34");
  await dialog.getByRole("button", { name: "Add", exact: true }).click();
  const object = board.locator('[data-legend-layer="backAssembly"]');
  await expect(object).toHaveAttribute("transform", "translate(10.13 12.34) rotate(90) scale(-1 1)");
  await object.locator("text").dblclick();
  const editor = page.getByRole("dialog", { name: "Edit board text" });
  await editor.getByLabel("Text", { exact: true }).fill("R2 • 4.7 kΩ");
  await editor.getByLabel("Layer").selectOption("backSilk");
  await editor.getByLabel("Mirror text").uncheck();
  await editor.getByLabel("Height (mm)").fill("1.25");
  await editor.getByLabel("Rotation").fill("359");
  await editor.getByLabel("Center X").fill("23.3");
  await editor.getByRole("button", { name: "Apply" }).click();
  await expect(board.locator("[data-legend]")).toHaveCount(1);
  await expect(board.locator('[data-legend-layer="backSilk"] text')).toHaveText("R2 • 4.7 kΩ");
  expect((await calls(page)).at(-1)).toMatchObject({
    kind: "edit", edit: { kind: "legend", index: 0, legend: {
      layer: "backSilk", mirrored: false, at: [23.3, 12.34], height: 1.25, rotation: 359,
    } },
  });
  await button("Move text").click();
  const destination = await location(board, 32, 22);
  await page.mouse.click(destination.x, destination.y);
  await expect(board.locator('[data-legend-layer="backSilk"]')).toHaveAttribute("transform", "translate(32 22) rotate(359) scale(1 1)");
  await button("Delete").click();
  await expect(board.locator("[data-legend]")).toHaveCount(0);
  expect((await calls(page)).at(-1)).toMatchObject({ kind: "edit", edit: { kind: "removeLegend", index: 0 } });
  await button("Undo").click();
  await expect(board.locator('[data-legend-layer="backSilk"]')).toBeVisible();
});

test("PCB Text layer visibility is local and overlaid text cannot intercept a pad route", async ({ page }) =>
{
  const { board, button } = await openBoard(page, "artwork");
  const initial = await calls(page);
  const group = board.getByRole("group", { name: "Visible text layers" });
  for (const [label, layer] of [["Front silkscreen", "frontSilk"], ["Back silkscreen", "backSilk"],
    ["Front assembly", "frontAssembly"], ["Back assembly", "backAssembly"]])
  {
    await group.getByLabel(label).uncheck();
    await expect(board.locator("[data-legend]")).toHaveCount(3);
    await expect(board.locator('[data-legend-layer="' + layer + '"]')).toHaveCount(0);
    await group.getByLabel(label).check();
    await expect(board.locator("[data-legend]")).toHaveCount(4);
  }
  expect(await calls(page)).toEqual(initial);
  await board.getByLabel("Select board text").selectOption("0");
  await button("Edit text…").click();
  const editor = page.getByRole("dialog", { name: "Edit board text" });
  await editor.getByLabel("Center X").fill("5");
  await editor.getByLabel("Center Y").fill("10");
  await editor.getByRole("button", { name: "Apply" }).click();
  await button("Route").click();
  await board.locator('[data-package="J1"] [data-pad="1"]').click();
  await expect(button("Text…")).toBeDisabled();
  await expect(button("Print…")).toBeDisabled();
  await expect(button("Cancel route")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(board.locator("[data-legend]")).toHaveCount(4);
  await expect(board.locator("[data-track]")).toHaveCount(6);
});

test("invalid board text and cancelled placements create no undo entries", async ({ page }) =>
{
  await page.setViewportSize({ width: 790, height: 600 });
  const { board, button } = await openBoard(page, "tracks");
  const before = await calls(page);
  const dialog = await start(page, "   ");
  const place = dialog.getByRole("button", { name: "Place on board" });
  await expect(place).toBeDisabled();
  await dialog.getByLabel("Text", { exact: true }).fill("x".repeat(129));
  await expect(place).toBeDisabled();
  await dialog.getByLabel("Text", { exact: true }).fill("VCC");
  await dialog.getByLabel("Height (mm)").fill("0.09");
  await expect(place).toBeDisabled();
  await dialog.getByLabel("Height (mm)").fill("1");
  await dialog.getByLabel("Rotation").fill("360");
  await expect(place).toBeDisabled();
  await dialog.getByLabel("Rotation").fill("0");
  await dialog.getByLabel("Enter coordinates").check();
  await dialog.getByLabel("Center X").fill("51");
  await expect(dialog.getByRole("button", { name: "Add", exact: true })).toBeDisabled();
  await dialog.getByLabel("Place with cursor").check();
  await expect(place).toBeInViewport();
  await place.click();
  const outside = await location(board, -1, 10);
  await page.mouse.click(outside.x, outside.y);
  await expect(board.getByRole("status")).toContainText("inside the board");
  await page.keyboard.press("Escape");
  await expect(button("Text…")).toBeEnabled();
  await start(page, "VIN");
  await page.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(button("Undo")).toBeDisabled();
  expect(await calls(page)).toEqual(before);
});
