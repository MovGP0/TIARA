import { expect, test } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import type { Page } from "@playwright/test";
import { readFileSync } from "node:fs";
import { emptySnapshot } from "../src/types";
import type { ComponentGroup, Edit, Part, PartSymbol, Snapshot } from "../src/types";
import { orientPoint, worldBounds } from "../src/symbolGeometry";
import { roundedHalf } from "../src/NativeText";

// The Rust projection test produces this exact contract from owned vectors and
// synthetic BMP pixels. No installed geometry or screenshot is embedded here.
const fixture: PartSymbol = JSON.parse(readFileSync(new URL("./fixtures/native-symbol.json", import.meta.url), "utf8"));

test("Ground follows DIN 02-15-01 proportions in the palette and sheet and keeps its connection", async ({ page }) =>
{
  const state: Snapshot = { ...structuredClone(emptySnapshot), parts: [{ id: 1, kind: "GND", label: "GND1", value: "",
    at: { x: 20, y: 20 }, rotation: "None", mirrored: false, hidden: false, locked: false,
    pins: [{ name: "0", offset: { x: 0, y: 0 } }] }],
    wires: [{ id: 2, kind: "Wire", from: { x: 20, y: 15 }, to: { x: 20, y: 20 } }] };
  await showSnapshot(page, state, "/", [{ id: "basic", name: "Basic", entries: [{ id: "id_component_ground", name: "Ground", kind: "GND", category: null }] }]);
  const geometry = await page.locator('[data-part-id="1"]').evaluate((element) =>
  {
    const body = element.querySelector("[data-symbol-body]") as SVGGElement;
    const bounds = body.getBBox();
    const pin = element.querySelector(".pin") as SVGCircleElement;
    const wire = document.querySelector(".wire line:last-child") as SVGLineElement;
    const at = (item: SVGGraphicsElement, x: number, y: number) => new DOMPoint(x, y).matrixTransform(item.getScreenCTM()!);
    const contact = at(pin, pin.cx.baseVal.value, pin.cy.baseVal.value);
    const end = at(wire, wire.x2.baseVal.value, wire.y2.baseVal.value);
    return { ratio: bounds.height / bounds.width, contact: [contact.x, contact.y], end: [end.x, end.y],
      pieces: [...body.querySelectorAll("path")].map((path) => { const box = path.getBBox(); return { x: box.x, y: box.y, width: box.width, height: box.height }; }) };
  });
  // The supplied 02-15-01 reference has a long stem and three centred bars.
  // Idealized reference proportions: stem 0.8, bar widths 1/0.8/0.5, gaps 0.25.
  expect(geometry.ratio).toBeCloseTo(1.3, 6);
  expect(geometry.contact).toEqual(geometry.end);
  expect(geometry.pieces).toHaveLength(4);
  const [stem, first, middle, last] = geometry.pieces;
  expect(stem.height / first.width).toBeCloseTo(0.8, 6);
  expect(middle.width / first.width).toBeCloseTo(0.8, 6);
  expect(last.width / first.width).toBeCloseTo(0.5, 6);
  expect((middle.y - first.y) / first.width).toBeCloseTo(0.25, 6);
  expect((last.y - middle.y) / first.width).toBeCloseTo(0.25, 6);
  for (const bar of [first, middle, last]) { expect(bar.x + bar.width / 2).toBeCloseTo(0, 6); }
  await page.getByLabel("Component group").selectOption({ label: "Ground" });
  const palette = await page.locator('[data-component-id="id_component_ground"] img').evaluate(async (image) =>
  {
    const text = await (await fetch((image as HTMLImageElement).src)).text();
    const source = new DOMParser().parseFromString(text, "image/svg+xml").documentElement;
    source.setAttribute("style", "position:absolute;left:-1000px;top:0");
    document.body.append(source);
    try { return [...source.querySelectorAll("path")].map((path) => { const box = (path as SVGPathElement).getBBox(); return { x: box.x, y: box.y, width: box.width, height: box.height }; }); }
    finally { source.remove(); }
  });
  expect(palette).toHaveLength(4);
  expect(palette[0].height / palette[1].width).toBeCloseTo(0.8, 6);
  expect(palette[2].width / palette[1].width).toBeCloseTo(0.8, 6);
  expect(palette[3].width / palette[1].width).toBeCloseTo(0.5, 6);
});

