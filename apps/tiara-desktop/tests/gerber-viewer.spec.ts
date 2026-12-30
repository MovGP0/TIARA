import { expect, test } from "@playwright/test";
import type { Locator, Page } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot } from "../src/types";
import type { GerberLayer } from "../src/gerber/types";

type Reply = "layers" | "cancel" | "error";
/** How the mocked native `export_gerber_layer` answers: a saved basename, a dialog cancel, a failure, or held open until the test finishes it. */
type ExportReply = "saved" | "cancel" | "error" | "hold";
type Point = { x: number; y: number };
type Invocation = { command: string; args?: Record<string, unknown> };

// Copper: a 40 × 20 mm dark plane with a clear 6 mm hole flashed at its centre.
// Outline: four 0.2 mm strokes around (-5, -5)…(45, 25); bounds include the half stroke width.
// Mask: one flash of each remaining aperture kind.
const layers: GerberLayer[] = [
  { name: "board-F_Cu.gbr", geometry: { bounds: { min: { x: 0, y: 0 }, max: { x: 40, y: 20 } }, primitives: [
    { kind: "region", polarity: "dark", points: [{ x: 0, y: 0 }, { x: 40, y: 0 }, { x: 40, y: 20 }, { x: 0, y: 20 }] },
    { kind: "flash", polarity: "clear", position: { x: 20, y: 10 }, aperture: { kind: "circle", diameter: 6 } },
  ] } },
  { name: "board-Edge_Cuts.gm1", geometry: { bounds: { min: { x: -5.1, y: -5.1 }, max: { x: 45.1, y: 25.1 } }, primitives: [
    { kind: "stroke", polarity: "dark", start: { x: -5, y: -5 }, end: { x: 45, y: -5 }, width: 0.2 },
    { kind: "stroke", polarity: "dark", start: { x: 45, y: -5 }, end: { x: 45, y: 25 }, width: 0.2 },
    { kind: "stroke", polarity: "dark", start: { x: 45, y: 25 }, end: { x: -5, y: 25 }, width: 0.2 },
    { kind: "stroke", polarity: "dark", start: { x: -5, y: 25 }, end: { x: -5, y: -5 }, width: 0.2 },
  ] } },
  { name: "board-F_Mask.gts", geometry: { bounds: { min: { x: 3.5, y: 4 }, max: { x: 37, y: 16.5 } }, primitives: [
    { kind: "flash", polarity: "dark", position: { x: 5, y: 5 }, aperture: { kind: "rectangle", width: 2, height: 2 } },
    { kind: "flash", polarity: "dark", position: { x: 35, y: 15 }, aperture: { kind: "obround", width: 4, height: 2 } },
    { kind: "flash", polarity: "dark", position: { x: 5, y: 15 }, aperture: { kind: "polygon", diameter: 3, vertices: 6, rotation_degrees: 0 } },
  ] } },
];

async function start(page: Page, reply: Reply, selection = layers)
{
  await mockTauri(page, ({ empty, analysis, layers, reply }) =>
  {
    const calls: string[] = [];
    const invocations: { command: string; args?: Record<string, unknown> }[] = [];
    let sessions = 0;
    const state = window as unknown as { __gerberReply: string; __exportReply: string; __finishExport?: (saved: string | null) => void };
    Object.assign(window, { isTauri: true, __gerberCalls: calls, __gerberInvocations: invocations, __gerberReply: reply, __exportReply: "saved",
      __TAURI_INTERNALS__: { invoke: async (command: string, args?: Record<string, unknown>) =>
      {
        calls.push(command);
        if (command.includes("gerber")) { invocations.push({ command, args: args && JSON.parse(JSON.stringify(args)) }); }
        if (command === "analysis_status") { return analysis; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "open_gerber_layers")
        {
          if (state.__gerberReply === "cancel") { return null; }
          if (state.__gerberReply === "error") { throw new Error("Unsupported aperture macro in board-B_Cu.gbr"); }
          return { session: "gerber-session-" + ++sessions, layers: structuredClone(layers) };
        }
        if (command === "close_gerber_layers") { return null; }
        if (command === "export_gerber_layer")
        {
          if (state.__exportReply === "cancel") { return null; }
          if (state.__exportReply === "error") { throw new Error("Access is denied: D:\\boards\\locked.gbr"); }
          if (state.__exportReply === "hold") { return new Promise((resolve) => { state.__finishExport = resolve; }); }
          return "board-copy.gbr";
        }
        return structuredClone(empty);
      } } });
  }, { empty: emptySnapshot, analysis: emptyAnalysis, layers: selection, reply });
  await page.goto("/");
}

