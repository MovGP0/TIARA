import { expect, test } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import { readFileSync } from "node:fs";
import { emptySnapshot } from "../src/types";
import { snap, worldPoint } from "../src/geometry";
import type { Part, PartSymbol, Snapshot } from "../src/types";

const symbol: PartSymbol = JSON.parse(readFileSync(new URL("./fixtures/native-symbol.json", import.meta.url), "utf8"));
const part: Part = { id: 1, kind: "OWNED_MODEL", label: "OWNED_MODEL1", value: "", at: { x: 0, y: 0 }, rotation: "None", mirrored: false,
  hidden: false, locked: false, pins: [{ name: "IN", offset: { x: 0, y: 0 } }, { name: "OUT", offset: { x: 5, y: 0 } }],
  catalogue: { catalogue: "owned.tld", name: "OWNED_MODEL", maker: "Owned maker", category: "Owned", kind: "Subcircuit", symbol: { Stored: { library: "Owned", device: "Owned" } }, model_pins: ["IN", "OUT"] } };

test("closed model polygons keep paint and join their leads in preview and placed rendering", async ({ page }) =>
{
  const drawing = structuredClone(symbol);
  drawing.primitives = [
    { type: "line", from: { x: -4, y: -2 }, to: { x: -3, y: -2 } },
    { type: "line", from: { x: -4, y: 2 }, to: { x: -3, y: 2 } },
    { type: "line", from: { x: 3, y: 0 }, to: { x: 4, y: 0 } },
    { type: "polygon", points: [{ x: -3, y: -3 }, { x: 3, y: 0 }, { x: -3, y: 3 }], stroke: [12, 34, 56], fill: [65, 43, 21], width: 0.25 },
  ];
  await start(page, "tsm", false, false, drawing);
  const preview = page.getByLabel("Model symbol preview");
  await expect(preview.locator("[data-native-polygon]")).toHaveCount(1);
  await page.getByRole("button", { name: "Place model", exact: true }).click();
  await page.locator(".schematic").click({ position: { x: 230, y: 190 } });
  for (const container of [preview, page.locator('[data-part-id="1"]')])
  {
    const polygon = container.locator("[data-native-polygon]");
    await expect(polygon).toHaveAttribute("points", "-36,-36 36,0 -36,36");
    await expect(polygon).toHaveCSS("stroke", "rgb(12, 34, 56)");
    await expect(polygon).toHaveCSS("fill", "rgb(65, 43, 21)");
    await expect(polygon).toHaveCSS("stroke-width", "3px");
    // A polygon closes the left side. An SVG polyline would leave it open.
    expect(await polygon.evaluate((element) => element.tagName)).toBe("polygon");
    await expect(container.locator("[data-native-line]")).toHaveCount(3);
  }
});

async function start(page: import("@playwright/test").Page, format: Snapshot["format"] = "tsm", missing = false, delayed = false, drawing = symbol)
{
  await mockTauri(page, ({ empty, part, symbol, format, missing, delayed }) =>
  {
    const state = { ...empty, format };
    const calls: unknown[] = [];
    let drawings = symbol;
    Object.assign(window, { isTauri: true, __calls: calls, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      calls.push({ command, args });
      if (command === "library_snapshot") { return { installed: true, totalModels: 1, categories: ["Owned"], groups: [] }; }
      if (command === "catalogue_search") { return { total: delayed ? 2 : 1, offset: 0, limit: 100, entries: [
        { id: 7, name: "OWNED_MODEL", maker: "Owned maker", category: "Owned", kind: "SUBCKT", pins: ["IN", "OUT"], reason: "" },
        ...(delayed ? [{ id: 8, name: "OTHER_MODEL", maker: "Owned maker", category: "Owned", kind: "SUBCKT", pins: ["IN", "OUT"], reason: "" }] : []),
      ] }; }
      if (command === "model_preview")
      {
        if (missing) { throw new Error("OWNED_MODEL: installed symbol or pins unavailable."); }
        if (delayed && args.id === 7)
        {
          return new Promise((resolve) => Object.assign(window, { __finishPreview: () => resolve({ part, symbol }) }));
        }
        return { part, symbol: { ...drawings, id: part.id, class: null, name: part.kind } };
      }
      if (command === "place_model")
      {
        const placed = { ...part, at: args.at as { x: number; y: number } };
        state.parts = [placed]; state.symbols = [{ ...drawings, id: part.id, class: null, name: part.kind }];
      }
      if (command === "reread_symbol_database")
      {
        drawings = { ...symbol, primitives: [...symbol.primitives, { type: "line", from: { x: 0, y: 1 }, to: { x: 4, y: 1 } }] };
        state.symbols = state.symbols.map((placed) => ({ ...placed, primitives: drawings.primitives }));
      }
      return structuredClone(state);
    } } });
  }, { empty: emptySnapshot, part, symbol: drawing, format, missing, delayed });
  await page.goto("/");
  await page.getByRole("tab", { name: "Installed models", exact: true }).click();
  await page.getByRole("button", { name: "OWNED_MODEL", exact: true }).click();
}