function nativeSnapshot(): Snapshot
{
  return {
    ...structuredClone(emptySnapshot), name: "Owned native projection", format: "tsc", access: "inspect",
    symbols: [structuredClone(fixture)],
    parts: [{ id: 1, kind: "R", label: "R1", value: "1k", at: { x: 20, y: 20 }, rotation: "None", mirrored: false,
      hidden: false, locked: false, pins: [{ name: "1", offset: { x: 0, y: 0 } }, { name: "2", offset: { x: 5, y: 0 } }] }],
  };
}

async function showSnapshot(page: Page, snapshot: Snapshot, url = "/", groups: ComponentGroup[] = [])
{
  await mockTauri(page, ({ initial, groups }) =>
  {
    const state = initial;
    const calls: { command: string; args: Record<string, unknown> }[] = [];
    Object.assign(window, {
      isTauri: true, __testCalls: calls,
      __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        calls.push({ command, args });
        if (command === "library_snapshot") { return { installed: groups.length > 0, totalModels: 0, categories: [], groups }; }
        if (command === "edit")
        {
          const edit = args.edit as Edit;
          if (edit.type !== "select" && state.access !== "edit") { throw new Error("Owned native fixture is read-only"); }
          if (edit.type === "select") { state.selected = edit.id === null ? [] : [edit.id]; }
          if (edit.type === "value") { state.parts.find((part) => part.id === edit.id)!.value = edit.value; }
          if (edit.type === "move")
          {
            for (const part of state.parts.filter((part) => state.selected.includes(part.id))) { part.at.x += edit.dx; part.at.y += edit.dy; }
          }
        }
        return structuredClone(state);
      } },
    });
  }, { initial: snapshot, groups });
  await page.goto(url);
  await expect(page.locator("[data-part-id]")).toHaveCount(snapshot.parts.length);
}

const orientations: { rotation: Part["rotation"]; mirrored: boolean; end: { x: number; y: number } }[] = [
  { rotation: "None", mirrored: false, end: { x: 25, y: 20 } },
  { rotation: "None", mirrored: true, end: { x: 15, y: 20 } },
  { rotation: "Quarter", mirrored: false, end: { x: 20, y: 25 } },
  { rotation: "Quarter", mirrored: true, end: { x: 20, y: 15 } },
  { rotation: "Half", mirrored: false, end: { x: 15, y: 20 } },
  { rotation: "Half", mirrored: true, end: { x: 25, y: 20 } },
  { rotation: "ThreeQuarters", mirrored: false, end: { x: 20, y: 15 } },
  { rotation: "ThreeQuarters", mirrored: true, end: { x: 20, y: 25 } },
];

test("catalogue labels stay inside both symbol sides and follow the part transform", async ({ page }) =>
{
  const state = nativeSnapshot();
  state.parts[0].rotation = "Half";
  state.parts[0].mirrored = true;
  const template = fixture.primitives.find((primitive) => primitive.type === "text")!;
  state.symbols[0].primitives = [
    { type: "line", from: { x: 0, y: 0 }, to: { x: 10, y: 4 } },
    { ...template, text: "INPUT", at: { x: 0.25, y: 2 }, rightCenter: false, overbars: [] },
    { ...template, text: "OUTPUT", at: { x: 9.75, y: 2 }, rightCenter: true, overbars: [] },
  ];
  await showSnapshot(page, state);
  const labels = page.locator(".schematic [data-native-text]");
  await expect(labels).toHaveCount(2);
  for (const [index, anchor] of [{ x: 0.25, right: false }, { x: 9.75, right: true }].entries())
  {
    await expect(labels.nth(index)).toBeVisible();
    const measured = await labels.nth(index).evaluate((element) =>
    {
      const glyph = element as SVGTextElement;
      return { x: glyph.x.baseVal[0].value / 12, y: glyph.y.baseVal[0].value / 12,
        width: glyph.getComputedTextLength() / 12, height: glyph.getBBox().height / 12 };
    });
    const halfWidth = roundedHalf(measured.width, 0.125);
    const halfHeight = roundedHalf(measured.height, 0.125);
    expect(measured.x).toBeCloseTo(anchor.x - (anchor.right ? 2 * halfWidth : 0), 6);
    expect(measured.y).toBeCloseTo(-2 - halfHeight, 6);
  }
});