// Interactive-mode status polling is independent of the viewer, so it is left out of the command log.
const calls = async (page: Page) => (await page.evaluate(() => (window as unknown as { __gerberCalls: string[] }).__gerberCalls.slice()))
  .filter((command) => !command.startsWith("interactive_"));
/** Gerber commands with the arguments the renderer sent. */
const gerberInvocations = (page: Page) => page.evaluate(() => (window as unknown as { __gerberInvocations: Invocation[] }).__gerberInvocations.slice());
const exportCalls = async (page: Page) => (await gerberInvocations(page)).filter((call) => call.command === "export_gerber_layer");
const setExportReply = (page: Page, reply: ExportReply) => page.evaluate((value) => Object.assign(window, { __exportReply: value }), reply);

function locate(page: Page)
{
  const viewer = page.getByRole("region", { name: "Gerber Viewer", exact: true });
  return {
    open: page.getByRole("button", { name: "Open Gerber", exact: true }),
    viewer,
    artwork: viewer.getByRole("img", { name: /^Gerber artwork/ }),
    stage: viewer.locator("[data-gerber-stage]"),
    layer: (name: string) => viewer.getByRole("checkbox", { name, exact: true }),
    swatch: (name: string) => viewer.locator("li", { has: page.getByRole("checkbox", { name, exact: true }) }).locator("[data-gerber-swatch]"),
    zoom: viewer.locator('output[aria-label="Zoom"]'),
    cursor: viewer.locator('output[aria-label="Cursor position"]'),
    extent: viewer.locator('output[aria-label="Artwork extent"]'),
    exportLayer: viewer.getByRole("combobox", { name: "Layer to export" }),
    exportGerber: viewer.getByRole("button", { name: "Export Gerber…", exact: true }),
    confirmation: viewer.getByRole("region", { name: "Export one layer as Gerber" }),
    confirmExport: viewer.getByRole("button", { name: /^Export(…|ing…)$/ }),
    close: viewer.getByRole("button", { name: "Close", exact: true }),
    tab: page.getByRole("tab", { name: "Gerber Viewer", exact: true }),
    closeTab: page.getByRole("button", { name: "Close Gerber Viewer", exact: true }),
  };
}

interface Mapping { scale: number; offsetX: number; offsetY: number; width: number; height: number }

async function mapping(artwork: Locator): Promise<Mapping>
{
  return artwork.evaluate((canvas: HTMLCanvasElement) => ({ scale: Number(canvas.dataset.scale), offsetX: Number(canvas.dataset.offsetX),
    offsetY: Number(canvas.dataset.offsetY), width: canvas.clientWidth, height: canvas.clientHeight }));
}

/** RGBA of the composited canvas pixel under an artwork point in millimetres. */
async function pixel(artwork: Locator, at: Point): Promise<number[]>
{
  return artwork.evaluate((canvas: HTMLCanvasElement, point) =>
  {
    const scale = Number(canvas.dataset.scale); const ratio = canvas.width / canvas.clientWidth;
    const x = Math.floor((Number(canvas.dataset.offsetX) + point.x * scale) * ratio);
    const y = Math.floor((Number(canvas.dataset.offsetY) - point.y * scale) * ratio);
    return [...canvas.getContext("2d")!.getImageData(x, y, 1, 1).data];
  }, at);
}
const alpha = async (artwork: Locator, at: Point) => (await pixel(artwork, at))[3];

function cursorPoint(text: string | null): Point
{
  const match = /^X (-?\d+\.\d{3}) mm · Y (-?\d+\.\d{3}) mm$/.exec(text ?? "");
  expect(match, `cursor readout "${text}"`).not.toBeNull();
  return { x: Number(match![1]), y: Number(match![2]) };
}