test("Re-read symbol database refreshes the sheet and selected model preview", async function rereadsSymbolDatabaseFromTools({ page })
{
  await start(page);
  const preview = page.getByLabel("Model symbol preview");
  const lines = symbol.primitives.filter((primitive) => primitive.type === "line").length;
  await expect(preview.locator("[data-native-line]")).toHaveCount(lines);
  await page.getByRole("button", { name: "Place model", exact: true }).click();
  await page.locator(".schematic").click({ position: { x: 230, y: 190 } });
  const placed = page.locator('.schematic [data-part-id="1"]');
  await expect(placed.locator("[data-native-line]")).toHaveCount(lines);

  await page.getByRole("menuitem", { name: "Tools", exact: true }).click();
  await page.getByRole("menuitem", { name: "Re-read symbol database", exact: true }).click();
  await expect(placed.locator("[data-native-line]")).toHaveCount(lines + 1);
  await expect(preview.locator("[data-native-line]")).toHaveCount(lines + 1);
  await expect(preview).toHaveAttribute("data-model-id", "7");
  await expect(page.getByRole("tab", { name: "Installed models", exact: true })).toHaveAttribute("aria-selected", "true");

  const calls = await page.evaluate(() => (window as unknown as { __calls: { command: string; args: unknown }[] }).__calls);
  expect(calls.filter(({ command }) => command === "reread_symbol_database")).toHaveLength(1);
  expect(calls.filter(({ command }) => command === "catalogue_search")).toHaveLength(1);
  expect(calls.some(({ command }) => command === "reload_library")).toBe(false);
});

test("installed model neutral ink follows each theme in the preview and placed symbol", async ({ page }) =>
{
  const drawing = structuredClone(symbol);
  const text = drawing.primitives.find((primitive) => primitive.type === "text")!;
  drawing.primitives = [
    { type: "line", from: { x: 0, y: 0 }, to: { x: 5, y: 0 } },
    { type: "shape", mode: "rectangle", from: { x: 1, y: -1 }, to: { x: 4, y: 1 }, stroke: [0, 0, 0], fill: [255, 255, 255], width: 0 },
    { ...text, text: "MODEL", color: [0, 0, 0], overbars: [] },
    { type: "shape", mode: "ellipse", from: { x: 2, y: -0.5 }, to: { x: 3, y: 0.5 }, stroke: [255, 0, 0], fill: [0, 255, 0], width: 0 },
  ];
  await start(page, "tsm", false, false, drawing);
  const preview = page.getByLabel("Model symbol preview");
  await expect(preview.locator("[data-native-text]")).toBeVisible();
  await page.getByRole("button", { name: "Place model", exact: true }).click();
  await page.locator(".schematic").click({ position: { x: 230, y: 190 } });
  for (const theme of ["dark", "light"])
  {
    if (theme === "light") { await page.getByRole("button", { name: "Toggle theme", exact: true }).click(); }
    for (const [container, paper] of [[preview, "--panel"], [page.locator('[data-part-id="1"]'), "--sheet"]] as const)
    {
      await expect(container.locator("[data-native-text]")).toBeVisible();
      const paint = await container.evaluate((container, paper) =>
      {
        const read = (query: string) => getComputedStyle(container.querySelector(query)!);
        const probe = document.createElement("span"); probe.style.color = `var(${paper})`; container.append(probe);
        const background = getComputedStyle(probe).color; probe.remove();
        return { foreground: getComputedStyle(container).color, background,
          line: read("[data-native-line]").stroke, box: read("[data-native-box]").stroke, fill: read("[data-native-box]").fill,
          text: read("[data-native-text]").fill, colorStroke: read("[data-native-ellipse]").stroke, colorFill: read("[data-native-ellipse]").fill };
      }, paper);
      expect(paint.line).toBe(paint.foreground);
      expect(paint.box).toBe(paint.foreground);
      expect(paint.text).toBe(paint.foreground);
      expect(paint.fill).toBe(paint.background);
      expect([paint.colorStroke, paint.colorFill]).toEqual(["rgb(255, 0, 0)", "rgb(0, 255, 0)"]);
    }
  }
});