for (const orientation of orientations)
{
  test(`native body and pins use one transform: ${orientation.rotation}, mirror ${orientation.mirrored}`, async ({ page }) =>
  {
    const state = nativeSnapshot();
    Object.assign(state.parts[0], orientation);
    state.wires = [{ id: 2, from: { x: 30, y: 30 }, to: orientation.end, kind: "Wire" }];
    await showSnapshot(page, state);
    const measured = await page.evaluate(() =>
    {
      const pin = document.querySelector('[data-part-id="1"] .pin:last-child') as SVGCircleElement;
      const body = document.querySelector('[data-part-id="1"] [data-native-line]') as SVGLineElement;
      const wire = document.querySelector('.wire line:last-child') as SVGLineElement;
      const label = document.querySelector('.part-label') as SVGTextElement;
      const at = (element: SVGGraphicsElement, x: number, y: number) =>
      {
        const point = new DOMPoint(x, y).matrixTransform(element.getScreenCTM()!);
        return { x: point.x, y: point.y };
      };
      return {
        pin: at(pin, pin.cx.baseVal.value, pin.cy.baseVal.value),
        body: at(body, body.x2.baseVal.value, body.y2.baseVal.value),
        wire: at(wire, wire.x2.baseVal.value, wire.y2.baseVal.value),
        label: { b: label.getScreenCTM()!.b, c: label.getScreenCTM()!.c },
      };
    });
    for (const point of [measured.pin, measured.body])
    {
      expect(point.x).toBeCloseTo(measured.wire.x, 6);
      expect(point.y).toBeCloseTo(measured.wire.y, 6);
    }
    expect(measured.label).toEqual({ b: 0, c: 0 });
    const glyph = page.locator(".schematic [data-native-text]");
    await expect(glyph).toBeVisible();
    await expect(glyph).toHaveText("ABC");
    const placement = await glyph.evaluate((element) =>
    {
      const glyph = element as SVGTextElement;
      const box = glyph.getBBox();
      return { x: glyph.x.baseVal[0].value / 12, y: glyph.y.baseVal[0].value / 12,
        width: glyph.getComputedTextLength() / 12, height: box.height / 12,
        a: glyph.getCTM()!.a, b: glyph.getCTM()!.b, c: glyph.getCTM()!.c, d: glyph.getCTM()!.d,
        color: getComputedStyle(glyph).fill, weight: getComputedStyle(glyph).fontWeight, style: getComputedStyle(glyph).fontStyle };
    });
    const half = { x: roundedHalf(placement.width, 0.125), y: roundedHalf(placement.height, 0.125) };
    const center = orientPoint(state.parts[0], { x: half.x, y: -3 + half.y });
    expect(placement.x).toBeCloseTo(center.x - half.x, 6);
    expect(placement.y).toBeCloseTo(center.y - half.y, 6);
    expect([placement.a, placement.b, placement.c, placement.d]).toEqual([1, 0, 0, 1]);
    expect([placement.color, placement.weight, placement.style]).toEqual(["rgb(255, 0, 0)", "700", "italic"]);
    const overbar = page.locator(".schematic [data-native-overbar]");
    await expect(overbar).toHaveAttribute("y1", String(placement.y * 12));
    expect(await overbar.evaluate((element) => (element as SVGLineElement).x2.baseVal.value - (element as SVGLineElement).x1.baseVal.value))
      .toBeCloseTo(await glyph.evaluate((element) => (element as SVGTextElement).getSubStringLength(0, 2)), 6);
    await expect(page.locator("[data-native-box]")).toHaveCount(1);
    await expect(page.locator("[data-native-polyline]")).toHaveAttribute("points", "-12,-12 0,-24 12,-12");
    await expect(page.locator("[data-native-picture] rect")).toHaveCount(2);
  });
}

