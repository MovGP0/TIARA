import { expect, test, type Page } from "@playwright/test";
import { calls, setup } from "./fixtures/pcb";
import type { Action, PcbView } from "../src/pcb-design/types";

async function open(page: Page, scenario: "copper" | "placement" | "clean")
{
  const board = await setup(page, "artwork");
  await page.evaluate(scenario =>
  {
    const transport = (window as unknown as {
      __TAURI_INTERNALS__: { invoke: (command: string, args: { action?: Action }) => Promise<PcbView> };
    }).__TAURI_INTERNALS__;
    const invoke = transport.invoke;
    transport.invoke = async (command, args) =>
    {
      const view = await invoke(command, args);
      if (command !== "pcb_design" || args.action?.kind !== "start" || !view.layout) { return view; }
      const { tracks, parts } = view.layout;
      view.diagnostics = [];
      if (scenario === "copper")
      {
        tracks.splice(1, 1);
        tracks.pop();
        tracks[3].width = 0.125;
        view.diagnostics = [
          { kind: "dangling", layer: "back", net: "GND", targets: [{ track: 3, segment: 1, point: 2 }],
            message: "GND track 4 has an unconnected end." },
          { kind: "width", layer: "back", net: "GND", targets: [{ track: 3 }],
            message: "GND track 4 is 0.125 mm wide, below the 0.25 mm net width." },
          { kind: "unrouted", net: "GND", targets: [], message: "Unrouted net GND: 2 separate copper islands." },
          { kind: "unrouted", net: "SENSE", targets: [], message: "Unrouted net SENSE: 2 separate copper islands." },
        ];
      }
      if (scenario === "placement")
      {
        tracks.length = 0;
        parts[2].at = [14, 10];
        parts[3].at = null;
        const longNet = "SIG".repeat(36);
        for (const pad of parts.flatMap(part => part.pads)) { if (pad.net === "SENSE") { pad.net = longNet; } }
        view.diagnostics = [
          { kind: "collision", layer: "front", targets: [{ reference: "R1", pad: 0 }, { reference: "R2", pad: 0 }],
            message: "Package pad collision and copper short between R1 pad 1 and R2 pad 1." },
          { kind: "placement", targets: [{ reference: "J2" }], message: "J2 is not placed." },
          { kind: "unrouted", targets: [], net: longNet,
            message: "Unrouted net " + longNet + ": 2 separate copper islands." },
        ];
      }
      view.issues = view.diagnostics.map(item => item.message);
      return view;
    };
  }, scenario);
  await page.keyboard.press("Control+Shift+p");
  await board.getByLabel("Modify existing project").check();
  await board.getByRole("button", { name: "OK", exact: true }).click();
  const svg = board.locator(".pcb-svg");
  await expect(svg).toBeVisible();
  return { board, svg, report: board.getByRole("region", { name: "DRC results" }),
    button: board.getByRole("button", { name: "DRC…", exact: true }) };
}

