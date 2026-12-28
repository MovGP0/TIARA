import { expect, test } from "@playwright/test";
import { join } from "node:path";
import type { Locator, Page } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import type { AnalysisRun } from "../src/analysis";
import type { DrawingKind, PlotPen } from "../src/analysis-results/presentation";
import tauriConfig from "../src-tauri/tauri.conf.json" with { type: "json" };
import { mockTauri } from "./fixtures/tauri";

interface ClipboardImage
{
  width: number;
  height: number;
  corner: number[];
  colors: Record<string, number>;
  svg: string;
}

async function openPhasorWorkbench(page: Page, url = "/")
{
  await mockTauri(page, (empty) =>
  {
    const snapshot = { ...empty, documentId: "rc", interactiveOwner: "rc:1", format: "tsc", access: "edit", parts: [
      { id: 1, kind: "VG", label: "VG1", value: "", at: { x: 12, y: 12 }, rotation: "None", mirrored: false, hidden: false, locked: false, pins: [] },
    ] };
    const results: AnalysisRun[] = [];
    const calls: string[] = [];
    const images: ClipboardImage[] = [];
    let active: AnalysisRun | null = null;
    let refused = false;
    let clipboardBusy = false;
    let style = 1;
    const pens: Record<DrawingKind, PlotPen> = {
      line: { color: "#0000ff", lineStyle: "solid", lineWidth: 2 },
      circle: { color: "#0000ff", lineStyle: "solid", lineWidth: 2 },
    };
    const help: string[] = [];
    const status = () => ({ sources: ["VG1"], canRepeat: !!active, result: active, helpAvailable: true,
      pages: results.map(({ id, title, summary }, index) => ({ id, title, name: `Phasor ${index + 1}`, summary })) });
    Object.assign(window, { isTauri: true, __requests: calls, __help: help, __refuse: () => { refused = true; },
      __clipboardImages: images, __failImageCopy: () => { clipboardBusy = true; }, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        if (command === "analysis_status") { return status(); }
        if (command === "interactive_status") { return { owner: snapshot.interactiveOwner, epoch: "1", mode: "dc", page: null, running: false, busy: false, session: null, notice: null, analysis: status() }; }
        if (command === "result_defaults") { return { curveWidth: 0, vectorStyle: style }; }
        if (command === "validate_result_print")
        {
          Object.assign(window, { __requestedPage: args });
          return;
        }
        if (command === "copy_result_image")
        {
          if (clipboardBusy) { clipboardBusy = false; throw new Error("The system clipboard is busy."); }
          if (!(args instanceof Uint8Array)) { throw new Error("Expected the binary image frame."); }
          const bytes = new DataView(args.buffer, args.byteOffset, args.byteLength);
          const width = bytes.getUint32(0, true);
          const height = bytes.getUint32(4, true);
          const bitmapEnd = 8 + width * height * 4;
          if (args.length <= bitmapEnd) { throw new Error("The clipboard frame must contain vector artwork after the bitmap."); }
          const svg = new TextDecoder("utf-8", { fatal: true }).decode(args.subarray(bitmapEnd));
          if (new DOMParser().parseFromString(svg, "image/svg+xml").documentElement.localName !== "svg")
          {
            throw new Error("The clipboard artwork is not SVG.");
          }
          const colors: Record<string, number> = {};
          for (let offset = 8; offset < bitmapEnd; offset += 4)
          {
            const rgb = (args[offset] << 16 | args[offset + 1] << 8 | args[offset + 2]).toString(16).padStart(6, "0");
            colors[rgb] = (colors[rgb] ?? 0) + 1;
          }
          images.push({ width, height, corner: Array.from(args.slice(8, 12)), colors, svg });
          return;
        }
        if (command === "prepare_result_text")
        {
          const { body } = args.draft as { body: string };
          return { lines: body.split("\n").map((value) => [{ type: "text", value }]), fractionDistance: 1, lineHeight: 1.2,
            exponentSize: 0.65, exponentOverlap: 0.4, indexSize: 0.65, indexOverlap: 0.4, specialOverlap: 0.4 };
        }
        if (command === "result_drawing_pen") { return pens[args.kind as DrawingKind]; }
        if (command === "change_result_drawing_pen")
        {
          const { kind, pen } = args as { kind: DrawingKind; pen: PlotPen };
          pens[kind] = pen;
          return pen;
        }
        if (command === "change_result_defaults")
        {
          style = (args.change as { value: number }).value;
          return { curveWidth: 0, vectorStyle: style };
        }
        if (command === "help_phasor_vector") { help.push(command); return; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "change_result_page")
        {
          const action = args.action as { id: string };
          active = results.find((result) => result.id === action.id) ?? null;
          return status();
        }
        if (command === "analysis_run")
        {
          const { type } = args.request as { type: string };
          calls.push(type);
          if (refused) { throw new Error("VG1: the generator is not sinusoidal."); }
          active = { id: String(results.length + 1), title: "Phasor Diagram", summary: "50 Hz · Cosine basis",
            engine: "Built-in solver", domain: "frequency", table: { columns: ["frequency"], rows: [[50]] }, plots: [],
            phasorDiagram: { frequency: 50, basis: "cosine", vectors: [
              { name: "Vgen", unit: "V", real: 1, imaginary: 0, amplitude: 1, phase: 0 },
              { name: "Cout", unit: "V", real: 0.5, imaginary: -0.5, amplitude: Math.SQRT1_2, phase: -45 },
              { name: "Rout", unit: "V", real: 0.5, imaginary: 0.5, amplitude: Math.SQRT1_2, phase: 45 },
            ] } };
          results.push(active);
          return active;
        }
        return structuredClone(snapshot);
      },
    } });
  }, emptySnapshot);
  await page.goto(url);

  async function diagramCommand()
  {
    await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
    await page.locator('[data-command-id="ACAnalysis"]').hover();
    await page.getByRole("menuitem", { name: "Phasor Diagram", exact: true }).click();
  }
  await diagramCommand();
  return diagramCommand;
}