test("fit and hit bounds include a long rotated native body", async ({ page }) =>
{
  const state = nativeSnapshot();
  state.parts[0].at = { x: 15, y: 15 };
  state.parts[0].rotation = "Quarter";
  state.parts[0].mirrored = true;
  state.parts[0].pins[1].offset = { x: 100, y: 0 };
  state.symbols[0].bounds = { left: 0, top: 0, right: 100, bottom: 6 };
  state.symbols[0].primitives = [{ type: "shape", mode: "rectangle", from: { x: 0, y: 0 }, to: { x: 100, y: 6 }, stroke: [0, 0, 0], fill: null, width: 0.125 }];
  await showSnapshot(page, state);
  await page.getByRole("button", { name: "Fit", exact: true }).click();
  const sheet = (await page.locator(".schematic").boundingBox())!;
  const body = (await page.locator(".schematic [data-native-box]").boundingBox())!;
  expect(body.x).toBeGreaterThanOrEqual(sheet.x);
  expect(body.y).toBeGreaterThanOrEqual(sheet.y);
  expect(body.x + body.width).toBeLessThanOrEqual(sheet.x + sheet.width);
  expect(body.y + body.height).toBeLessThanOrEqual(sheet.y + sheet.height);
  const hit = (await page.locator(".part-hit").boundingBox())!;
  // Inside the empty far end of the hit rectangle, away from body strokes.
  await page.mouse.click(hit.x + hit.width / 2, hit.y + 8);
  await expect(page.locator(".selection-box")).toBeVisible();
  const selection = (await page.locator(".selection-box").boundingBox())!;
  expect(selection.height).toBeGreaterThan(body.height);
  await page.getByRole("button", { name: "Zoom in", exact: true }).click();
  const after = (await page.locator(".schematic [data-native-box]").boundingBox())!;
  expect(after.height / body.height).toBeCloseTo(1.25, 5);
});

test("measured upright text extends fit and hit bounds, and absent fonts are named", async ({ page }) =>
{
  const state = nativeSnapshot();
  const text = state.symbols[0].primitives.find((primitive) => primitive.type === "text")!;
  if (text.type !== "text") { throw new Error("text fixture missing"); }
  text.text = "W".repeat(80); text.overbars = []; text.emSize = 3;
  state.symbols[0].primitives = [text]; state.parts[0].pins = [];
  state.parts[0].rotation = "Quarter"; state.parts[0].mirrored = true;
  await showSnapshot(page, state);
  const glyph = page.locator(".schematic [data-native-text]");
  await expect(glyph).toBeVisible();
  await page.getByRole("button", { name: "Fit", exact: true }).click();
  const sheet = (await page.locator(".schematic").boundingBox())!;
  const ink = (await glyph.boundingBox())!;
  const hit = (await page.locator(".part-hit").boundingBox())!;
  expect(ink.x).toBeGreaterThanOrEqual(sheet.x); expect(ink.y).toBeGreaterThanOrEqual(sheet.y);
  expect(ink.x + ink.width).toBeLessThanOrEqual(sheet.x + sheet.width);
  expect(ink.y + ink.height).toBeLessThanOrEqual(sheet.y + sheet.height);
  expect(hit.x).toBeLessThanOrEqual(ink.x); expect(hit.x + hit.width).toBeGreaterThanOrEqual(ink.x + ink.width);
  await page.mouse.click(ink.x + ink.width - 2, ink.y + ink.height / 2);
  await expect(page.locator(".selection-box")).toBeVisible();
  text.font = "TIARA deliberately absent font 31fbb7";
  await showSnapshot(page, state);
  await expect(page.locator(".schematic [data-native-text-error]")).toContainText(`${text.font} is not installed`);
  await expect(page.locator(".schematic [data-native-text]")).toHaveCount(0);
});

