import { expect, test, type Locator, type Page } from "@playwright/test";
import { join } from "node:path";
import { GRID } from "../src/geometry";
import { sheetShapeGeometry } from "../src/sheetShapeGeometry";
import { at, sheetFixture } from "./fixtures/sheetShapes";

const directory = process.env.TIARA_SHAPE_SCREENSHOTS;
const vertices = [at(4, 8), at(26, 8), at(30, 12), at(30, 31), at(4, 31)];
const examples = [
  { kind: "Polygon", name: "polygon", caption: "RC low-pass filter", points: vertices },
  { kind: "ArrowRoundedCorner", name: "rounded-arrow", caption: "Output node", points: [at(13, 5), at(24, 11)] },
  { kind: "ArrowCircular", name: "circular-arrow", caption: "Capacitor voltage", points: [at(18, 5), at(24, 11)] },
  { kind: "Arc", name: "arc", caption: "Charging path", points: [at(13, 5), at(24, 11)] },
] as const;

async function capture(subject: Locator, name: string)
{
  if (directory) { await subject.screenshot({ path: join(directory, name + ".png") }); }
}

async function bodyBox(body: Locator)
{
  return body.evaluate(element =>
  {
    const { x, y, width, height } = (element as SVGPathElement).getBBox();
    return { left: x, top: y, right: x + width, bottom: y + height };
  });
}

// Select through the transparent stroke, not the empty centre of a bounding rectangle.
async function hit(page: Page, body: Locator)
{
  const { x, y } = await body.evaluate(element =>
  {
    const path = element as SVGPathElement;
    const point = path.getPointAtLength(20).matrixTransform(path.getScreenCTM()!);
    return { x: point.x, y: point.y };
  });
  await page.mouse.click(x, y);
}

function coordinates(path: string)
{
  return (path.match(/-?(?:\d*\.)?\d+(?:e[+-]?\d+)?/gi) ?? []).map(Number);
}

function checkPath(kind: typeof examples[number]["kind"], path: string, dx: number)
{
  const x = (n: number) => (n + dx) * GRID;
  if (kind === "Polygon")
  {
    expect(path.trim()).toMatch(/Z$/i);
    expect(coordinates(path)).toEqual(vertices.flatMap(point => [x(point.x), point.y * GRID]));
    return;
  }
  const tip = [x(24), 11 * GRID];
  const [shaft, head] = path.trim().split("M").slice(1);
  expect(shaft).toContain("A");
  const values = coordinates(shaft);
  expect(values).toEqual(kind === "ArrowRoundedCorner"
    ? [x(13), 60, x(22), 60, 24, 24, 0, 0, 1, x(24), 84, ...tip]
    : [x(kind === "Arc" ? 13 : 18), 60, (kind === "Arc" ? 11 : 6) * GRID, 6 * GRID, 0, 0, 1, ...tip]);
  if (kind === "Arc") { expect(head).toBeUndefined(); return; }
  // With these endpoints both arrowheads point down the vertical terminal tangent.
  const [a, b, tx, ty, c, d] = coordinates(head);
  expect([tx, ty]).toEqual(tip);
  expect([Math.abs(a - tx), b - ty, c - tx, d - ty]).toEqual([4, -8, tx - a, -8]);
}