test("Open Gerber shows every layer fitted with names, swatches, extent and polarity-correct artwork", async ({ page }) =>
{
  await start(page, "layers");
  const ui = locate(page);
  await expect(ui.open).toBeEnabled();
  const before = (await calls(page)).length;
  await ui.open.click();
  await expect(ui.viewer).toBeVisible();
  expect((await calls(page)).slice(before)).toEqual(["open_gerber_layers"]);

  for (const name of ["board-F_Cu.gbr", "board-Edge_Cuts.gm1", "board-F_Mask.gts"]) { await expect(ui.layer(name)).toBeChecked(); }
  const swatches = await Promise.all(layers.map((layer) => ui.swatch(layer.name).evaluate((element) => getComputedStyle(element).backgroundColor)));
  expect(new Set(swatches).size).toBe(3);
  await expect(ui.artwork).toHaveAccessibleName("Gerber artwork, 3 of 3 layers visible");
  await expect(ui.extent).toHaveText("50.200 mm × 30.200 mm");
  await expect(ui.zoom).toHaveText("100%");

  // Union of all layer bounds is (-5.1, -5.1)…(45.1, 25.1): centred, larger relative side filling the stage less 24 px per side.
  const fit = await mapping(ui.artwork);
  const scale = Math.min((fit.width - 48) / 50.2, (fit.height - 48) / 30.2);
  expect(fit.scale).toBeCloseTo(scale, 6);
  expect(fit.offsetX).toBeCloseTo(fit.width / 2 - 20 * scale, 6);
  expect(fit.offsetY).toBeCloseTo(fit.height / 2 + 10 * scale, 6);

  // Copper is painted in its swatch colour; the clear flash erases only inside its 3 mm radius.
  await expect.poll(() => alpha(ui.artwork, { x: 10, y: 10 })).toBeGreaterThan(0);
  const copper = await pixel(ui.artwork, { x: 10, y: 10 });
  const swatch = swatches[0].match(/\d+/g)!.map(Number);
  for (let channel = 0; channel < 3; channel++) { expect(Math.abs(copper[channel] - swatch[channel])).toBeLessThanOrEqual(3); }
  expect(copper[3]).toBeLessThan(255);
  expect(await alpha(ui.artwork, { x: 20, y: 10 })).toBe(0);
  expect(await alpha(ui.artwork, { x: 22, y: 10 })).toBe(0);
  expect(await alpha(ui.artwork, { x: 24, y: 10 })).toBeGreaterThan(0);
  // A 0.2 mm outline stroke covers its centre line but not a point 1 mm away.
  expect(await alpha(ui.artwork, { x: 20, y: -5 })).toBeGreaterThan(0);
  expect(await alpha(ui.artwork, { x: 20, y: -4 })).toBe(0);

  // Hide copper so the mask apertures are measured alone.
  await ui.layer("board-F_Cu.gbr").uncheck();
  await expect(ui.artwork).toHaveAccessibleName("Gerber artwork, 2 of 3 layers visible");
  await expect.poll(() => alpha(ui.artwork, { x: 10, y: 10 })).toBe(0);
  expect(await alpha(ui.artwork, { x: 5.9, y: 5.9 })).toBeGreaterThan(0);   // rectangle corner
  expect(await alpha(ui.artwork, { x: 36.7, y: 15 })).toBeGreaterThan(0);   // obround end cap
  expect(await alpha(ui.artwork, { x: 36.9, y: 15.9 })).toBe(0);            // outside the rounded corner
  expect(await alpha(ui.artwork, { x: 6.2, y: 15 })).toBeGreaterThan(0);    // hexagon vertex at 0°
  expect(await alpha(ui.artwork, { x: 5, y: 16.45 })).toBe(0);              // above the flat top edge (1.299 mm)
  await ui.layer("board-Edge_Cuts.gm1").uncheck();
  await expect.poll(() => alpha(ui.artwork, { x: 20, y: -5 })).toBe(0);
  await ui.layer("board-F_Cu.gbr").check();
  await expect.poll(() => alpha(ui.artwork, { x: 10, y: 10 })).toBeGreaterThan(0);
  await expect(ui.artwork).toHaveAccessibleName("Gerber artwork, 2 of 3 layers visible");
});