test("native ellipse and filled quarter arcs keep source paint through orientation and display scaling", async ({ page }) =>
{
  const state = nativeSnapshot(); state.parts[0].pins = [];
  state.symbols[0].primitives = [
    { type: "shape", mode: "quarterArc", from: { x: 0, y: 0 }, to: { x: 4, y: 4 }, stroke: [255, 0, 0], fill: [0, 255, 0], width: 0.5 },
    { type: "shape", mode: "ellipse", from: { x: 6, y: 0 }, to: { x: 10, y: 4 }, stroke: [255, 0, 0], fill: null, width: 0.5 },
  ];
  state.parts = [1, 2, 3, 4].flatMap((quadrant) => orientations.map((orientation, index) => ({ ...structuredClone(state.parts[0]), ...orientation, id: (quadrant - 1) * 8 + index + 1 })));
  state.symbols = state.parts.map((part, index) =>
  {
    const symbol = { ...structuredClone(state.symbols[0]), id: part.id };
    const arc = symbol.primitives[0];
    if (arc.type === "shape") { arc.to = { x: Math.floor(index / 8) % 2 === 0 ? 4 : -4, y: index < 16 ? 4 : -4 }; }
    return symbol;
  });
  await showSnapshot(page, state);
  const samples = await page.evaluate(async () =>
  {
    const results = [];
    for (const element of document.querySelectorAll<SVGGElement>(".schematic [data-part-geometry]"))
    {
      const matrix = element.transform.baseVal.consolidate()!.matrix;
      const arc = element.querySelector<SVGPathElement>("[data-native-arc]")!;
      const end = arc.getPointAtLength(arc.getTotalLength());
      const sx = Math.sign(end.x), sy = Math.sign(end.y);
      for (const scale of [0.5, 1, 1.5, 2, 3, 4])
      {
        const source = `<svg xmlns="http://www.w3.org/2000/svg" width="${280 * scale}" height="${280 * scale}" viewBox="-140 -140 280 280"><rect x="-140" y="-140" width="280" height="280" fill="white"/>${element.outerHTML}</svg>`;
        const image = new Image(); image.src = `data:image/svg+xml,${encodeURIComponent(source)}`; await image.decode();
        const canvas = document.createElement("canvas"); canvas.width = canvas.height = 280 * scale;
        const context = canvas.getContext("2d")!; context.drawImage(image, 0, 0);
        const pixel = (x: number, y: number) =>
        {
          const point = new DOMPoint(x, y).matrixTransform(matrix);
          return [...context.getImageData(Math.floor((point.x + 140) * scale), Math.floor((point.y + 140) * scale), 1, 1).data].slice(0, 3);
        };
        results.push({ fill: pixel(sx * 12, sy * 36), radial: pixel(sx * 0.5, sy * 24), emptyCorner: pixel(73, 1), emptyCenter: pixel(96, 24),
          arc: pixel(sx * 48 / Math.SQRT2, sy * (48 - 48 / Math.SQRT2)), ellipse: pixel(96, 0) });
      }
    }
    return results;
  });
  for (const sample of samples)
  {
    expect(sample.fill).toEqual([0, 255, 0]);
    expect(sample.radial[0]).toBeLessThan(150); // Fill edge has no red radial outline.
    expect(sample.emptyCorner).toEqual([255, 255, 255]); expect(sample.emptyCenter).toEqual([255, 255, 255]);
    for (const edge of [sample.arc, sample.ellipse]) { expect(edge[0]).toBeGreaterThan(200); expect(edge[1]).toBeLessThan(150); }
  }
});

test("native inspection selects without sending edit or solver commands", async ({ page }) =>
{
  const state = nativeSnapshot();
  state.symbols[0].class = 0x204;
  state.symbols[0].name = "Terminal";
  state.symbols[0].primitives = [];
  state.symbols[0].bounds = { left: 0, top: 0, right: 0, bottom: 0 };
  state.parts[0].pins = [{ name: "1", offset: { x: 0, y: 0 } }];
  await showSnapshot(page, state);
  await page.locator(".schematic .pin").click();
  await expect(page.locator(".property-title small")).toHaveText("Terminal");
  await expect(page.locator(".schematic .unknown-symbol")).toHaveCount(0);
  await expect(page.getByRole("textbox", { name: "Component value" })).toBeDisabled();
  await expect(page.getByRole("button", { name: /Resistor/ })).toBeDisabled();
  await expect(page.getByRole("button", { name: "Run DC", exact: true })).toBeDisabled();
  await page.locator(".schematic").focus();
  for (const key of ["ArrowRight", "Delete", "Space", "r", "w"]) { await page.keyboard.press(key); }
  const calls = await page.evaluate(() => (window as unknown as { __testCalls: { command: string; args: { edit?: Edit } }[] }).__testCalls);
  expect(calls.filter((call) => call.command === "edit").map((call) => call.args.edit?.type)).toEqual(["select"]);
  expect(calls.some((call) => ["operating_point", "analysis_run"].includes(call.command))).toBe(false);
});