for (const { kind, name, caption, points } of examples)
{
  test(kind + " has the same snapped shape in preview, on the sheet, after moving and reopening, and in print", async ({ page }) =>
  {
    const { sheet, draw, click, hover, edits, file, files, measured } = await sheetFixture(page, caption);
    await draw(kind);
    for (const point of points.slice(0, -1)) { await click(point); }
    // A sub-grid cursor offset still snaps to the final vertex.
    const end = points.at(-1)!;
    await hover(at(end.x + 0.2, end.y - 0.1));
    const preview = sheet.locator('[data-shape-preview="' + kind + '"]');
    await expect(preview.locator("path[data-shape-body]")).toBeVisible();
    if (kind === "Polygon") { await expect(preview.locator("[data-polygon-vertex]")).toHaveCount(points.length - 1); }
    const proposed = await preview.locator("path[data-shape-body]").getAttribute("d");
    expect(edits).toEqual([]);
    await click(at(end.x + 0.2, end.y - 0.1));
    if (kind === "Polygon") { await click(points[0]); }
    const shape = sheet.locator('[data-shape-id="20"]');
    const body = shape.locator("path[data-shape-body]");
    await expect(body).toBeVisible();
    await expect(preview).toHaveCount(0);
    expect(edits).toEqual([kind === "Polygon" ? { type: "polygon", points } : { type: "shape", kind, from: points[0], to: end }]);
    await sheet.press("Escape");
    const path = (await body.getAttribute("d"))!;
    checkPath(kind, path, 0);
    expect(proposed).toBe(path);
    await expect(shape.locator("[data-annotation-hit]")).toHaveAttribute("d", path);
    await page.getByRole("button", { name: "Fit", exact: true }).click();
    const paper = (await sheet.boundingBox())!;
    const ink = (await body.boundingBox())!;
    expect(ink.x).toBeGreaterThan(paper.x);
    expect(ink.x + ink.width).toBeLessThan(paper.x + paper.width);
    expect(ink.y).toBeGreaterThan(paper.y);
    expect(ink.y + ink.height).toBeLessThan(paper.y + paper.height);
    await capture(sheet, name);
    await hit(page, body);
    await expect(shape).toHaveClass(/selected/);
    await sheet.press("ArrowRight");
    await expect(body).not.toHaveAttribute("d", path);
    const moved = (await body.getAttribute("d"))!;
    checkPath(kind, moved, 1);
    expect(edits.slice(-2)).toEqual([{ type: "select", id: 20 }, { type: "move", dx: 1, dy: 0 }]);
    const box = await bodyBox(body);
    await file("Save");
    await expect.poll(() => files.slice()).toEqual(["save_document"]);
    await sheet.press("ArrowLeft");
    await expect(body).toHaveAttribute("d", path);
    await file("Open");
    await expect(body).toHaveAttribute("d", moved);
    await expect(shape).not.toHaveClass(/selected/);
    await file("mnPrintPreview");
    const print = page.getByRole("dialog", { name: "Print Preview" });
    const output = print.locator('[data-print-item="20"] [data-shape-body]');
    await expect(output).toHaveAttribute("d", moved);
    await expect(print.getByRole("button", { name: "Print...", exact: true })).toBeEnabled();
    expect(files).toEqual(["save_document", "open_document", "open_print_preview"]);
    const bounds = measured().find(item => item.id === 20)!.bounds;
    expect(bounds.left).toBeCloseTo(box.left - 1, 4);
    expect(bounds.top).toBeCloseTo(box.top - 1, 4);
    expect(bounds.right).toBeCloseTo(box.right + 1, 4);
    expect(bounds.bottom).toBeCloseTo(box.bottom + 1, 4);
  });
}

for (const method of ["Enter", "double-click"])
{
  test("polygon " + method + " completes once without repeating the last or first vertex", async ({ page }) =>
  {
    const { sheet, draw, click, edits } = await sheetFixture(page);
    await draw("Polygon");
    const points = [at(25, 8), at(15, 5), at(12, 9), at(20, 7)];
    for (const p of points.slice(0, -1)) { await click(p); }
    await click(points.at(-1)!, method === "double-click");
    if (method === "Enter") { await sheet.press("Enter"); }
    await expect(sheet.locator("[data-shape-id]")).toHaveCount(1);
    await expect(sheet.locator("[data-shape-preview]")).toHaveCount(0);
    expect(edits).toEqual([{ type: "polygon", points }]);
  });
}

test("collinear polygon does not commit; Backspace repairs it and Escape discards the next drawing", async ({ page }) =>
{
  const { sheet, draw, click, edits } = await sheetFixture(page);
  await draw("Polygon");
  await click(at(4, 4));
  await click(at(10, 7));
  await click(at(14, 9));
  await sheet.press("Enter");
  await expect(page.getByRole("alert")).toBeVisible();
  expect(edits).toEqual([]);
  await sheet.press("Backspace");
  await expect(sheet.locator("[data-polygon-vertex]")).toHaveCount(2);
  await click(at(14, 5));
  await sheet.press("Enter");
  await expect(sheet.locator("[data-shape-id]")).toHaveCount(1);
  await click(at(12, 3));
  await click(at(13, 4));
  await sheet.press("Escape");
  await expect(sheet.locator("[data-shape-preview]")).toHaveCount(0);
  expect(edits).toEqual([{ type: "polygon", points: [at(4, 4), at(10, 7), at(14, 5)] }]);
});

test("old two-corner polygons still show a closed triangle with normalized bounds", async ({ page }) =>
{
  const { sheet } = await sheetFixture(page, "", [{ id: 20, kind: "Polygon", from: at(21, 10), to: at(9, 4) }]);
  const path = (await sheet.locator("path[data-shape-body]").getAttribute("d"))!;
  expect(path.trim()).toMatch(/Z$/i);
  expect(coordinates(path)).toEqual([15, 4, 21, 10, 9, 10].map(n => n * GRID));
});

test("arrow bounds match the SVG stroke centreline across quadrants and on both axes", async ({ page }) =>
{
  const cases = [];
  for (const kind of ["ArrowRoundedCorner", "ArrowCircular", "ArrowLinear"] as const)
  {
    for (const x of [-7, -1, 0, 1, 7])
    {
      for (const y of [-7, -1, 0, 1, 7])
      {
        if (x || y) { cases.push(sheetShapeGeometry({ kind, from: at(0, 0), to: at(x, y) }, GRID)); }
      }
    }
  }
  const measured = await page.evaluate(paths =>
  {
    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    const body = document.createElementNS(svg.namespaceURI, "path") as SVGPathElement;
    document.body.appendChild(svg);
    svg.appendChild(body);
    return paths.map(path =>
    {
      body.setAttribute("d", path);
      const { x, y, width, height } = body.getBBox();
      return { left: x, top: y, right: x + width, bottom: y + height };
    });
  }, cases.map(item => item.path));
  cases.forEach(({ bounds, path }, i) =>
  {
    for (const side of ["left", "top", "right", "bottom"] as const)
    {
      expect(measured[i][side], path).toBeCloseTo(bounds[side] * GRID, 2);
    }
  });
});

