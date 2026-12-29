import { expect, test } from "@playwright/test";
import { calls, openBoard } from "./fixtures/pcb";

test("PCB Viewer projects saved copper, drill marks and assembly geometry without editing the project", async ({ page }) =>
{
  const { button } = await openBoard(page, "artwork");
  const before = await calls(page);
  await page.keyboard.press("F3");
  const dialog = page.getByRole("dialog", { name: "PCB Viewer" });
  const image = dialog.getByRole("img", { name: "PCB layout" });
  const preset = (name: string) => dialog.getByRole("button", { name, exact: true });
  const layers = (name: string) => dialog.getByRole("checkbox", { name });
  const copper = image.locator('[data-output="copper"]');
  await expect(image.locator("[data-edge]")).toHaveCount(2);
  await expect(copper.locator("polyline")).toHaveCount(4);
  await expect(copper.locator("[data-pad]")).toHaveCount(8);
  await expect(image.locator('[data-output="holes"] [data-pad]')).toHaveCount(4);
  await expect(image.locator("[data-legend-layer]")).toHaveText(["Front silk", "Front assembly"]);
  await dialog.getByLabel("Inspect footprint").selectOption("R2");
  const marker = image.locator("[data-inspect]");
  await expect(marker).toHaveAttribute("transform", "translate(30 13)");
  // The unrotated pads span 5.7 × 2 mm. Rotate once and add 0.6 mm on each edge.
  await expect(marker).toHaveAttribute("width", "3.2");
  await expect(marker).toHaveAttribute("height", "6.9");
  await expect(dialog.getByRole("row").nth(1)).toContainText("SENSE30.000, 11.000 mm");
  await expect(dialog.getByRole("row").nth(2)).toContainText("GND30.000, 15.000 mm");
  if (process.env.TIARA_PCB_SCREENSHOTS)
  {
    await dialog.screenshot({ path: process.env.TIARA_PCB_SCREENSHOTS + "/pcb-viewer.png" });
  }
  await preset("Front").click();
  await expect(image.locator("[data-edge]")).toHaveCount(0);
  await expect(image.locator("[data-face]")).toHaveAttribute("transform", "matrix(1 0 0 1 -25.4 -12.7)");
  await layers("Assembly").uncheck();
  await expect(image.locator("[data-legend-layer]")).toHaveText(["Front silk"]);
  await preset("Back").click();
  await expect(image.locator("[data-face]")).toHaveAttribute("transform", "matrix(-1 0 0 1 25.4 -12.7)");
  await expect(copper.locator("polyline")).toHaveCount(2);
  await expect(copper.locator("[data-pad]")).toHaveCount(4);
  await expect(image.locator("[data-legend-layer]")).toHaveText(["Back silk", "Back assembly"]);
  await layers("Copper").uncheck();
  await expect(copper).toHaveCount(0);
  await preset("Front").click();
  await expect(layers("Assembly")).not.toBeChecked();
  await expect(copper).toHaveCount(1);
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(button("3D view…")).toBeEnabled();
  expect(await calls(page)).toEqual(before);
});

test("orbit, zoom, pan, fit and appearance work with keyboard and pointer", async ({ page }) =>
{
  const { button } = await openBoard(page, "artwork");
  await button("3D view…").click();
  const dialog = page.getByRole("dialog", { name: "PCB Viewer" });
  const stage = dialog.getByRole("group", { name: "Rotate board" });
  await expect(stage).toBeFocused();
  await page.keyboard.press("ArrowRight");
  await expect(dialog).toContainText("Spin -17°");
  await page.keyboard.press("=");
  await expect(dialog).toContainText("125%");
  await page.keyboard.press("Home");
  await expect(dialog).toContainText("100%");
  const edge = stage.locator("[data-edge]").first();
  const initial = await edge.getAttribute("points");
  await dialog.getByRole("slider").press("ArrowRight");
  await expect(edge).not.toHaveAttribute("points", initial!);
  await dialog.getByLabel("Mask").selectOption({ label: "Blue" });
  await expect(stage.locator('[data-face] > svg > rect')).toHaveAttribute("fill", "#184a79");
  const box = (await stage.boundingBox())!;
  const drag = async (button: "left" | "right" | "middle") =>
  {
    await page.mouse.move(box.x + 120, box.y + 180);
    await page.mouse.down({ button });
    await page.mouse.move(box.x + 160, box.y + 60, { steps: 4 });
    await page.mouse.up({ button });
  };
  await drag("left");
  await expect(stage.locator("[data-face]")).toHaveAttribute("data-face", "back");
  await drag("right");
  await expect(dialog).toContainText("212%");
  await drag("middle");
  await expect(stage.locator("svg > g").first()).not.toHaveAttribute("transform", "translate(0 0)");
  await dialog.getByRole("button", { name: "Fit" }).click();
  await expect(stage.locator("svg > g").first()).toHaveAttribute("transform", "translate(0 0)");
  await expect(dialog).toContainText("100%");
  await page.keyboard.press("F3");
  await expect(button("3D view…")).toBeFocused();
});