test("editable native circuits route edits and offer the DC operating point", async ({ page }) =>
{
  const state = nativeSnapshot(); state.access = "edit";
  await showSnapshot(page, state);
  await page.locator(".part-hit").click();
  const value = page.getByRole("textbox", { name: "Component value" });
  await expect(value).toBeEnabled();
  await value.fill("2k"); await value.press("Tab");
  await expect(page.locator(".part-value")).toHaveText("2k");
  const sheet = page.getByRole("application", { name: "Schematic sheet" });
  await sheet.focus(); await sheet.press("ArrowRight");
  await expect(page.locator("[data-part-id='1']")).toHaveAttribute("transform", "translate(252 240)");
  await expect(page.getByRole("button", { name: "Rotate clockwise", exact: true })).toBeEnabled();
  await expect(page.getByRole("button", { name: "Run DC", exact: true })).toBeEnabled();
  await sheet.press("F5");
  await page.getByRole("tab", { name: "Netlist", exact: true }).click();
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await expect(page.getByRole("menuitem", { name: "SPICE netlist" })).toBeDisabled();
  await page.locator('[data-command-id="DCAnalysis"]').hover();
  await expect(page.locator('[data-command-id="CalculateOperatingPoint"]')).toBeEnabled();
  const calls = await page.evaluate(() => (window as unknown as { __testCalls: { command: string; args: { edit?: Edit } }[] }).__testCalls);
  expect(calls.filter((call) => call.command === "edit").map((call) => call.args.edit?.type)).toEqual(["select", "value", "move"]);
  expect(calls.some((call) => ["operating_point", "analysis_run", "netlist"].includes(call.command))).toBe(false);
});

test("native Ground keeps movement but disables unproven transform routes", async ({ page }) =>
{
  const state = nativeSnapshot(); state.access = "edit";
  Object.assign(state.parts[0], { kind: "GND", label: "", value: "", pins: [{ name: "0", offset: { x: 0, y: 0 } }] });
  Object.assign(state.symbols[0], { class: 0x203, name: "GND" });
  await showSnapshot(page, state);
  await page.locator(".part-hit").click();
  await expect(page.getByRole("button", { name: "Rotate clockwise", exact: true })).toBeDisabled();
  const sheet = page.getByRole("application", { name: "Schematic sheet" });
  await sheet.focus(); await sheet.press("Space");
  await sheet.press("ArrowRight");
  await expect(page.locator("[data-part-id='1']")).toHaveAttribute("transform", "translate(252 240)");
  await page.getByRole("menuitem", { name: "Edit", exact: true }).click();
  await expect(page.locator('[data-command-id="mnRotateRight"]')).toBeDisabled();
  await expect(page.getByRole("menuitem", { name: "Mirror", exact: true })).toBeDisabled();
  const calls = await page.evaluate(() => (window as unknown as { __testCalls: { command: string; args: { edit?: Edit } }[] }).__testCalls);
  expect(calls.filter((call) => call.command === "edit").map((call) => call.args.edit?.type)).toEqual(["select", "move"]);
});

test("the native stock palette places Ground through the schematic edit command", async ({ page }) =>
{
  const state = nativeSnapshot();
  state.access = "edit";
  await showSnapshot(page, state, "/", [{ id: "basic", name: "Basic",
    entries: [{ id: "id_component_ground", name: "Ground", kind: "GND", category: null }] }]);
  await page.getByLabel("Component group").selectOption({ label: "Ground" });
  await expect(page.locator('[data-component-id="basic-ProtectiveEarth"]')).toBeDisabled();
  const ground = page.locator('[data-component-id="id_component_ground"]');
  await expect(ground).toBeEnabled();
  await ground.click();
  await page.getByRole("application", { name: "Schematic sheet" }).click({ position: { x: 100, y: 120 } });
  await expect.poll(() => page.evaluate(() => (window as unknown as {
    __testCalls: { command: string; args: { edit?: Edit } }[];
  }).__testCalls.find((call) => call.command === "edit")?.args.edit)).toMatchObject({ type: "place", kind: "GND" });
});

