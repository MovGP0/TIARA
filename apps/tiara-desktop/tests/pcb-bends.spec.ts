import { expect, test, type Locator, type Page } from "@playwright/test";
import { calls, openBoard } from "./fixtures/pcb";

test("select a track by net and endpoints without targeting a narrow line", async ({ page }) =>
{
  const { board, button } = await openBoard(page, "tracks");
  await board.getByLabel("Highlight net").selectOption("SENSE");
  const tracks = board.getByLabel("Select track");
  await expect(tracks.locator("option")).toHaveCount(3);
  await expect(tracks.locator("option").last()).toContainText("30.000, 11.000 mm → 45.000, 10.000 mm");
  await tracks.selectOption("2");
  await button("Edit bends…").press("Enter");
  const dialog = page.getByRole("dialog", { name: "Edit track bends" });
  await expect(dialog.getByLabel("X (mm)")).toHaveValue("38");
  await dialog.getByRole("button", { name: "Cancel" }).press("Enter");
  await expect(dialog).toHaveCount(0);
});

test("route by pad name and exact bend coordinates with no canvas clicks", async ({ page }) =>
{
  const { board, button } = await openBoard(page, "topola");
  await button("Back").press("Enter");
  await button("Route").press("Enter");
  const start = board.getByLabel("Start pad");
  await expect(start.locator("option")).toHaveCount(5);
  await start.selectOption({ label: "J1.2 · GND · 5.000, 14.000 mm" });
  await button("Start track").press("Enter");
  const end = board.getByLabel("End pad");
  await expect(end.locator("option")).toHaveCount(2);
  const x = board.getByLabel("Bend X (mm)");
  const y = board.getByLabel("Bend Y (mm)");
  await x.fill("9.127");
  await y.fill("17.5");
  await y.press("Enter");
  await expect(x).toBeFocused();
  await button("Undo").press("Enter");
  await expect(board.getByText("Last point · 5.000, 14.000 mm")).toBeVisible();
  await button("Cancel route").press("Enter");
  expect((await calls(page)).filter(action => action.kind === "edit")).toEqual([]);
  await button("Route").press("Enter");
  await start.selectOption({ label: "J1.2 · GND · 5.000, 14.000 mm" });
  await button("Start track").press("Enter");
  await x.fill("9.127");
  await y.fill("17.5");
  await button("Add bend").press("Enter");
  await end.selectOption({ label: "J2.2 · GND · 45.000, 14.000 mm" });
  await expect(board.locator("polyline[stroke-dasharray]")).toHaveAttribute("points", "5,14 9.127,17.5 45,14");
  await expect(board.locator("[data-track]")).toHaveCount(0);
  if (process.env.TIARA_PCB_SCREENSHOTS)
  {
    await board.screenshot({ path: process.env.TIARA_PCB_SCREENSHOTS + "/pcb-manual-route.png" });
  }
  await button("Finish track").press("Enter");
  await expect(board.locator("[data-track]")).toHaveCount(1);
  expect((await calls(page)).filter(action => action.kind === "edit").map(action => action.edit)).toEqual([
    { kind: "routeOn", net: "GND", layer: "back", points: [[5, 14], [9.127, 17.5], [45, 14]] },
  ]);
});

async function location(svg: Locator, x: number, y: number)
{
  return svg.evaluate((node: SVGSVGElement, [x, y]) =>
  {
    const point = new DOMPoint(x, y).matrixTransform(node.getScreenCTM()!);
    return [point.x, point.y] as const;
  }, [x, y]);
}

async function editor(page: Page)
{
  const { board, button } = await openBoard(page, "tracks");
  await page.mouse.click(...await location(board.locator(".pcb-svg"), 8, 10));
  await button("Edit bends…").click();
  const dialog = page.getByRole("dialog", { name: "Edit track bends" });
  const svg = dialog.getByRole("application", { name: "Track preview" });
  await expect(svg).toBeFocused();
  return {
    board, dialog, svg, track: board.locator('[data-track="0"] polyline').last(),
    apply: dialog.getByRole("button", { name: "Apply bends" }),
    x: dialog.getByLabel("X (mm)"), y: dialog.getByLabel("Y (mm)"),
    remove: dialog.getByRole("button", { name: "Delete bend" }),
  };
}