async function midpoint(vector: Locator)
{
  return vector.locator("line.phasor-hit-target").evaluate((segment) =>
  {
    const line = segment as SVGLineElement;
    const middle = new DOMPoint((line.x1.baseVal.value + line.x2.baseVal.value) / 2, (line.y1.baseVal.value + line.y2.baseVal.value) / 2);
    return middle.matrixTransform(line.getScreenCTM()!).toJSON();
  });
}

test("Phasor Diagram plots named vectors, snaps their endpoints, and preserves each result page", async ({ page }) =>
{
  const diagramCommand = await openPhasorWorkbench(page);
  const results = page.getByRole("dialog", { name: "Analysis results" });
  const diagram = results.getByRole("figure", { name: "Phasor Diagram" });
  const rout = diagram.getByRole("group", { name: /^Rout / });
  const cout = diagram.getByRole("group", { name: /^Cout / });
  const vgen = diagram.getByRole("group", { name: /^Vgen / });
  const line = (vector: typeof rout) => vector.locator("line.phasor-stroke");
  await expect(diagram.getByRole("status")).toContainText("50 Hz");
  await rout.focus();
  await expect(diagram.getByRole("status")).toContainText("Rout · 0.7071068 V · 45°");

  const drag = await line(rout).evaluate((segment) =>
  {
    const svg = (segment as SVGLineElement).ownerSVGElement!;
    const matrix = svg.getScreenCTM()!;
    const coordinates = (selector: string, endpoint: number) =>
    {
      const line = svg.querySelector<SVGLineElement>(`[data-vector-index="${selector}"] .phasor-stroke`)!;
      return [Number(line.getAttribute(`x${endpoint}`)), Number(line.getAttribute(`y${endpoint}`))];
    };
    const [x1, y1] = coordinates("2", 1); const [x2, y2] = coordinates("2", 2);
    const [x, y] = coordinates("1", 2);
    const point = (a: number, b: number) => new DOMPoint(a, b).matrixTransform(matrix).toJSON();
    const middle = [(x1 + x2) / 2, (y1 + y2) / 2];
    return { start: point(middle[0], middle[1]), target: point(middle[0] + x - x1 + 4, middle[1] + y - y1 + 4) };
  });
  await page.mouse.move(drag.start.x, drag.start.y);
  await page.mouse.down();
  await page.mouse.move(drag.target.x, drag.target.y, { steps: 5 });
  await page.mouse.up();
  await expect(line(rout)).toHaveAttribute("x1", (await line(cout).getAttribute("x2"))!);
  await expect(line(rout)).toHaveAttribute("y1", (await line(cout).getAttribute("y2"))!);
  await expect(line(rout)).toHaveAttribute("x2", (await line(vgen).getAttribute("x2"))!);

  await results.getByRole("menuitem", { name: "View", exact: true }).click();
  await results.getByText("Display axes", { exact: true }).click();
  await expect(diagram.getByText("Imaginary part", { exact: true })).toHaveCount(0);
  await results.getByRole("tab", { name: "Table", exact: true }).click();
  await expect(results.getByRole("table", { name: "Phasor values" }).getByRole("row", { name: "Rout 0.5 0.5 0.7071068 45° V" })).toBeVisible();
  await results.getByRole("tab", { name: "Curves", exact: true }).click();
  await expect(line(rout)).toHaveAttribute("x1", (await line(cout).getAttribute("x2"))!);
  await results.getByRole("button", { name: "Close Analysis results" }).click();
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.locator('[data-command-id="RunLastSimulation"]').click();
  await expect(results.getByRole("tablist", { name: "Result pages" }).getByRole("tab").nth(1)).toHaveAttribute("aria-selected", "true");
  await expect(diagram.getByText("Imaginary part", { exact: true })).toBeVisible();
  await results.getByRole("tablist", { name: "Result pages" }).getByRole("tab").first().click();
  await expect(diagram.getByText("Imaginary part", { exact: true })).toHaveCount(0);
  await expect(line(rout)).toHaveAttribute("x1", (await line(cout).getAttribute("x2"))!);
  await results.getByRole("button", { name: "Close Analysis results" }).click();
  await page.evaluate(() => (window as unknown as { __refuse(): void }).__refuse());
  await diagramCommand();
  await expect(page.getByRole("alert")).toContainText("VG1: the generator is not sinusoidal.");
  await expect(results).toHaveCount(0);
  expect(await page.evaluate(() => (window as unknown as { __requests: string[] }).__requests)).toEqual(["acPhasor", "repeat", "acPhasor"]);
});