test("a catalogue model named R cannot fall back to the owned resistor body", async ({ page }) =>
{
  const state = { ...structuredClone(emptySnapshot), parts: [{ ...nativeSnapshot().parts[0],
    pins: [{ name: "1", offset: { x: -3, y: 0 } }, { name: "2", offset: { x: 3, y: 0 } }],
    catalogue: { catalogue: "owned.tld", name: "R", maker: "Owned", category: "Owned", kind: "Subcircuit" as const,
      symbol: { Stored: { library: "Missing", device: "Missing" } }, model_pins: ["1", "2"] } }] };
  await showSnapshot(page, state);
  await expect(page.locator(".schematic .unknown-symbol")).toHaveCount(1);
  await expect(page.getByRole("button", { name: "Run DC", exact: true })).toBeDisabled();
  await expect(page.locator(".schematic .pin")).toHaveCount(2);
});

test("unknown native and incompatible TSM layouts keep placeholders and stored pins", async ({ page }) =>
{
  const state = nativeSnapshot();
  state.symbols[0] = { ...state.symbols[0], available: false, class: 0x220, name: "Unknown native symbol",
    primitives: [], notices: ["Native class 0x0220 has no verified stock symbol."] };
  await showSnapshot(page, state);
  await expect(page.locator(".schematic .unknown-symbol")).toHaveCount(1);
  await expect(page.locator("[data-native-body]")).toHaveCount(0);
  await expect(page.locator(".schematic .pin")).toHaveCount(2);
  await expect(page.locator(".part title")).toContainText("0x0220");
  const tsm = nativeSnapshot();
  tsm.format = "tsm"; tsm.access = "edit"; tsm.symbols = [];
  tsm.parts[0].pins[1].offset = { x: -5, y: 0 };
  await showSnapshot(page, tsm);
  await expect(page.locator(".schematic .unknown-symbol")).toHaveCount(1);
  await expect(page.locator(".schematic .pin:last-child")).toHaveAttribute("cx", "-60");
});

test("picture rectangles keep color, transparency and theme ink across zoom and display scales", async ({ page }) =>
{
  const state = nativeSnapshot();
  const colorPicture = structuredClone(state.symbols[0].primitives.find((primitive) => primitive.type === "picture")!);
  if (colorPicture.type !== "picture") { throw new Error("owned picture fixture missing"); }
  const grayPicture = { ...structuredClone(colorPicture), monochrome: true,
    runs: [{ x: 1, y: 0, width: 1, height: 1, rgb: [128, 128, 128] as [number, number, number] }] };
  grayPicture.at.y = 0.5;
  state.symbols[0].primitives = [colorPicture, grayPicture];
  await showSnapshot(page, state);
  for (const light of [false, true])
  {
    if (light) { await page.getByRole("button", { name: "Toggle theme" }).click(); }
    const samples = await page.evaluate(async () =>
    {
      const source = [...document.querySelectorAll(".schematic [data-native-picture]")].map((element) => element.outerHTML).join("");
      const paper = getComputedStyle(document.querySelector(".canvas-area")!).backgroundColor;
      const ink = getComputedStyle(document.querySelector(".part")!).color;
      const rgb = (text: string) => text.match(/[\d.]+/g)!.slice(0, 3).map(Number);
      const results = [];
      for (const zoom of [0.5, 1, 2])
      {
        for (const dpi of [1, 1.5, 2])
        {
          const scale = zoom * dpi;
          const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${36 * scale}" height="${36 * scale}" viewBox="0 -12 36 36"><rect x="0" y="-12" width="36" height="36" fill="${paper}"/><g color="${ink}">${source}</g></svg>`;
          const image = new Image();
          image.src = `data:image/svg+xml,${encodeURIComponent(svg)}`;
          await image.decode();
          const canvas = document.createElement("canvas"); canvas.width = 36 * scale; canvas.height = 36 * scale;
          const context = canvas.getContext("2d")!; context.drawImage(image, 0, 0);
          const pixel = (x: number, y: number) => [...context.getImageData(Math.floor(x * scale), Math.floor((y + 12) * scale), 1, 1).data].slice(0, 3);
          results.push({ scale, green: pixel(14.25, -5.25), key: pixel(12.75, -5.25), gray: pixel(14.25, 6.75), paper: rgb(paper), ink: rgb(ink) });
        }
      }
      return results;
    });
    for (const sample of samples)
    {
      expect(sample.green, `color at scale ${sample.scale}`).toEqual([0, 255, 0]);
      expect(sample.key, `key at scale ${sample.scale}`).toEqual(sample.paper);
      sample.gray.forEach((value, index) => expect(Math.abs(value - (sample.ink[index] * (127 / 255) + sample.paper[index] * (128 / 255)))).toBeLessThanOrEqual(2));
    }
  }
});

