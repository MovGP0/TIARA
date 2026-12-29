import { expect, test } from "@playwright/test";
import { calls, openBoard } from "./fixtures/pcb";

test("package graphics follow placement and independent canvas and print layers", async ({ page }) =>
{
  const { board, button } = await openBoard(page, "artwork");
  const before = await calls(page);
  const drawing = board.locator(".pcb-svg");
  const fab = '[data-package-ink="R2"][data-ink-layer="frontAssembly"] rect';
  const silk = '[data-package-ink="R2"][data-ink-layer="frontSilk"] line';
  const corners = (root: typeof board) => root.locator(fab).evaluate((node: SVGRectElement) =>
  {
    const world = node.ownerSVGElement!.getScreenCTM()!.inverse().multiply(node.getScreenCTM()!);
    const { x, y, width, height } = node.getBBox();
    return [[x, y], [x + width, y + height]].map(([u, v]) =>
    {
      const p = new DOMPoint(u, v).matrixTransform(world);
      return [Number(p.x.toFixed(3)), Number(p.y.toFixed(3))];
    });
  });
  // The fabrication rectangle turns clockwise by 90 degrees around (30,13).
  const expected = [[30 + 0.8, 13 - 1.6], [30 - 0.8, 13 + 1.6]];
  expect(await corners(drawing)).toEqual(expected);
  await expect(drawing.locator(silk)).toHaveAttribute("stroke-width", "0.15");
  const visibility = board.getByRole("group", { name: "Visible text layers" });
  await visibility.getByLabel("Front assembly").uncheck();
  await expect(drawing.locator(fab)).toHaveCount(0);
  await expect(drawing.locator(silk)).toHaveCount(1);
  await button("Print…").click();
  const print = page.getByRole("dialog", { name: "Print PCB" });
  expect(await corners(print)).toEqual(expected);
  await expect(print.locator('[data-assembly="R2"] rect')).toHaveCount(0);
  await expect(print.locator('[data-assembly="R1"] rect')).toHaveCount(1);
  await print.getByLabel("Silkscreen").uncheck();
  await expect(print.locator(silk)).toHaveCount(0);
  await expect(print.locator(fab)).toHaveCount(1);
  await print.getByLabel("Board side").selectOption("back");
  await expect(print.locator(fab)).toHaveCount(0);
  await print.getByRole("button", { name: "Close", exact: true }).last().click();
  await expect(print).toHaveCount(0);
  await expect(drawing.locator(fab)).toHaveCount(0);
  expect(await calls(page)).toEqual(before);
});
