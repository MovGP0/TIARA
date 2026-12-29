import { expect, test } from "@playwright/test";
import { calls, openBoard } from "./fixtures/pcb";

test("PCB print layers are independent on each face, with assembly references and mirrored back artwork", async ({ page }) =>
{
  const { button } = await openBoard(page, "artwork");
  const before = await calls(page);
  await button("Print…").click();
  const dialog = page.getByRole("dialog", { name: "Print PCB" });
  const svg = dialog.getByRole("img", { name: "PCB print preview" });
  const side = dialog.getByLabel("Board side");
  const copper = svg.locator('[data-output="copper"]');
  const drills = svg.locator('[data-output="holes"] [data-pad]');
  const layer = (name: string) => dialog.getByRole("checkbox", { name });
  await expect(copper.locator("polyline")).toHaveCount(4);
  await expect(copper.locator("[data-pad]")).toHaveCount(8);
  await expect(copper.locator('[data-package="R2"]')).toHaveAttribute("transform", "translate(30 13) rotate(90)");
  await expect(drills).toHaveCount(4);
  await expect(drills.first()).toHaveAttribute("width", "1");
  await expect(svg.locator("[data-legend-layer]")).toHaveText(["Front silk", "Front assembly"]);
  await expect(svg.locator("[data-assembly]")).toHaveCount(4);
  await expect(svg.locator("[data-pin-one]")).toHaveCount(4);
  await expect(svg.locator('[data-assembly="R2"] text')).toHaveText(["R2", "4.7k"]);
  await expect(svg.locator('[data-assembly="R2"] rect')).toHaveCount(0);
  await expect(svg.locator('[data-assembly="R1"] rect')).toHaveAttribute("stroke-dasharray", /./);
  await expect(svg.locator('[data-ink-layer="frontAssembly"] rect')).toHaveCount(1);
  await expect(svg.locator('[data-ink-layer="frontSilk"] line')).toHaveCount(1);
  if (process.env.TIARA_PCB_SCREENSHOTS)
  {
    await dialog.screenshot({ path: process.env.TIARA_PCB_SCREENSHOTS + "/pcb-print.png" });
  }
  await layer("Assembly").uncheck();
  await expect(svg.locator("[data-legend-layer]")).toHaveText(["Front silk"]);
  await expect(svg.locator("[data-assembly]")).toHaveCount(0);
  await expect(svg.locator('[data-ink-layer="frontAssembly"]')).toHaveCount(0);
  await layer("Silkscreen").uncheck();
  await expect(svg.locator("[data-legend-layer], [data-package-ink]")).toHaveCount(0);
  await layer("Copper").uncheck();
  await expect(copper).toHaveCount(0);
  await expect(drills).toHaveCount(4);
  await layer("Drill holes").uncheck();
  await layer("Board outline").uncheck();
  const print = dialog.getByRole("button", { name: "Print…" });
  await expect(print).toBeDisabled();
  await expect(dialog.getByRole("alert")).toContainText("printable geometry");
  await side.selectOption("back");
  await expect(print).toBeEnabled();
  await expect(copper.locator("polyline")).toHaveCount(2);
  await expect(copper.locator("[data-pad]")).toHaveCount(4);
  await expect(drills).toHaveCount(4);
  await expect(svg.locator("[data-assembly], [data-package-ink]")).toHaveCount(0);
  await expect(svg.locator("[data-legend-layer]")).toHaveText(["Back silk", "Back assembly"]);
  await layer("Mirror horizontally").check();
  await expect(svg.locator("[data-artwork]")).toHaveAttribute("transform", "translate(50.8 0) scale(-1 1)");
  await layer("Silkscreen").uncheck();
  await expect(svg.locator("[data-legend-layer]")).toHaveText(["Back assembly"]);
  await layer("Monochrome").check();
  await expect(copper).toHaveAttribute("fill", "black");
  await side.selectOption("front");
  await expect(print).toBeDisabled();
  await expect(layer("Mirror horizontally")).not.toBeChecked();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  expect(await calls(page)).toEqual(before);
});