test("vector properties stage pen and angle changes, and labels keep the format chosen when added", async ({ page }) =>
{
  await openPhasorWorkbench(page);
  const results = page.getByRole("dialog", { name: "Analysis results" });
  const diagram = results.getByRole("figure", { name: "Phasor Diagram" });
  const vector = (index: number) => diagram.locator(`[data-vector-index="${index}"]`);
  const properties = page.getByRole("dialog", { name: "Vector properties" });
  const original = await midpoint(vector(1));
  await page.mouse.dblclick(original.x, original.y);
  await expect(properties.getByLabel("Name", { exact: true })).toHaveValue("Cout");
  await properties.getByRole("button", { name: "Help", exact: true }).click();
  expect(await page.evaluate(() => (window as unknown as { __help: string[] }).__help)).toEqual(["help_phasor_vector"]);
  await properties.getByLabel("Name", { exact: true }).fill("Discarded");
  await properties.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(vector(1)).toHaveAccessibleName(/^Cout /);

  await page.mouse.click(original.x, original.y, { button: "right" });
  await page.getByRole("menu", { name: "Vector actions" }).getByRole("menuitem", { name: "Properties..." }).click();
  await properties.getByLabel("Name", { exact: true }).fill("Cap output");
  await properties.getByLabel("Use theme color").uncheck();
  await properties.getByLabel("Color", { exact: true }).fill("#a64655");
  await properties.getByLabel("Line style").selectOption("dash");
  await properties.getByLabel("Line width").selectOption("3");
  await properties.getByRole("radio", { name: "Current", exact: true }).check();
  await properties.getByLabel("Draw to").selectOption({ label: "Vgen" });
  await properties.getByLabel("Which").selectOption("bigger");
  await properties.getByLabel("Radius [px]").fill("0");
  await properties.getByRole("button", { name: "OK", exact: true }).click();
  await expect(properties.getByRole("alert")).toContainText("positive whole number");
  await properties.getByLabel("Radius [px]").fill("48");
  await properties.getByRole("button", { name: "OK", exact: true }).click();
  await expect(properties).toHaveCount(0);
  await expect(vector(1)).toHaveAccessibleName(/^Cap output /);
  await expect(vector(1)).toHaveCSS("color", "rgb(166, 70, 85)");
  const shaft = vector(1).locator("line.phasor-stroke");
  await expect(shaft).toHaveAttribute("stroke-dasharray", "8 4");
  await expect(shaft).toHaveAttribute("stroke-width", "3");
  await expect(shaft).toHaveAttribute("marker-end", /-closed\)$/);
  const arc = diagram.getByRole("img", { name: "Cap output to Vgen, 315°" });
  await expect(arc).toBeVisible();
  const radius = await arc.locator("path").evaluate((path) =>
  {
    const units = Number(path.getAttribute("d")?.match(/ A([^,]+),/)?.[1]);
    return units * (path as SVGPathElement).getScreenCTM()!.a;
  });
  expect(radius).toBeCloseTo(48, 4);
  await vector(1).focus();
  await vector(1).press("ArrowDown");
  await expect(arc).toHaveCount(0);
  await vector(1).press("Home");
  await expect(arc).toBeVisible();

  await vector(1).press("Enter");
  await properties.getByLabel("Draw to").selectOption("-1");
  await properties.getByRole("button", { name: "OK", exact: true }).click();
  await expect(arc).toHaveCount(0);
  await vector(1).press("Enter");
  await expect(properties.getByLabel("Radius [px]")).toHaveValue("48");
  await expect(properties.getByLabel("Which")).toHaveValue("bigger");
  await properties.getByLabel("Draw to").selectOption({ label: "Vgen" });
  await properties.getByRole("radio", { name: "Voltage", exact: true }).check();
  await properties.getByLabel("Which").selectOption("smaller");
  await properties.getByRole("button", { name: "OK", exact: true }).click();
  await expect(diagram.getByRole("img", { name: "Cap output to Vgen, 45°" })).toBeVisible();

  async function setLabelStyle(label: string)
  {
    await results.getByRole("menuitem", { name: "View", exact: true }).click();
    await results.getByText("Vector label style...", { exact: true }).click();
    const setting = page.getByRole("dialog", { name: "Vector label style" });
    await setting.getByRole("radio", { name: label, exact: true }).check();
    await setting.getByRole("button", { name: "OK", exact: true }).click();
    await expect(setting).toHaveCount(0);
  }
  await setLabelStyle("Real + Imaginary");
  const auto = results.getByRole("button", { name: "Auto label", exact: true });
  await auto.click();
  await expect(auto).toHaveAttribute("aria-pressed", "true");
  await diagram.locator("svg").click({ position: { x: 30, y: 30 } });
  await expect(auto).toHaveAttribute("aria-pressed", "true");
  await page.mouse.click(original.x, original.y);
  await expect(auto).toHaveAttribute("aria-pressed", "false");
  await expect(vector(1).locator(".phasor-value-label")).toHaveText("Cap output = (500m − j·500m)V");
  await expect(diagram.locator(".phasor-value-label")).toHaveCount(1);
  await setLabelStyle("Amplitude + Phase");
  const legend = results.getByRole("button", { name: "Legend", exact: true });
  await legend.click();
  await legend.click();
  await expect(diagram.locator(".phasor-value-label")).toHaveCount(3);
  await expect(vector(0).locator(".phasor-value-label")).toHaveText("Vgen = 1V ∠ 0°");
  await expect(vector(1).locator(".phasor-value-label")).toHaveText("Cap output = (500m − j·500m)V");
  await expect(vector(2).locator(".phasor-value-label")).toHaveText("Rout = 707.107mV ∠ 45°");

  await results.getByRole("tab", { name: "Table", exact: true }).click();
  await expect(results.getByRole("row", { name: "Cap output 0.5 -0.5 0.7071068 -45° V", exact: true })).toBeVisible();
  await results.getByRole("tab", { name: "Curves", exact: true }).click();
  await expect(diagram.locator(".phasor-value-label")).toHaveCount(3);
});