test("Gerber view zooms about the pointer, pans, fits and reports the cursor in millimetres", async ({ page }) =>
{
  await start(page, "layers");
  const ui = locate(page);
  await ui.open.click();
  await expect(ui.zoom).toHaveText("100%");
  const fit = await mapping(ui.artwork);
  const box = (await ui.artwork.boundingBox())!;

  const target = { x: 10, y: 5 };
  await page.mouse.move(box.x + fit.offsetX + target.x * fit.scale, box.y + fit.offsetY - target.y * fit.scale);
  await expect(ui.cursor).toHaveText(/^X -?\d/);
  const shown = cursorPoint(await ui.cursor.textContent());
  expect(Math.abs(shown.x - target.x)).toBeLessThanOrEqual(1 / fit.scale);
  expect(Math.abs(shown.y - target.y)).toBeLessThanOrEqual(1 / fit.scale);

  await ui.viewer.getByRole("button", { name: "Zoom in" }).click();
  await expect(ui.zoom).toHaveText("125%");
  expect((await mapping(ui.artwork)).scale).toBeCloseTo(fit.scale * 1.25, 6);
  await ui.viewer.getByRole("button", { name: "Zoom in" }).click();
  await expect(ui.zoom).toHaveText("156%");
  await ui.viewer.getByRole("button", { name: "Zoom out" }).click();
  await expect(ui.zoom).toHaveText("125%");
  await expect(ui.viewer.getByRole("button", { name: "Fit artwork" })).toHaveAttribute("aria-pressed", "false");
  await ui.viewer.getByRole("button", { name: "Fit artwork" }).click();
  await expect(ui.zoom).toHaveText("100%");
  await expect(ui.viewer.getByRole("button", { name: "Fit artwork" })).toHaveAttribute("aria-pressed", "true");
  expect(await mapping(ui.artwork)).toEqual(fit);

  // One wheel notch zooms in one step and keeps the artwork point under the pointer in place.
  const pointer = { x: 200, y: 150 };
  const under = (view: Mapping) => ({ x: (pointer.x - view.offsetX) / view.scale, y: (view.offsetY - pointer.y) / view.scale });
  await page.mouse.move(box.x + pointer.x, box.y + pointer.y);
  await page.mouse.wheel(0, -100);
  await expect(ui.zoom).toHaveText("125%");
  const zoomed = await mapping(ui.artwork);
  expect(under(zoomed).x).toBeCloseTo(under(fit).x, 6);
  expect(under(zoomed).y).toBeCloseTo(under(fit).y, 6);

  // Dragging moves the artwork with the pointer without changing zoom.
  await page.mouse.down();
  await page.mouse.move(box.x + pointer.x + 60, box.y + pointer.y - 30, { steps: 4 });
  await page.mouse.up();
  await expect.poll(async () => (await mapping(ui.artwork)).offsetX).toBeCloseTo(zoomed.offsetX + 60, 6);
  const panned = await mapping(ui.artwork);
  expect(panned.scale).toBeCloseTo(zoomed.scale, 9);
  expect(panned.offsetX).toBeCloseTo(zoomed.offsetX + 60, 6);
  expect(panned.offsetY).toBeCloseTo(zoomed.offsetY - 30, 6);
  await expect(ui.zoom).toHaveText("125%");

  // Keyboard: 0 fits, + zooms about the centre, arrows pan by whole steps.
  await ui.stage.focus();
  await page.keyboard.press("0");
  await expect(ui.zoom).toHaveText("100%");
  await page.keyboard.press("+");
  await expect(ui.zoom).toHaveText("125%");
  const keyed = await mapping(ui.artwork);
  await page.keyboard.press("ArrowRight");
  await expect.poll(async () => (await mapping(ui.artwork)).offsetX).toBeCloseTo(keyed.offsetX - 48, 6);
});