test("manual point edits keep the endpoints and remaining tracks and undo together", async ({ page }) =>
{
  const { board, dialog, track, apply, x, y, remove } = await editor(page);
  const other = board.locator('[data-track="1"] polyline').last();
  const unchanged = await other.getAttribute("points");
  await expect(apply).toBeDisabled();
  await remove.click();
  await remove.click();
  await expect(remove).toBeDisabled();
  await expect(x).toBeDisabled();
  await dialog.getByRole("button", { name: "Add bend" }).click();
  await x.fill("9.127");
  await y.fill("7.5");
  await y.press("Enter");
  await expect(apply).toBeEnabled();
  await expect(track).toHaveAttribute("points", "5,10 10,10 12,8 14,8");
  await apply.click();
  await expect(dialog).toHaveCount(0);
  await expect(track).toHaveAttribute("points", "5,10 9.127,7.5 14,8");
  await expect(other).toHaveAttribute("points", unchanged!);
  expect((await calls(page)).filter(action => action.kind === "edit").map(action => action.edit)).toEqual([
    { kind: "reshape", index: 0, points: [[5, 10], [9.127, 7.5], [14, 8]] },
  ]);
  await board.getByRole("button", { name: "Undo" }).click();
  await expect(track).toHaveAttribute("points", "5,10 10,10 12,8 14,8");
  await board.getByRole("button", { name: "Redo" }).click();
  await expect(track).toHaveAttribute("points", "5,10 9.127,7.5 14,8");
});

test("insert, drag, nudge and delete bends without writing preview changes on cancel", async ({ page }) =>
{
  const { dialog, svg, x, y, track } = await editor(page);
  await page.mouse.click(...await location(svg, 11, 9));
  await expect(svg.locator("[data-bend]")).toHaveCount(3);
  await expect(x).toHaveValue("11");
  await page.mouse.move(...await location(svg, 11, 9));
  await page.mouse.down();
  await page.mouse.move(...await location(svg, 10.77, 7.28), { steps: 4 });
  await page.mouse.up();
  await expect(x).toHaveValue("10.75");
  await expect(y).toHaveValue("7.25");
  await svg.press("ArrowRight");
  await expect(x).toHaveValue("11");
  await dialog.getByLabel(/Snap to grid/).uncheck();
  await svg.press("ArrowDown");
  await expect(y).toHaveValue("7.26");
  await dialog.getByLabel(/Snap to grid/).check();
  await page.mouse.move(8, 8);
  if (process.env.TIARA_PCB_SCREENSHOTS)
  {
    await dialog.screenshot({ path: process.env.TIARA_PCB_SCREENSHOTS + "/pcb-bends.png" });
  }
  await svg.press("Delete");
  await expect(svg.locator("[data-bend]")).toHaveCount(2);
  await dialog.getByRole("combobox", { name: "Segment", exact: true }).selectOption("2");
  await dialog.getByRole("button", { name: "Add bend" }).click();
  await expect(x).toHaveValue("13");
  await expect(y).toHaveValue("8");
  await page.keyboard.press("Control+s");
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  expect((await calls(page)).map(action => action.kind)).toEqual(["open", "start"]);
  await expect(track).toHaveAttribute("points", "5,10 10,10 12,8 14,8");
});

test("invalid points and failed clearance checks leave the editable preview available", async ({ page }) =>
{
  const { dialog, apply, x, y } = await editor(page);
  const error = dialog.getByRole("alert");
  await x.clear();
  await expect(error).toContainText("both bend coordinates");
  await x.fill("5");
  await expect(error).toContainText("distinct");
  await expect(apply).toBeDisabled();
  await x.fill("0");
  await expect(error).toContainText("board edge");
  await x.fill("13.75");
  await apply.click();
  await expect(error).toContainText("clearance");
  await expect(x).toHaveValue("13.75");
  await x.fill("9.5");
  await y.fill("10.5");
  await expect(error).toHaveCount(0);
  await dialog.getByRole("button", { name: "Reset" }).click();
  await expect(x).toHaveValue("10");
  await expect(apply).toBeDisabled();
  await x.fill("9.5");
  await apply.click();
  await expect(dialog).toHaveCount(0);
});

test("right-click removes only the target bend and pointer cancellation reverts the drag", async ({ page }) =>
{
  const { dialog, svg, x, y, remove } = await editor(page);
  await svg.locator('[data-bend="2"]').click({ button: "right" });
  await expect(svg.locator("[data-bend]")).toHaveCount(1);
  await expect(x).toHaveValue("10");
  await remove.click();
  await page.mouse.click(...await location(svg, 9.5, 9));
  await expect(x).toHaveValue("9.5");
  await svg.evaluate(node => node.addEventListener("pointerdown", event =>
    node.setAttribute("data-test-pointer", String((event as PointerEvent).pointerId)), { once: true }));
  await page.mouse.down();
  await page.mouse.move(...await location(svg, 9.5, 11));
  await expect(y).toHaveValue("11");
  await svg.dispatchEvent("pointercancel", { pointerId: Number(await svg.getAttribute("data-test-pointer")) });
  await page.mouse.up();
  await expect(y).toHaveValue("9");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  expect((await calls(page)).map(action => action.kind)).toEqual(["open", "start"]);
});
