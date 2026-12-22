import { expect, test } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { readFileSync } from "node:fs";
import { SymbolBody } from "../src/Symbol";
import { draftSymbols } from "../src/draftSymbols";
import { emptySnapshot } from "../src/types";
import type { Part, Point, Snapshot } from "../src/types";

// These independent baselines preserve the five user-approved symbols.
// Do not regenerate them automatically when production geometry changes.
const approved = [
  { kind: "R", body: '<path d="M-36 0h14v-9h44v18h-44v-9m44 0h14"></path>', pins: [[-3, 0], [3, 0]], names: ["1", "2"] },
  { kind: "L", body: '<path d="M-36 0h12c0-18 12-18 12 0 0-18 12-18 12 0 0-18 12-18 12 0 0-18 12-18 12 0h12"></path>', pins: [[-3, 0], [3, 0]], names: ["1", "2"] },
  { kind: "C", body: '<path d="M-36 0h30m0-16v32m12-32v32m0-16h30"></path>', pins: [[-3, 0], [3, 0]], names: ["1", "2"] },
  { kind: "V", body: '<path d="M0-36v16m0 40v16m-5-44h10m-5-5v10m-5 16h10"></path><circle cx="0" cy="0" r="20"></circle>', pins: [[0, -3], [0, 3]], names: ["+", "-"] },
  { kind: "GND", body: '<path d="M0 0V24"></path><path d="M-15 24H15"></path><path d="M-12 31.5H12"></path><path d="M-7.5 39H7.5"></path>', pins: [[0, 0]], names: ["0"] },
];
const rotations: Part["rotation"][] = ["None", "Quarter", "Half", "ThreeQuarters"];
const approvedPalette = [
  { id: "resistor", body: '<path d="M3 16H9M23 16H29" stroke-width="1.6"/><rect x="9" y="12" width="14" height="8" rx="0.6"/>' },
  { id: "inductor", body: '<path d="M3 19H6C6 8 11 8 11 19C11 8 16 8 16 19C16 8 21 8 21 19C21 8 26 8 26 19H29" stroke-width="1.6"/>' },
  { id: "capacitor", body: '<path d="M3 16H13M13 8V24M19 8V24M19 16H29" stroke-width="1.6"/>' },
  { id: "voltage_source", body: '<circle cx="16" cy="16" r="10"/><path d="M16 3V6M16 26V29M13 12H19M16 9V15M13 21H19" stroke-width="1.5"/>' },
  { id: "ground", body: '<path d="M16 3V19" stroke-width="1.6"/><path d="M6 19H26" stroke-width="1.6"/><path d="M8 24H24" stroke-width="1.6"/><path d="M11 29H21" stroke-width="1.6"/>' },
];

for (const baseline of approvedPalette)
{
  test(`${baseline.id} palette SVG preserves its approved geometry and stroke`, () =>
  {
    const svg = readFileSync(new URL(`../../../glyph/components/id_component_${baseline.id}.svg`, import.meta.url), "utf8");
    expect(svg).toContain('viewBox="0 0 32 32"');
    expect(svg).toContain('<g fill="none" stroke="#000000" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">');
    expect(svg.match(/<g\s[^>]*>([\s\S]*?)<\/g>/)?.[1].trim()).toBe(baseline.body);
  });
}

for (const baseline of approved)
{
  test(`${baseline.kind} renderer preserves its approved SVG and terminal contract`, () =>
  {
    expect(renderToStaticMarkup(createElement(SymbolBody, { kind: baseline.kind })))
      .toBe(`<g data-symbol-body="true">${baseline.body}</g>`);
    expect(draftSymbols[baseline.kind].pins).toEqual(baseline.pins.map(([x, y], index) => ({ name: baseline.names[index], x, y })));
  });

  test(`${baseline.kind} rendered terminals stay on wires in all eight orientations`, async ({ page }) =>
  {
    const parts: Part[] = rotations.flatMap((rotation, row) => [false, true].map((mirrored, column) => ({
      id: row * 2 + column + 1, kind: baseline.kind, label: "", value: "", rotation, mirrored,
      at: { x: 14 + column * 16, y: 12 + row * 14 }, hidden: false, locked: false,
      pins: baseline.pins.map(([x, y], index) => ({ name: baseline.names[index], offset: { x, y } })),
    })));
    const transform = (part: Part, [rawX, y]: number[]): Point =>
    {
      const x = part.mirrored ? -rawX : rawX;
      const turn = rotations.indexOf(part.rotation);
      const offset = [{ x, y }, { x: -y, y: x }, { x: -x, y: -y }, { x: y, y: -x }][turn];
      return { x: part.at.x + offset.x, y: part.at.y + offset.y };
    };
    const state: Snapshot = { ...structuredClone(emptySnapshot), parts, wires: parts.flatMap((part) => baseline.pins.map((pin, index) =>
    {
      const to = transform(part, pin);
      return { id: 100 + part.id * 2 + index, kind: "Wire", from: { x: to.x - 3, y: to.y - 3 }, to };
    })) };
    await mockTauri(page, (state) => Object.assign(window, { isTauri: true,
      __TAURI_INTERNALS__: { invoke: async (command: string) => command === "library_snapshot"
        ? { installed: false, totalModels: 0, categories: [], groups: [] } : structuredClone(state) } }), state);
    await page.goto("/");
    await expect(page.locator("[data-part-id]")).toHaveCount(8);
    for (const part of parts)
    {
      const drawing = page.locator(`[data-part-id="${part.id}"]`);
      await expect(drawing.locator("[data-symbol-body]")).toBeVisible();
      expect(await drawing.locator("[data-symbol-body]").innerHTML()).toBe(baseline.body);
      const paint = await drawing.locator("[data-symbol-body]").evaluate((body) =>
        [...body.children].map((element) =>
        {
          const style = getComputedStyle(element);
          return { stroke: style.stroke, width: Number.parseFloat(style.strokeWidth), fill: style.fill };
        }));
      for (const element of paint)
      {
        expect(element.stroke).not.toBe("none");
        expect(element.width).toBeGreaterThan(0);
        expect(element.fill).toBe("none");
      }
      for (const [index] of baseline.pins.entries())
      {
        const actual = await drawing.locator(".pin").nth(index).evaluate((element) =>
        {
          const pin = element as SVGCircleElement;
          const point = new DOMPoint(pin.cx.baseVal.value, pin.cy.baseVal.value).matrixTransform(pin.getCTM()!);
          return { x: point.x, y: point.y };
        });
        const wire = page.locator(`[data-wire-id="${100 + part.id * 2 + index}"] line`).last();
        const endpoint = await wire.evaluate((element) =>
        {
          const line = element as SVGLineElement;
          const point = new DOMPoint(line.x2.baseVal.value, line.y2.baseVal.value).matrixTransform(line.getCTM()!);
          return { x: point.x, y: point.y };
        });
        expect(actual.x).toBeCloseTo(endpoint.x, 6);
        expect(actual.y).toBeCloseTo(endpoint.y, 6);
      }
    }
  });
}