test("marquee selection includes the circular shaft and the tips outside a rounded arrow's endpoints", async ({ page }) =>
{
  const { sheet, position, edits } = await sheetFixture(page, "", [
    { id: 20, kind: "ArrowCircular", from: at(8, 6), to: at(16, 6) },
    { id: 21, kind: "ArrowRoundedCorner", from: at(20, 5), to: at(26, 9) },
  ]);
  const marquee = async (top: number, right: number, ids: number[]) =>
  {
    const start = await position(at(6, top)), end = await position(at(right, 10));
    const before = edits.length;
    await page.mouse.move(start.x, start.y);
    await page.mouse.down();
    await page.mouse.move(end.x, end.y, { steps: 4 });
    await page.mouse.up();
    await expect.poll(() => edits.length).toBe(before + 1);
    expect(edits.at(-1)).toEqual({ type: "selectMany", ids, add: false });
    await expect(sheet.locator(".sheet-shape.selected")).toHaveCount(ids.length);
  };
  await marquee(5, 27, [21]);
  await marquee(3, 26.1, [20]);
  await marquee(3, 27, [20, 21]);
});

test("dragging a polygon in a selection translates all vertices and the selected arc before release", async ({ page }) =>
{
  const points = [at(8, 6), at(11, 3), at(15, 3), at(15, 7), at(9, 7)];
  const { sheet, position, hover, edits } = await sheetFixture(page, "", [
    { id: 20, kind: "Polygon", points, from: at(8, 3), to: at(15, 7) },
    { id: 21, kind: "Arc", from: at(19, 4), to: at(24, 7) },
  ]);
  const drag = async (x: number, y: number, toX: number, toY: number) =>
  {
    await hover(at(x, y));
    await page.mouse.down();
    const end = await position(at(toX, toY));
    await page.mouse.move(end.x, end.y, { steps: 4 });
  };
  await drag(6, 2, 25, 9);
  await page.mouse.up();
  await expect(sheet.locator(".sheet-shape.selected")).toHaveCount(2);
  const polygon = sheet.locator('[data-shape-id="20"] [data-shape-body]');
  const arc = sheet.locator('[data-shape-id="21"] [data-shape-body]');
  const initial = (await polygon.getAttribute("d"))!;
  await drag(13, 3, 15, 4);
  await expect(polygon).not.toHaveAttribute("d", initial);
  const moved = (await polygon.getAttribute("d"))!;
  expect(coordinates(moved)).toEqual(points.flatMap(p => [(p.x + 2) * GRID, (p.y + 1) * GRID]));
  expect(coordinates((await arc.getAttribute("d"))!)).toEqual([252, 60, 60, 36, 0, 0, 1, 312, 96]);
  expect(edits).toHaveLength(1);
  await page.mouse.up();
  await expect(sheet).toHaveAttribute("data-dragging", "false");
  await expect(polygon).toHaveAttribute("d", moved);
  expect(edits.at(-1)).toEqual({ type: "drag", id: 20, selected: [20, 21], from: at(8, 3), to: at(10, 4) });
});

test("arc retains its start on zero width or height, rejects coincidence and reverses sweep across quadrants", async ({ page }) =>
{
  const { sheet, draw, click, edits } = await sheetFixture(page);
  await draw("Arc");
  await click(at(15, 4));
  for (const invalid of [at(15, 4), at(15, 7), at(10, 4)])
  {
    await click(invalid);
    await expect(page.getByRole("alert")).toBeVisible();
    expect(edits).toEqual([]);
  }
  await click(at(11, 9));
  const path = (await sheet.locator("path[data-shape-body]").getAttribute("d"))!;
  expect(coordinates(path)).toEqual([180, 48, 48, 60, 0, 0, 0, 132, 108]);
  expect(edits).toEqual([{ type: "shape", kind: "Arc", from: at(15, 4), to: at(11, 9) }]);
});

test("arrow gestures reject coincidence and Escape cancels the preview for either style", async ({ page }) =>
{
  const { sheet, draw, click, hover, edits } = await sheetFixture(page);
  for (const kind of ["ArrowRoundedCorner", "ArrowCircular"] as const)
  {
    await draw(kind);
    await click(at(15, 4));
    await click(at(15, 4));
    await hover(at(22, 9));
    await expect(sheet.locator("[data-shape-preview]")).toBeVisible();
    await sheet.press("Escape");
    await expect(sheet.locator("[data-shape-preview]")).toHaveCount(0);
    expect(edits).toEqual([]);
  }
});