test("phasor annotations follow each drawing tool and preserve page geometry and separate pen defaults", async ({ page }) =>
{
  await openPhasorWorkbench(page);
  const results = page.getByRole("dialog", { name: "Analysis results" });
  const diagram = results.getByRole("figure", { name: "Phasor Diagram" });
  const svg = diagram.getByLabel("Complex phasor vectors", { exact: true });
  const lineTool = results.getByRole("button", { name: "Line", exact: true });
  const circleTool = results.getByRole("button", { name: "Circle", exact: true });
  const select = results.getByRole("button", { name: "Select", exact: true });
  const lines = diagram.getByRole("group", { name: "Line annotation" });
  const circles = diagram.getByRole("group", { name: "Circle annotation" });
  async function point(x: number, y: number)
  {
    return svg.evaluate((node, at) =>
    {
      return new DOMPoint(at.x, at.y).matrixTransform((node as unknown as SVGSVGElement).getScreenCTM()!).toJSON();
    }, { x, y });
  }
  async function clickAt(x: number, y: number, button: "left" | "right" = "left")
  {
    const pixel = await point(x, y);
    await page.mouse.click(pixel.x, pixel.y, { button });
  }
  async function drag(from: [number, number], to: [number, number], release = true)
  {
    const a = await point(...from); const b = await point(...to);
    await page.mouse.move(a.x, a.y);
    await page.mouse.down();
    await page.mouse.move(b.x, b.y, { steps: 4 });
    if (release) { await page.mouse.up(); }
  }
  async function arm(button: Locator)
  {
    await button.click();
    await expect(button).toHaveAttribute("aria-pressed", "true");
  }

  await arm(lineTool);
  await clickAt(80, 120, "right");
  await expect(lineTool).toHaveAttribute("aria-pressed", "true");
  await page.keyboard.down("Shift"); await clickAt(80, 120); await page.keyboard.up("Shift");
  await page.keyboard.press("Escape");
  await expect(lines).toHaveCount(0);
  await expect(select).toHaveAttribute("aria-pressed", "true");

  await arm(lineTool);
  await clickAt(80, 120);
  await expect(lines).toHaveCount(1);
  const hover = await point(120, 146);
  await page.mouse.move(hover.x, hover.y);
  await expect(diagram.locator(".phasor-drawing-preview polyline")).toBeVisible();
  await clickAt(155, 120);
  await clickAt(190, 160);
  await clickAt(190, 160);
  await clickAt(195, 175, "right");
  await expect(select).toHaveAttribute("aria-pressed", "true");
  await expect(diagram.locator(".phasor-drawing-preview")).toHaveCount(0);
  const polyline = lines.first().locator("polyline.phasor-drawing-stroke");
  const coordinates = () => polyline.evaluate((node) =>
  {
    const points = (node as SVGPolylineElement).points;
    return Array.from(points, ({ x, y }) => [x, y]);
  });
  expect((await coordinates()).map((xy) => xy.map(Math.round))).toEqual([[80, 120], [155, 120], [190, 160]]);
  await drag([115, 120], [140, 136]);
  expect((await coordinates()).map((xy) => xy.map(Math.round))).toEqual([[105, 136], [180, 136], [215, 176]]);
  await clickAt(140, 136, "right");
  await page.getByRole("menu", { name: "Annotation actions" }).getByRole("menuitem", { name: "Properties..." }).click();
  const lineProperties = page.getByRole("dialog", { name: "Line properties" });
  await lineProperties.getByLabel("Line width", { exact: true }).selectOption("6");
  await lineProperties.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(polyline).toHaveAttribute("stroke-width", "2");
  await lines.first().press("Enter");
  await lineProperties.getByLabel("Color", { exact: true }).fill("#ad3372");
  await lineProperties.getByLabel("Line style", { exact: true }).selectOption("dash");
  await lineProperties.getByLabel("Line width", { exact: true }).selectOption("4");
  await lineProperties.getByRole("button", { name: "OK", exact: true }).click();
  await expect(polyline).toHaveAttribute("stroke-width", "4");
  await expect(polyline).toHaveAttribute("stroke-dasharray", "8 4");
  await expect(lines.first()).toHaveCSS("color", "rgb(173, 51, 114)");

  await arm(lineTool);
  await clickAt(70, 260); await clickAt(143, 260);
  await page.keyboard.press("Escape");
  await expect(lines).toHaveCount(2);
  await expect(lines.nth(1).locator(".phasor-drawing-stroke")).toHaveAttribute("stroke-width", "4");

  await clickAt(510, 90, "right");
  await page.getByRole("menu", { name: "Diagram drawing tools" }).getByRole("menuitem", { name: "Circle", exact: true }).click();
  await expect(circleTool).toHaveAttribute("aria-pressed", "true");
  await page.keyboard.press("Escape");
  await expect(circles).toHaveCount(0);
  await arm(circleTool);
  await drag([540, 160], [440, 110], false);
  const ellipse = circles.first().locator("ellipse.phasor-drawing-stroke");
  const roundedGeometry = () => ellipse.evaluate((node) =>
  {
    const { cx, cy, rx, ry } = node as SVGEllipseElement;
    return [cx, cy, rx, ry].map((property) => Math.round(property.baseVal.value));
  });
  await expect(ellipse).toBeVisible();
  expect(await roundedGeometry()).toEqual([490, 135, 50, 25]);
  await page.mouse.up();
  await expect(select).toHaveAttribute("aria-pressed", "true");
  await expect(ellipse).toHaveAttribute("stroke-width", "2");
  await drag([490, 110], [510, 130]);
  expect(await roundedGeometry()).toEqual([510, 155, 50, 25]);
  await circles.first().press("Enter");
  const circleProperties = page.getByRole("dialog", { name: "Circle properties" });
  await circleProperties.getByLabel("Line width", { exact: true }).selectOption("5");
  await circleProperties.getByRole("button", { name: "OK", exact: true }).click();
  await expect(ellipse).toHaveAttribute("stroke-width", "5");
  await arm(circleTool);
  await drag([450, 288], [500, 324], false);
  await page.keyboard.press("Escape");
  await page.mouse.up();
  await expect(circles).toHaveCount(2);
  await expect(circles.nth(1).locator("ellipse.phasor-drawing-stroke")).toHaveAttribute("stroke-width", "5");

  await results.getByRole("button", { name: "Close Analysis results" }).click();
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.locator('[data-command-id="RunLastSimulation"]').click();
  await expect(results.getByRole("tablist", { name: "Result pages" }).getByRole("tab").nth(1)).toHaveAttribute("aria-selected", "true");
  await expect(lines).toHaveCount(0);
  await expect(circles).toHaveCount(0);
  await results.getByRole("tablist", { name: "Result pages" }).getByRole("tab").first().click();
  await expect(lines).toHaveCount(2);
  await expect(circles).toHaveCount(2);
  await lines.nth(1).press("Delete");
  await expect(lines).toHaveCount(1);
  await expect(circles).toHaveCount(2);
});