test("PCB printing checks paper fit and emits one physical-size page without dialog chrome", async ({ page, browserName }) =>
{
  await openBoard(page, "artwork");
  await page.evaluate(() => { window.print = () => { document.body.dataset.printed = "yes"; }; });
  await page.keyboard.press("Control+p");
  const dialog = page.getByRole("dialog", { name: "Print PCB" });
  const svg = dialog.getByRole("img", { name: "PCB print preview" });
  const scale = dialog.getByLabel("Scale (%)");
  const print = dialog.getByRole("button", { name: "Print…" });
  await scale.fill("0");
  await expect(print).toBeDisabled();
  await scale.fill("500");
  await expect(print).toBeEnabled();
  await dialog.getByLabel("Orientation").selectOption("portrait");
  await expect(print).toBeDisabled();
  await expect(dialog.getByRole("alert")).toContainText("5 mm margin");
  await page.keyboard.press("Control+p");
  await expect(page.locator("body")).not.toHaveAttribute("data-printed", "yes");
  await dialog.getByLabel("Paper").selectOption("Letter");
  await dialog.getByRole("button", { name: "Fit page" }).click();
  await expect(scale).toHaveValue(String(Math.floor((215.9 - 10) / 50.8 * 100)));
  await expect(print).toBeEnabled();
  await scale.fill("200");
  await dialog.getByRole("button", { name: "Full page" }).click();
  await expect(dialog.getByRole("status")).toContainText("101.6 × 50.8 mm");
  await print.click();
  await expect(page.locator("body")).toHaveAttribute("data-printed", "yes");
  await page.evaluate(() =>
  {
    const retry = window.print;
    window.print = () => { window.print = retry; throw new Error("Print unavailable"); };
  });
  await page.keyboard.press("Control+p");
  await expect(dialog.getByRole("alert")).toContainText("Print unavailable");
  await print.click();
  await expect(dialog.getByRole("alert")).toHaveCount(0);
  await dialog.getByRole("button", { name: "1:1" }).click();
  await expect(svg).toHaveAttribute("viewBox", "0 0 50.8 25.4");
  await expect(svg).toHaveAttribute("width", "50.8mm");
  await expect(svg).toHaveAttribute("height", "25.4mm");
  await page.emulateMedia({ media: "print" });
  await expect(print).toBeHidden();
  await expect(page.locator(".pcb-svg")).toBeHidden();
  // Two inches by one inch at the CSS reference resolution, regardless of preview zoom.
  expect(await svg.boundingBox()).toMatchObject({ width: 192, height: 96 });
  async function checkSheet(file: string, width: number, height: number)
  {
    if (browserName !== "chromium") { return; }
    const path = process.env.TIARA_PCB_SCREENSHOTS;
    const pdf = await page.pdf({ preferCSSPageSize: true, path: path ? path + "/" + file + ".pdf" : undefined });
    const source = pdf.toString("latin1");
    expect(source.match(/\/Type\s*\/Page\b/g)).toHaveLength(1);
    // Chromium rounds the page edges to the printer resolution.
    const box = source.match(/\/MediaBox\s*\[\s*0 0 ([\d.]+) ([\d.]+)\]/);
    expect(Math.abs(Number(box?.[1]) - width * 72 / 25.4)).toBeLessThan(2);
    expect(Math.abs(Number(box?.[2]) - height * 72 / 25.4)).toBeLessThan(2);
  }
  await checkSheet("pcb-print", 215.9, 279.4);
  await page.emulateMedia({ media: "screen" });
  await dialog.getByLabel("Paper").selectOption("A4");
  await dialog.getByLabel("Orientation").selectOption("landscape");
  await dialog.getByRole("button", { name: "Board detail" }).click();
  await scale.fill("200");
  await page.emulateMedia({ media: "print" });
  expect(await svg.boundingBox()).toMatchObject({ width: 384, height: 192 });
  await checkSheet("pcb-print-x2", 297, 210);
});