test("installed model preview and placement use the selected inventory ID and snapped coordinates", async ({ page }) =>
{
  await start(page);
  await expect(page.getByLabel("Model symbol preview").locator("[data-native-body]")).toHaveCount(1);
  await expect(page.getByRole("button", { name: "Place model", exact: true })).toBeEnabled();
  await page.getByRole("button", { name: "Place model", exact: true }).click();
  const sheet = page.locator(".schematic");
  const camera = { x: Number(await sheet.getAttribute("data-camera-x")), y: Number(await sheet.getAttribute("data-camera-y")), scale: Number(await sheet.getAttribute("data-zoom")) };
  await sheet.click({ position: { x: 230, y: 190 } });
  await expect(page.locator(".schematic [data-native-body]")).toHaveCount(1);
  await expect(page.getByRole("button", { name: "Run DC", exact: true })).toBeDisabled();
  const calls = await page.evaluate(() => (window as unknown as { __calls: { command: string; args: unknown }[] }).__calls);
  expect(calls).toContainEqual({ command: "model_preview", args: { id: 7 } });
  expect(calls).toContainEqual({ command: "place_model", args: { id: 7, at: snap(worldPoint({ x: 230, y: 190 }, camera)) } });
});

test("missing model geometry gives a named refusal and cannot activate placement", async ({ page }) =>
{
  await start(page, "tsm", true);
  await expect(page.getByRole("alert")).toContainText("installed symbol or pins unavailable");
  await expect(page.getByRole("button", { name: "Place model", exact: true })).toBeDisabled();
});

test("native circuits can inspect a model but cannot request unsupported placement", async ({ page }) =>
{
  await start(page, "tsc");
  await expect(page.getByLabel("Model symbol preview")).toBeVisible();
  await expect(page.getByRole("button", { name: "Place model", exact: true })).toBeDisabled();
  await expect(page.getByText("Catalogue model placement into native TSC is not supported yet.")).toBeVisible();
});

test("a late preview cannot replace a newly selected model or activate stale placement", async ({ page }) =>
{
  await start(page, "tsm", false, true);
  await expect(page.getByText("Loading symbol…")).toBeVisible();
  await expect(page.getByRole("button", { name: "Place model", exact: true })).toBeDisabled();
  await page.getByRole("button", { name: "OTHER_MODEL", exact: true }).click();
  await expect(page.getByLabel("Model symbol preview")).toHaveAttribute("data-model-id", "8");
  await page.evaluate(async () =>
  {
    (window as unknown as { __finishPreview: () => void }).__finishPreview();
    await new Promise(requestAnimationFrame);
  });
  await expect(page.getByLabel("Model symbol preview")).toHaveAttribute("data-model-id", "8");
  await page.getByRole("button", { name: "Place model", exact: true }).click();
  await page.locator(".schematic").click({ position: { x: 250, y: 190 } });
  const calls = await page.evaluate(() => (window as unknown as { __calls: { command: string; args: { id: number } }[] }).__calls);
  expect(calls.filter((call) => call.command === "place_model").map((call) => call.args.id)).toEqual([8]);
});

async function registry(page: import("@playwright/test").Page, format: Snapshot["format"] = "tsm", delayed = false)
{
  await mockTauri(page, ({ empty, part, symbol, format, delayed }) =>
  {
    const state = { ...structuredClone(empty), format };
    const calls: unknown[] = [];
    const nodesetKey = "library-fixture:id_component_nodeset1";
    const nodeset = { ...part, registry: undefined, kind: "Nodeset1", label: "NS1", value: "0",
      pins: [{ name: "+", offset: { x: 0, y: 0 } }] };
    const nodesetSymbol = { ...symbol, class: 0x0254, name: "Nodeset1" };
    Object.assign(window, { isTauri: true, __calls: calls, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      calls.push({ command, args });
      if (command === "library_snapshot") { return { installed: true, totalModels: 0, categories: [], groups: [{ id: "basic", name: "Basic", entries: [
        { id: "id_component_potentiometer", key: "library-fixture:id_component_potentiometer", name: "Potentiometer", kind: null, category: null },
        { id: "family", name: "Transformers", kind: null, category: null, variants: [
          { id: "family@46", key: "library-fixture:family@46", name: "Two winding transformer", kind: null, category: null },
          { id: "family@47", key: "library-fixture:family@47", name: "Centre tap transformer", kind: null, category: null },
        ] },
      ] }, { id: "special", name: "Special", entries: [
        { id: "id_component_nodeset1", key: nodesetKey, name: "Nodeset1", kind: null, nativeKind: "Nodeset1", category: null },
      ] }] }; }
      if (command === "component_preview")
      {
        if (delayed && args.id === "library-fixture:family@46") { return new Promise((resolve) => Object.assign(window, { __finishComponent: () => resolve({ part, symbol }) })); }
        if (args.id === nodesetKey) { return { part: nodeset, symbol: nodesetSymbol }; }
        return { part, symbol };
      }
      if (command === "place_component")
      {
        const placingNodeset = args.id === nodesetKey;
        state.parts = [{ ...(placingNodeset ? nodeset : part), at: args.at as { x: number; y: number } }];
        state.symbols = [placingNodeset ? nodesetSymbol : symbol];
        if (placingNodeset) { state.selected = [nodeset.id]; }
      }
      if (command === "component_properties") { return { session: "nodeset-properties", part: state.parts[0] }; }
      if (command === "apply_component_properties") { state.parts[0].value = args.value as string; }
      return structuredClone(state);
    } } });
  }, { empty: emptySnapshot, part: { ...part, catalogue: undefined, registry: { id: "id_component_potentiometer", name: "Potentiometer", code: 36, handler: "TPotenciometer", library: "AnaComps.dll", symbol: { Default: "36" }, designator: "P" } }, symbol, format, delayed });
  await page.goto("/");
}