test("phasor text can be staged, moved, edited and printed on its owning page", async ({ page }) =>
{
  await openPhasorWorkbench(page);
  const results = page.getByRole("dialog", { name: "Analysis results" });
  const svg = results.getByLabel("Complex phasor vectors", { exact: true });
  const point = (x: number, y: number) => svg.evaluate((node, at) =>
    new DOMPoint(at.x, at.y).matrixTransform((node as unknown as SVGSVGElement).getScreenCTM()!).toJSON(), { x, y });
  const location = await point(110, 125);
  await page.mouse.click(location.x, location.y, { button: "right" });
  await page.getByRole("menu", { name: "Diagram drawing tools" }).getByRole("menuitem", { name: "Text...", exact: true }).click();
  const editor = page.getByRole("dialog", { name: "Diagram text", exact: true });
  const body = editor.getByRole("textbox", { name: "Text", exact: true });
  const figures = results.locator('[aria-label="Text annotation"]');
  await body.fill("Discarded note");
  await editor.getByRole("button", { name: "OK", exact: true }).click();
  await expect(svg.locator("[data-result-text-placement]")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(figures).toHaveCount(0);
  await expect(svg.locator("[data-result-text-placement]")).toHaveCount(0);

  await results.getByRole("toolbar", { name: "Results tools" }).getByRole("button", { name: "Text", exact: true }).click();
  await expect(body).toHaveValue("");
  await body.fill("Reference source\n50 Hz");
  await editor.getByRole("button", { name: "OK", exact: true }).click();
  await page.mouse.click(location.x, location.y);
  await expect(figures.getByText("Reference source", { exact: true })).toBeVisible();
  await expect(figures.getByText("50 Hz", { exact: true })).toBeVisible();
  const before = await point(116, 131);
  const after = await point(46, 66);
  await page.mouse.move(before.x, before.y);
  await page.mouse.down();
  await page.mouse.move(after.x, after.y, { steps: 4 });
  await page.mouse.up();
  const position = () => figures.evaluate(node =>
  {
    const { e, f } = (node as SVGGElement).transform.baseVal.getItem(0).matrix;
    return [e, f];
  });
  const moved = await position();
  expect(Math.abs(moved[0] - 40)).toBeLessThan(2);
  expect(Math.abs(moved[1] - 60)).toBeLessThan(2);
  await figures.press("Enter");
  const properties = page.getByRole("dialog", { name: "Text properties" });
  const revised = properties.getByRole("textbox", { name: "Text", exact: true });
  await expect(revised).toHaveValue("Reference source\n50 Hz");
  await revised.fill("RC divider at 50 Hz\nCout lags Vgen by 45°");
  await properties.getByRole("checkbox", { name: "Border", exact: true }).check();
  await properties.getByRole("button", { name: "OK", exact: true }).click();
  const caption = figures.getByText("Cout lags Vgen by 45°", { exact: true });
  await expect(caption).toBeVisible();
  await results.getByRole("button", { name: "Close Analysis results" }).click();
  await expect(page.getByRole("figure", { name: "Phasor Diagram" }).locator('[aria-label="Text annotation"]')).toHaveCount(1);
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.locator('[data-command-id="RunLastSimulation"]').click();
  await expect(results.getByRole("tablist", { name: "Result pages" }).getByRole("tab").nth(1)).toHaveAttribute("aria-selected", "true");
  await expect(figures).toHaveCount(0);
  await results.getByRole("tablist", { name: "Result pages" }).getByRole("tab").first().click();
  await expect(caption).toBeVisible();
  expect(await position()).toEqual(moved);
  await expect(figures.getByText("Reference source", { exact: true })).toHaveCount(0);
  const screenshots = process.env.TIARA_TEXT_SCREENSHOTS;
  if (screenshots) { await results.screenshot({ path: join(screenshots, "phasor-text.png") }); }
  await page.evaluate(() =>
  {
    window.print = () => Object.assign(window, { __printedPage: (window as unknown as { __requestedPage: unknown }).__requestedPage });
  });
  await svg.focus();
  await page.keyboard.press("Control+p");
  await expect.poll(() => page.evaluate(() => (window as unknown as { __printedPage?: unknown }).__printedPage))
    .toEqual({ id: "1", name: "Phasor 1" });
  await page.emulateMedia({ media: "print" });
  await expect(results.locator(".result-print-summary")).toContainText("Phasor 1");
  await expect(caption).toBeVisible();
  expect(await position()).toEqual(moved);
  await expect(svg.locator("[data-result-text-preview], [data-result-text-placement]")).toHaveCount(0);
});

test("phasor Copy sends the edited bitmap and vector artwork and can retry a busy clipboard", async ({ page }) =>
{
  const packaged = "http://127.0.0.1:1422/";
  await page.route(packaged, async (route) =>
  {
    const response = await route.fetch();
    await route.fulfill({ response, headers: { ...response.headers(), "content-security-policy": tauriConfig.app.security.csp } });
  });
  await openPhasorWorkbench(page, packaged);
  const results = page.getByRole("dialog", { name: "Analysis results" });
  const toolbar = results.getByRole("toolbar", { name: "Results tools" });
  const canvas = results.getByLabel("Complex phasor vectors", { exact: true });
  const vector = canvas.locator("[data-vector-index='1']");
  const copy = toolbar.getByRole("button", { name: "Copy", exact: true });
  const readImages = () => page.evaluate(() => (window as unknown as { __clipboardImages: ClipboardImage[] }).__clipboardImages);
  const copied = results.getByText("Diagram copied to clipboard.", { exact: true });
  await copy.click();
  await expect(copied).toBeVisible();
  const [original] = await readImages();
  expect([original.width, original.height]).toEqual([1400, 904]);
  const dimensions = await page.evaluate(svg =>
  {
    const root = new DOMParser().parseFromString(svg, "image/svg+xml").documentElement;
    return [Number(root.getAttribute("width")), Number(root.getAttribute("height"))];
  }, original.svg);
  expect(dimensions).toEqual([original.width / 2, original.height / 2]);
  expect(original.corner).toEqual([255, 255, 255, 255]);
  expect(original.colors["697285"]).toBeGreaterThan(30);

  await vector.press("Enter");
  const properties = page.getByRole("dialog", { name: "Vector properties" });
  await properties.getByLabel("Use theme color").uncheck();
  await properties.getByLabel("Color", { exact: true }).fill("#a64655");
  await properties.getByLabel("Line width").selectOption("3");
  await properties.getByLabel("Draw to").selectOption({ label: "Vgen" });
  await properties.getByRole("button", { name: "OK", exact: true }).click();
  await expect(canvas.locator("[data-vector-arc='1']")).toBeVisible();
  await toolbar.getByRole("button", { name: "Legend", exact: true }).click();

  async function plotPoint(x: number, y: number)
  {
    return canvas.evaluate((svg, point) =>
      new DOMPoint(...point).matrixTransform((svg as unknown as SVGSVGElement).getScreenCTM()!).toJSON(), [x, y]);
  }
  const first = await plotPoint(74, 96);
  const second = await plotPoint(138, 148);
  await toolbar.getByRole("button", { name: "Circle", exact: true }).click();
  await expect(copy).toBeDisabled();
  await page.mouse.move(first.x, first.y);
  await page.mouse.down();
  await page.mouse.move(second.x, second.y);
  await page.mouse.up();
  await expect(canvas.locator("ellipse.phasor-drawing-stroke")).toBeVisible();

  const note = await plotPoint(68, 172);
  await toolbar.getByRole("button", { name: "Text", exact: true }).click();
  const editor = page.getByRole("dialog", { name: "Diagram text", exact: true });
  await editor.getByRole("textbox", { name: "Text", exact: true }).fill("Copied note");
  await editor.getByRole("button", { name: "OK", exact: true }).click();
  await page.mouse.click(note.x, note.y);
  await expect(canvas.locator("text").filter({ hasText: "Copied note" })).toBeVisible();

  await results.getByRole("menuitem", { name: "Edit", exact: true }).click();
  await results.getByRole("menuitem", { name: /^Copy\b(?! all)/ }).click();
  await expect(copied).toBeVisible();
  const [, edited] = await readImages();
  expect(edited.colors.a64655).toBeGreaterThan(500);
  expect(edited.colors["0000ff"]).toBeGreaterThan(30);
  expect(edited.colors["303542"]).toBeGreaterThan(20);
  expect(edited.svg).toContain('data-vector-arc="1"');
  expect(edited.svg).toContain("marker-end=");
  expect(edited.svg).toContain("<ellipse");
  expect(edited.svg).toContain("Copied note");
  expect(edited.svg).not.toContain("phasor-hit-target");
  expect(edited.svg).not.toContain("phasor-drawing-hit");
  expect(original.colors.a64655).toBeUndefined();
  expect(original.colors["0000ff"]).toBeUndefined();

  await page.evaluate(() => (window as unknown as { __failImageCopy: () => void }).__failImageCopy());
  await canvas.press("Control+c");
  await expect(results.getByRole("alert")).toContainText("clipboard is busy");
  expect(await readImages()).toHaveLength(2);
  await canvas.press("Control+c");
  await expect(copied).toBeVisible();
  const [, , retried] = await readImages();
  expect([retried.width, retried.height]).toEqual([edited.width, edited.height]);
  // The error banner can slightly change the viewport used for the fixed-pixel arc.
  for (const color of ["a64655", "0000ff", "303542"])
  {
    expect(Math.abs(retried.colors[color] - edited.colors[color])).toBeLessThan(30);
  }

  await results.getByRole("tab", { name: "Table", exact: true }).click();
  await expect(copy).toBeDisabled();
  await page.keyboard.press("Control+c");
  expect(await readImages()).toHaveLength(3);
});

test("print keeps phasor axes, vectors and basis while omitting interactive readouts", async ({ page }) =>
{
  await openPhasorWorkbench(page);
  const results = page.getByRole("dialog", { name: "Analysis results" });
  const diagram = results.getByRole("figure", { name: "Phasor Diagram" });
  await expect(diagram).toBeVisible();
  await page.evaluate(() =>
  {
    window.print = () => Object.assign(window, { __printedPage: (window as unknown as { __requestedPage: unknown }).__requestedPage });
  });
  await diagram.locator("svg[data-result-canvas]").focus();
  await page.keyboard.press("Control+p");
  await expect.poll(() => page.evaluate(() => (window as unknown as { __printedPage?: unknown }).__printedPage))
    .toEqual({ id: "1", name: "Phasor 1" });
  await page.emulateMedia({ media: "print" });
  await expect(results.locator(".result-print-summary")).toContainText("50 Hz · Cosine basis");
  await expect(diagram.locator(".phasor-axes")).toBeVisible();
  await expect(diagram.locator(".phasor-vector:visible")).toHaveCount(3);
  await expect(diagram.locator(".phasor-readout")).toBeHidden();
});