test("orientation and bounds helpers include complete native geometry", () =>
{
  const state = nativeSnapshot();
  for (const orientation of orientations)
  {
    Object.assign(state.parts[0], orientation);
    const end = orientPoint(state.parts[0], { x: 5, y: 0 });
    expect({ x: state.parts[0].at.x + end.x, y: state.parts[0].at.y + end.y }).toEqual(orientation.end);
  }
  state.parts[0].rotation = "Quarter"; state.parts[0].mirrored = true;
  state.symbols[0].bounds = { left: -10, top: -2, right: 100, bottom: 6 };
  expect(worldBounds(state.parts[0], state.symbols[0])).toEqual({ left: 14, top: -80, right: 22, bottom: 30 });
});

test("unrecognized TSM kind names cannot resolve through object prototype properties", async ({ page }) =>
{
  for (const kind of ["constructor", "toString", "__proto__"])
  {
    const state = nativeSnapshot(); state.format = "tsm"; state.access = "edit"; state.symbols = [];
    state.parts[0].kind = kind; state.parts[0].pins = [];
    await showSnapshot(page, state);
    await expect(page.locator(".schematic .unknown-symbol")).toHaveCount(1);
  }
});

for (const dpi of [1, 1.5, 2])
{
  test(`native geometry keeps logical units at browser display scale ${dpi}`, async ({ browser }) =>
  {
    const context = await browser.newContext({ viewport: { width: 1440, height: 960 }, deviceScaleFactor: dpi });
    try
    {
      const page = await context.newPage();
      const state = nativeSnapshot();
      state.parts[0].rotation = "Quarter"; state.parts[0].mirrored = true;
      await showSnapshot(page, state, "http://127.0.0.1:1420/");
      expect(await page.evaluate(() => window.devicePixelRatio)).toBe(dpi);
      await page.getByRole("button", { name: "Zoom in", exact: true }).click();
      const box = (await page.locator(".schematic [data-native-box]").boundingBox())!;
      // Source pen width is one native unit: 1/8 grid unit, or 1.5 CSS units.
      expect(box.width).toBeCloseTo((12 + 1.5) * 1.25, 5);
      expect(box.height).toBeCloseTo((36 + 1.5) * 1.25, 5);
      const points = await page.evaluate(() =>
      {
        const pin = document.querySelector(".schematic .pin:last-child") as SVGCircleElement;
        const line = document.querySelector(".schematic [data-native-line]") as SVGLineElement;
        const pinAt = new DOMPoint(pin.cx.baseVal.value, pin.cy.baseVal.value).matrixTransform(pin.getScreenCTM()!);
        const bodyAt = new DOMPoint(line.x2.baseVal.value, line.y2.baseVal.value).matrixTransform(line.getScreenCTM()!);
        return { dx: pinAt.x - bodyAt.x, dy: pinAt.y - bodyAt.y };
      });
      expect(points.dx).toBeCloseTo(0, 6); expect(points.dy).toBeCloseTo(0, 6);
    }
    finally { await context.close(); }
  });
}

test("packaged CSP permits native geometry without external image assets", async ({ page }) =>
{
  const config = JSON.parse(readFileSync(new URL("../src-tauri/tauri.conf.json", import.meta.url), "utf8"));
  await page.route("http://127.0.0.1:1422/", async (route) =>
  {
    const response = await route.fetch();
    await route.fulfill({ response, headers: { ...response.headers(), "content-security-policy": config.app.security.csp } });
  });
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await showSnapshot(page, nativeSnapshot(), "http://127.0.0.1:1422/");
  await expect(page.locator(".schematic [data-native-box]")).toBeVisible();
  await expect(page.locator(".schematic [data-native-picture] rect")).toHaveCount(2);
  await expect(page.locator(".schematic [data-native-text]")).toBeVisible();
  expect(errors).toEqual([]);
});
