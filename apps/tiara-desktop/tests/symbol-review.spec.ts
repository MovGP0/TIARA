import { expect, test } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { emptySnapshot } from "../src/types";
import { draftSymbols } from "../src/draftSymbols";
import type { ModelPreview, Part, Snapshot } from "../src/types";

// Opt-in installed-data review. No installed geometry enters source fixtures.
test("export installed and approved symbols as standalone SVG review sheets", async ({ page }) =>
{
  test.skip(!process.env.TIARA_EXPORT_SYMBOL_REVIEW, "Set TIARA_EXPORT_SYMBOL_REVIEW and run the Rust export test first.");
  const output = resolve("../../.temp/symbol-review");
  mkdirSync(output, { recursive: true });
  const models: { name: string; preview: ModelPreview }[] = JSON.parse(readFileSync(resolve("../../.temp/installed-model-review.json"), "utf8"));
  const state: Snapshot = structuredClone(emptySnapshot);
  const names: string[] = [];
  for (const model of models)
  {
    const id = state.parts.length + 1;
    state.parts.push({ ...model.preview.part, id, at: { x: 18, y: 18 } });
    state.symbols.push({ ...model.preview.symbol, id });
    names.push(model.name);
  }
  for (const kind of ["R", "L", "C", "V", "GND"])
  {
    state.parts.push({ id: state.parts.length + 1, kind, label: "", value: "", at: { x: 18, y: 18 },
      rotation: "None", mirrored: false, locked: false, hidden: false,
      pins: draftSymbols[kind].pins.map((pin) => ({ name: pin.name, offset: { x: pin.x, y: pin.y } })) });
    names.push(kind);
  }
  // Also review the first comparator with each rotation and mirror state.
  for (const rotation of ["None", "Quarter", "Half", "ThreeQuarters"] as Part["rotation"][])
  {
    for (const mirrored of [false, true])
    {
      const id = state.parts.length + 1;
      state.parts.push({ ...models[0].preview.part, id, rotation, mirrored, at: { x: 18, y: 18 } });
      state.symbols.push({ ...models[0].preview.symbol, id });
      names.push(`${models[0].name}-${rotation}-${mirrored ? "mirror" : "normal"}`);
    }
  }
  await mockTauri(page, (state) => Object.assign(window, { isTauri: true,
    __TAURI_INTERNALS__: { invoke: async (command: string) => command === "library_snapshot"
      ? { installed: true, totalModels: 0, categories: [], groups: [] } : structuredClone(state) } }), state);
  await page.goto("/");
  await expect(page.locator("[data-part-id]")).toHaveCount(names.length);
  await expect(page.locator("[data-native-text-error]")).toHaveCount(0);
  for (const text of await page.locator("[data-native-text]").all()) { await expect(text).toBeVisible(); }
  const svgs: string[] = [];
  for (const [index, name] of names.entries())
  {
    const svg = await page.locator(`[data-part-id="${index + 1}"]`).evaluate((element, name) =>
    {
      const source = element.querySelector("[data-complete-symbol]") as SVGGElement;
      const copy = source.cloneNode(true) as SVGGElement;
      const originals = [source, ...source.querySelectorAll("*")];
      const copies = [copy, ...copy.querySelectorAll("*")];
      for (const [index, original] of originals.entries())
      {
        const style = getComputedStyle(original);
        for (const property of ["stroke", "fill", "stroke-width", "stroke-linecap", "stroke-linejoin", "font-family", "font-size", "font-weight", "font-style", "vector-effect", "visibility"])
        {
          (copies[index] as SVGElement).style.setProperty(property, style.getPropertyValue(property));
        }
      }
      const ns = "http://www.w3.org/2000/svg";
      const svg = document.createElementNS(ns, "svg");
      svg.setAttribute("xmlns", ns);
      const box = source.getBBox();
      const margin = 20;
      const x = box.x - margin, y = box.y - margin, width = box.width + 2 * margin, height = box.height + 2 * margin;
      svg.setAttribute("viewBox", `${x} ${y} ${width} ${height}`);
      svg.setAttribute("width", "300"); svg.setAttribute("height", "240");
      const background = document.createElementNS(ns, "rect");
      for (const [key, value] of Object.entries({ x, y, width, height, fill: getComputedStyle(element).getPropertyValue("--sheet") })) { background.setAttribute(key, String(value)); }
      svg.append(background, copy);
      const title = document.createElementNS(ns, "title"); title.textContent = name; svg.prepend(title);
      return svg.outerHTML;
    }, name);
    writeFileSync(resolve(output, `${name.replace(/[^\w.-]/g, "_")}.svg`), svg);
    svgs.push(svg);
  }
  for (const [sheet, first, count] of [["symbols", 0, 12], ["comparator-orientations", 12, 8]] as const)
  {
    const selected = svgs.slice(first, first + count);
    const height = Math.ceil(selected.length / 3) * 280;
    const content = selected.map((svg, index) => `<g transform="translate(${index % 3 * 320} ${Math.floor(index / 3) * 280})"><text x="10" y="24" fill="white" font-family="Arial" font-size="16">${names[first + index]}</text>${svg.replace("<svg ", '<svg y="32" ')}</g>`).join("");
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="960" height="${height}" viewBox="0 0 960 ${height}"><rect width="960" height="${height}" fill="#191b24"/>${content}</svg>`;
    writeFileSync(resolve(output, `${sheet}.svg`), svg);
    const preview = await page.context().newPage();
    await preview.setViewportSize({ width: 960, height });
    await preview.setContent(`<body style="margin:0">${svg}</body>`);
    await preview.screenshot({ path: resolve(output, `${sheet}.png`) });
    await preview.close();
  }
});