test("Gerber zoom, pan, layers and export choice survive switching and splitting tabs", async ({ page }) =>
{
  await start(page, "layers");
  const ui = locate(page);
  const circuit = page.getByRole("tab", { name: "Untitled circuit" });
  await ui.open.click();
  await expect(ui.tab).toHaveAttribute("aria-selected", "true");
  await expect(ui.stage).toBeFocused();
  await page.keyboard.press("+");
  await page.keyboard.press("ArrowRight");
  await expect(ui.zoom).toHaveText("125%");
  await ui.layer(layers[1].name).uncheck();
  await ui.exportLayer.selectOption({ label: layers[2].name });
  const center = (view: Mapping) => ({
    x: (view.width / 2 - view.offsetX) / view.scale, y: (view.offsetY - view.height / 2) / view.scale,
  });
  const before = center(await mapping(ui.artwork));
  await circuit.click();
  await expect(ui.viewer).toBeHidden();
  await expect(page.locator(".gerber-viewer")).toHaveCount(1);
  await ui.tab.click();
  await expect(ui.stage).toBeFocused();
  await expect(ui.layer(layers[1].name)).not.toBeChecked();
  await expect(ui.exportLayer).toHaveValue("2");
  await expect(ui.zoom).toHaveText("125%");
  await ui.tab.click({ button: "right" });
  await page.getByRole("menuitem", { name: "Split right" }).click();
  await expect(page.getByRole("separator", { name: "Resize editor groups" })).toBeVisible();
  await expect(ui.viewer).toBeVisible();
  await expect(ui.zoom).toHaveText("125%");
  await expect.poll(async () => center(await mapping(ui.artwork)).x).toBeCloseTo(before.x, 6);
  await expect.poll(async () => center(await mapping(ui.artwork)).y).toBeCloseTo(before.y, 6);
  await expect(ui.layer(layers[1].name)).not.toBeChecked();
  await expect(ui.exportLayer).toHaveValue("2");
  expect(await ui.viewer.evaluate(node => node.scrollWidth <= node.clientWidth)).toBe(true);
  expect((await gerberInvocations(page)).map(call => call.command)).toEqual(["open_gerber_layers"]);
  await ui.stage.focus();
  await page.keyboard.press("Control+w");
  await expect(ui.tab).toHaveCount(0);
  await expect(circuit).toHaveAttribute("aria-selected", "true");
  await expect.poll(async () => (await gerberInvocations(page)).map(call => call.command))
    .toEqual(["open_gerber_layers", "close_gerber_layers"]);
});