test("F7 inspects open ends, track widths and disconnected islands without touching copper or history", async ({ page }) =>
{
  const { board, svg, report, button } = await open(page, "copper");
  const before = await calls(page);
  const initial = await svg.getAttribute("viewBox");
  await page.keyboard.press("F7");
  await expect(report).toBeVisible();
  await expect(report.locator(".pcb-drc-list")).toHaveCount(1);
  expect(await report.locator(".pcb-drc-list, button, button div").evaluateAll(items =>
    items.every(item => item.scrollWidth <= item.clientWidth))).toBe(true);
  await expect(report.getByRole("button", { name: /unconnected end/ })).toBeFocused();
  const marker = svg.locator(".pcb-drc-markers");
  await expect(marker.locator("circle")).toHaveAttribute("cx", "41");
  await expect(marker.locator("circle")).toHaveAttribute("cy", "18");
  const [x, y, w, h] = (await svg.getAttribute("viewBox"))!.split(" ").map(Number);
  expect(x + w / 2).toBeCloseTo(41);
  expect(y + h / 2).toBeCloseTo(18);
  expect(w).toBeLessThan(20);
  await page.keyboard.press("ArrowDown");
  await expect(marker.locator("polyline")).toHaveAttribute("points", "5,14 9,18 41,18");
  await report.getByRole("button", { name: /Unrouted net SENSE/ }).dblclick();
  await expect(svg).not.toHaveAttribute("viewBox", initial!);
  await expect(svg.locator(".pcb-pad.highlight")).toHaveCount(3);
  await expect(svg.locator(".pcb-pad.highlight[data-net=SENSE]")).toHaveCount(3);
  if (process.env.TIARA_PCB_SCREENSHOTS)
  {
    await page.evaluate(() => window.getSelection()?.removeAllRanges());
    await page.mouse.move(8, 8);
    await board.screenshot({ path: process.env.TIARA_PCB_SCREENSHOTS + "/pcb-drc.png" });
  }
  await expect(board.getByRole("button", { name: "Clear tracks" })).toBeDisabled();
  await page.keyboard.press("Control+s");
  await page.keyboard.press("Escape");
  await expect(report).toHaveCount(0);
  await expect(button).toBeFocused();
  await expect(board.getByLabel("Highlight net")).toHaveValue("SENSE");
  await button.click();
  await report.getByRole("button", { name: "Return to editing" }).click();
  await expect(board.getByRole("button", { name: "Back", exact: true })).toHaveAttribute("aria-pressed", "true");
  await expect(board.getByLabel("Select track")).toHaveValue("3");
  await board.getByRole("button", { name: /Unrouted net SENSE/ }).click();
  await expect(report.getByRole("button", { name: /Unrouted net SENSE/ })).toBeFocused();
  await expect(svg.locator(".pcb-pad.highlight[data-net=SENSE]")).toHaveCount(3);
  expect(await calls(page)).toEqual(before);
});

test("DRC distinguishes coincident rotated pads and selects an unplaced package for correction", async ({ page }) =>
{
  const { board, svg, report, button } = await open(page, "placement");
  const before = await calls(page);
  await button.click();
  const boxes = svg.locator(".pcb-drc-markers rect");
  await expect(report.getByRole("button", { name: /SIGSIGSIG/ })).toHaveCount(1);
  expect(await report.locator(".pcb-drc-list, button, button div").evaluateAll(items =>
    items.every(item => item.scrollWidth <= item.clientWidth))).toBe(true);
  await expect(boxes).toHaveCount(2);
  const dimensions = await boxes.evaluateAll(markers => markers.map(marker => (marker as SVGRectElement).getBBox().width));
  expect(dimensions[0]).toBeCloseTo(2.3);
  expect(dimensions[1]).toBeCloseTo(2.6);
  await report.getByRole("button", { name: /J2 is not placed/ }).click();
  await expect(report).toContainText("J2 has no board position");
  await expect(boxes).toHaveCount(0);
  await page.keyboard.press("F7");
  await expect(board.getByLabel("Component", { exact: true })).toHaveValue("J2");
  await expect(board.getByRole("button", { name: "Place", exact: true })).toBeEnabled();
  expect(await calls(page)).toEqual(before);
});

test("a clean DRC is explicit and unavailable during a route", async ({ page }) =>
{
  const { board, svg, report, button } = await open(page, "clean");
  await button.click();
  await expect(report).toContainText("No problems found");
  await page.keyboard.press("Escape");
  await board.getByRole("button", { name: "Route", exact: true }).click();
  await svg.locator('[data-package="J1"] [data-pad="1"]').click();
  await expect(button).toBeDisabled();
  await page.keyboard.press("F7");
  await expect(report).toHaveCount(0);
  await expect(board.getByRole("button", { name: "Cancel route" })).toBeVisible();
});