test("registry components keep their identity and use the component command", async ({ page }) =>
{
  await registry(page);
  await page.locator('[data-component-id="id_component_potentiometer"]').click();
  await expect(page.getByLabel("Component symbol preview")).toBeVisible();
  await page.getByRole("button", { name: "Place component", exact: true }).click();
  await page.locator(".schematic").click({ position: { x: 250, y: 190 } });
  await expect(page.locator(".schematic [data-native-body]")).toHaveCount(1);
  await expect(page.getByRole("button", { name: "Run DC", exact: true })).toBeDisabled();
  const calls = await page.evaluate(() => (window as unknown as { __calls: { command: string; args: { id?: string } }[] }).__calls);
  expect(calls.filter((call) => call.command === "place_component").map((call) => call.args.id)).toEqual(["library-fixture:id_component_potentiometer"]);
});

test("variant selection cancels old placement and ignores a late preview", async ({ page }) =>
{
  await registry(page, "tsm", true);
  await page.locator('.palette [data-component-id="family"]').click();
  await expect(page.getByText("Loading symbol…", { exact: true })).toBeVisible();
  await expect(page.getByRole("button", { name: "Place component", exact: true })).toBeDisabled();
  await page.getByLabel("Component variant").selectOption("family@47");
  await expect(page.getByLabel("Component symbol preview")).toHaveAttribute("data-component-id", "family@47");
  await page.evaluate(async () =>
  {
    (window as unknown as { __finishComponent: () => void }).__finishComponent();
    await new Promise(requestAnimationFrame);
  });
  await expect(page.getByLabel("Component symbol preview")).toHaveAttribute("data-component-id", "family@47");
  await page.getByRole("button", { name: "Place component", exact: true }).click();
  await page.locator(".schematic").click({ position: { x: 250, y: 190 } });
  await page.getByLabel("Component variant").selectOption("family@46");
  await page.locator(".schematic").click({ position: { x: 300, y: 190 } });
  const ids = await page.evaluate(() => (window as unknown as { __calls: { command: string; args: { id?: string } }[] }).__calls.filter((call) => call.command === "place_component").map((call) => call.args.id));
  expect(ids).toEqual(["library-fixture:family@47"]);
});

test("native circuits can preview registry components while unsupported native creation stays disabled", async ({ page }) =>
{
  await registry(page, "tsc");
  await page.locator('.palette [data-component-id="id_component_potentiometer"]').click();
  await expect(page.getByLabel("Component symbol preview")).toBeVisible();
  await expect(page.getByRole("button", { name: "Place component", exact: true })).toBeDisabled();
  await expect(page.getByText("Registry component placement into native TSC is not supported yet.")).toBeVisible();
});

test("the Special palette places native Nodeset1 and sends the edited voltage", async ({ page }) =>
{
  await registry(page, "tsc");
  await page.getByRole("combobox", { name: "Component group" }).selectOption("special");
  await page.getByRole("button", { name: "Nodeset1", exact: true }).click();
  await expect(page.getByLabel("Component symbol preview")).toBeVisible();
  await page.getByRole("button", { name: "Place component", exact: true }).click();
  await page.locator(".schematic").click({ position: { x: 250, y: 190 } });
  await expect(page.locator(".schematic .part-label")).toHaveText("NS1");
  await page.getByRole("button", { name: "Edit component properties" }).click();
  const dialog = page.getByRole("dialog", { name: "Properties of Nodeset1", exact: true });
  await dialog.getByLabel("Voltage (V)", { exact: true }).fill("700m");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  const calls = await page.evaluate(() => (window as unknown as { __calls: { command: string; args: unknown }[] }).__calls);
  expect(calls).toContainEqual({ command: "place_component", args: {
    id: "library-fixture:id_component_nodeset1", at: expect.objectContaining({ x: expect.any(Number), y: expect.any(Number) }),
  } });
  expect(calls).toContainEqual({ command: "apply_component_properties", args: {
    session: "nodeset-properties", label: "NS1", value: "700m",
  } });
});