test("Gerber viewer closes with Escape, the tab button and Close, releasing each native session without touching the circuit", async ({ page }) =>
{
  await start(page, "layers");
  const ui = locate(page);
  const tab = page.getByRole("tab", { name: "Untitled circuit", selected: true });
  const tabName = await tab.textContent();

  await ui.open.click();
  await expect(ui.viewer).toBeVisible();
  const opened = (await calls(page)).length;
  await page.keyboard.press("Escape");
  await expect(ui.viewer).toHaveCount(0);

  await ui.open.click();
  await ui.closeTab.click();
  await expect(ui.viewer).toHaveCount(0);

  await ui.open.click();
  await ui.close.click();
  await expect(ui.viewer).toHaveCount(0);

  const expected = ["close_gerber_layers", "open_gerber_layers", "close_gerber_layers", "open_gerber_layers", "close_gerber_layers"];
  await expect.poll(async () => (await calls(page)).slice(opened)).toEqual(expected);
  // Each close names the session its own open returned.
  expect((await gerberInvocations(page)).filter((call) => call.command === "close_gerber_layers")).toEqual([1, 2, 3].map((session) =>
    ({ command: "close_gerber_layers", args: { session: "gerber-session-" + session } })));
  expect(await exportCalls(page)).toEqual([]);
  await expect(tab).toHaveText(tabName ?? "");
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("cancelling Open Gerber shows nothing and a native error is reported without opening the viewer", async ({ page }) =>
{
  await start(page, "cancel");
  const ui = locate(page);
  await ui.open.click();
  await expect.poll(async () => (await calls(page)).filter((command) => command === "open_gerber_layers").length).toBe(1);
  await expect(ui.open).toBeEnabled();
  await expect(ui.viewer).toHaveCount(0);
  await expect(page.getByRole("alert")).toHaveCount(0);

  await page.evaluate(() => Object.assign(window, { __gerberReply: "error" }));
  await ui.open.click();
  await expect(page.getByRole("alert")).toContainText("Unsupported aperture macro in board-B_Cu.gbr");
  await expect(ui.viewer).toHaveCount(0);
  await expect(ui.open).toBeEnabled();
  // Neither a cancelled nor a failed open has a session to release.
  expect(await calls(page)).not.toContain("close_gerber_layers");
});

test("job layers show polarity and registered drill hits and slots, with solo and restore", async ({ page }) =>
{
  await start(page, "layers", [
    { ...layers[0], function: "Soldermask,Top", polarity: "negative" },
    { name: "vias.drl", kind: "drill", geometry: {
      bounds: { min: { x: 19, y: 9 }, max: { x: 29, y: 11 } },
      primitives: [
        { kind: "flash", polarity: "dark", position: { x: 20, y: 10 }, aperture: { kind: "circle", diameter: 2 } },
        { kind: "stroke", polarity: "dark", start: { x: 25, y: 10 }, end: { x: 28, y: 10 }, width: 2 },
      ],
    } },
  ]);
  const ui = locate(page);
  await ui.open.click();
  const mask = ui.layer(layers[0].name);
  await expect(mask).toHaveAccessibleDescription("Soldermask · Top · Negative film · openings shown");
  await expect(ui.layer("vias.drl")).toHaveAccessibleDescription("1 hole · 1 slot");
  const original = await mapping(ui.artwork);
  await ui.viewer.getByRole("button", { name: "Isolate vias.drl" }).click();
  await expect(mask).not.toBeChecked();
  await expect.poll(() => alpha(ui.artwork, { x: 10, y: 10 })).toBe(0);
  expect(await alpha(ui.artwork, { x: 20, y: 10 })).toBeGreaterThan(0);
  expect(await alpha(ui.artwork, { x: 26, y: 10 })).toBeGreaterThan(0);
  expect(await alpha(ui.artwork, { x: 22, y: 10 })).toBe(0);
  await ui.viewer.getByRole("button", { name: "Show all" }).click();
  await expect(mask).toBeChecked();
  await expect.poll(() => alpha(ui.artwork, { x: 10, y: 10 })).toBeGreaterThan(0);
  expect(await mapping(ui.artwork)).toEqual(original);
});

test("Export Gerber… sends only the session and the chosen layer index, after an explicit confirmation", async ({ page }) =>
{
  await start(page, "layers");
  const ui = locate(page);
  await ui.open.click();

  // The picker sits in the footer, apart from the visibility list, and starts with no layer chosen.
  await expect(ui.viewer.locator(".gerber-layers").getByRole("combobox")).toHaveCount(0);
  await expect(ui.viewer.locator("footer").getByRole("combobox", { name: "Layer to export" })).toBeVisible();
  await expect(ui.exportLayer).toHaveValue("");
  await expect(ui.exportLayer.locator("option:not([disabled])")).toHaveText(layers.map((layer) => layer.name));
  await expect(ui.exportGerber).toBeDisabled();

  await ui.exportLayer.selectOption({ label: "board-Edge_Cuts.gm1" });
  await expect(ui.exportGerber).toBeEnabled();
  // Choosing a layer to export leaves visibility alone.
  for (const layer of layers) { await expect(ui.layer(layer.name)).toBeChecked(); }
  await expect(ui.artwork).toHaveAccessibleName("Gerber artwork, 3 of 3 layers visible");

  await ui.exportGerber.click();
  await expect(ui.confirmation).toBeVisible();
  await expect(ui.confirmation).toBeFocused();
  await expect(ui.confirmation).toContainText("board-Edge_Cuts.gm1");
  await expect(ui.confirmation).toHaveAccessibleDescription(
    /Geometry only\..*millimetres.*Arcs are approximated.*omits metadata.*film polarity.*Dark and clear objects retain their plotted order/);
  await expect(ui.exportGerber).toBeDisabled();
  await expect(ui.exportLayer).toBeDisabled();
  expect(await exportCalls(page)).toEqual([]);

  // Cancel in the confirmation writes nothing and returns to the picker.
  await ui.confirmation.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(ui.confirmation).toHaveCount(0);
  await expect(ui.exportGerber).toBeFocused();
  await expect(ui.viewer.getByRole("status", { name: "Export result" })).toHaveCount(0);

  // Escape dismisses only the confirmation, not the viewer.
  await ui.exportGerber.click();
  await expect(ui.confirmation).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(ui.confirmation).toHaveCount(0);
  await expect(ui.viewer).toBeVisible();
  await expect(ui.exportGerber).toBeFocused();
  expect(await exportCalls(page)).toEqual([]);

  await ui.exportGerber.click();
  await ui.confirmExport.click();
  await expect(ui.viewer.getByRole("status", { name: "Export result" })).toHaveText("Exported board-Edge_Cuts.gm1 as board-copy.gbr.");
  await expect(ui.confirmation).toHaveCount(0);
  await expect(ui.exportGerber).toBeFocused();
  // Zero-based index of the chosen layer and the session from open: no path and no geometry.
  expect(await exportCalls(page)).toEqual([{ command: "export_gerber_layer", args: { session: "gerber-session-1", index: 1 } }]);
  await expect(ui.viewer.getByRole("alert")).toHaveCount(0);
  await expect(ui.viewer).toBeVisible();
  expect(await calls(page)).not.toContain("close_gerber_layers");
});

test("a cancelled native save and a failed export are reported inline and the viewer stays usable", async ({ page }) =>
{
  await start(page, "layers");
  const ui = locate(page);
  await ui.open.click();

  await setExportReply(page, "cancel");
  await ui.exportLayer.selectOption({ label: "board-F_Cu.gbr" });
  await ui.exportGerber.click();
  await ui.confirmExport.click();
  await expect(ui.viewer.getByRole("status", { name: "Export result" })).toHaveText("Export cancelled. No file was written for board-F_Cu.gbr.");
  await expect(ui.viewer.getByRole("alert")).toHaveCount(0);
  await expect(ui.exportGerber).toBeEnabled();

  await setExportReply(page, "error");
  await ui.exportGerber.click();
  // A new attempt clears the previous outcome.
  await expect(ui.viewer.getByRole("status", { name: "Export result" })).toHaveCount(0);
  await ui.confirmExport.click();
  const alert = ui.viewer.getByRole("alert");
  await expect(alert).toContainText("Could not export board-F_Cu.gbr:");
  await expect(alert).toContainText("Access is denied: D:\\boards\\locked.gbr");
  await expect(ui.viewer.getByRole("status", { name: "Export result" })).toHaveCount(0);
  await expect(ui.viewer).toBeVisible();
  await expect(ui.exportGerber).toBeFocused();
  // The workbench shows no error of its own for an export the viewer reported.
  await expect(page.getByRole("alert")).toHaveCount(1);

  // Choosing another layer clears the error; the next export succeeds.
  await ui.exportLayer.selectOption({ label: "board-F_Mask.gts" });
  await expect(alert).toHaveCount(0);
  await setExportReply(page, "saved");
  await ui.exportGerber.click();
  await ui.confirmExport.click();
  await expect(ui.viewer.getByRole("status", { name: "Export result" })).toHaveText("Exported board-F_Mask.gts as board-copy.gbr.");
  expect((await exportCalls(page)).map((call) => call.args)).toEqual([0, 0, 2].map((index) => ({ session: "gerber-session-1", index })));
});

test("while the native save dialog is open the viewer cannot close and the export cannot be submitted twice", async ({ page }) =>
{
  await start(page, "layers");
  const ui = locate(page);
  await ui.open.click();
  await setExportReply(page, "hold");
  await ui.exportLayer.selectOption({ label: "board-F_Cu.gbr" });
  await ui.exportGerber.click();
  await ui.confirmExport.click();

  await expect(ui.confirmExport).toHaveText("Exporting…");
  await expect(ui.confirmExport).toBeDisabled();
  await expect(ui.confirmation.getByRole("button", { name: "Cancel", exact: true })).toBeDisabled();
  await expect(ui.confirmation.getByRole("status")).toHaveText("Waiting for the save dialog…");
  await expect(ui.viewer).toHaveAttribute("aria-busy", "true");
  for (const control of [ui.close, ui.closeTab, ui.exportLayer, ui.exportGerber]) { await expect(control).toBeDisabled(); }

  // Both tab close paths and shortcuts are refused while the save is pending.
  await page.keyboard.press("Escape");
  await page.keyboard.press("Escape");
  await page.keyboard.press("Enter");
  await page.keyboard.press("Control+w");
  await ui.closeTab.dispatchEvent("click");
  await ui.confirmExport.dispatchEvent("click");
  await expect(ui.viewer).toBeVisible();
  await expect(ui.confirmation).toBeVisible();
  expect(await exportCalls(page)).toHaveLength(1);
  expect(await calls(page)).not.toContain("close_gerber_layers");

  await page.evaluate(() => (window as unknown as { __finishExport: (saved: string | null) => void }).__finishExport("board-F_Cu-film.gbr"));
  await expect(ui.viewer.getByRole("status", { name: "Export result" })).toHaveText("Exported board-F_Cu.gbr as board-F_Cu-film.gbr.");
  await expect(ui.viewer).not.toHaveAttribute("aria-busy", /.*/);
  await expect(ui.close).toBeEnabled();
  await expect(ui.closeTab).toBeEnabled();
  await expect(ui.exportGerber).toBeFocused();
  expect(await exportCalls(page)).toHaveLength(1);

  await page.keyboard.press("Escape");
  await expect(ui.viewer).toHaveCount(0);
  await expect.poll(async () => (await calls(page)).filter((command) => command === "close_gerber_layers")).toHaveLength(1);
});

test("long layer names keep the export picker and confirmation inside the viewer, and drill layers are marked", async ({ page }) =>
{
  const long = "panel-" + "very-long-fabrication-output-layer-name-".repeat(8) + "F_Cu.gbr";
  await start(page, "layers", [
    { ...layers[0], name: long },
    { name: "vias.drl", kind: "drill", geometry: {
      bounds: { min: { x: 19, y: 9 }, max: { x: 21, y: 11 } },
      primitives: [{ kind: "flash", polarity: "dark", position: { x: 20, y: 10 }, aperture: { kind: "circle", diameter: 2 } }],
    } },
  ]);
  const ui = locate(page);
  await ui.open.click();
  await expect(ui.exportLayer.locator("option:not([disabled])")).toHaveText([long, "vias.drl (drill)"]);

  await ui.exportLayer.selectOption({ label: long });
  await expect(ui.exportLayer).toHaveAttribute("title", long);
  expect((await ui.exportLayer.boundingBox())!.width).toBeLessThanOrEqual(221);
  const footer = ui.viewer.locator("footer");
  expect(await footer.evaluate((element) => element.scrollWidth <= element.clientWidth)).toBe(true);
  for (const control of [ui.exportGerber, ui.close]) { await expect(control).toBeInViewport({ ratio: 1 }); }

  await ui.exportGerber.click();
  await expect(ui.confirmation).toContainText(long);
  expect(await ui.confirmation.evaluate((element) => element.scrollWidth <= element.clientWidth)).toBe(true);
  for (const control of [ui.confirmExport, ui.confirmation.getByRole("button", { name: "Cancel", exact: true }), ui.close]) { await expect(control).toBeInViewport({ ratio: 1 }); }
  await expect(ui.confirmation).not.toHaveAttribute("data-drill", /.*/);
  await ui.confirmation.getByRole("button", { name: "Cancel", exact: true }).click();

  await ui.exportLayer.selectOption({ label: "vias.drl (drill)" });
  await ui.exportGerber.click();
  await expect(ui.confirmation).toHaveAttribute("data-drill", "true");
  await expect(ui.confirmation).toContainText("Drill marks become artwork. A drilling machine needs the original drill file.");
  await ui.confirmExport.click();
  await expect(ui.viewer.getByRole("status", { name: "Export result" })).toHaveText("Exported vias.drl as board-copy.gbr.");
  expect((await exportCalls(page)).map((call) => call.args)).toEqual([{ session: "gerber-session-1", index: 1 }]);
});
