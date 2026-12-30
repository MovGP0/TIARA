import { expect, test, type Locator, type Page } from "@playwright/test";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot, type Part, type PartSymbol, type Snapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

// Synthetic data only. The host owns package assignment: select_pcb_library
// still answers the library name, and the frontend must then read `snapshot`
// to pick up PartSymbol.packagePads for the newly selected library. The mock
// changes packagePads only in later snapshots, so a view that does not refresh
// keeps the previous library's labels and fails.

type Pin = Part["pins"][number];
type Library = "ALTIUM" | "TINA";
type Pads = Record<number, string[][] | undefined>;

const u1Pins: Pin[] = [
  { name: "IN_A", offset: { x: 0, y: 0 } }, { name: "OUT_Q", offset: { x: 6, y: 0 } },
  { name: "VEE", offset: { x: 0, y: 4 } }, { name: "NC_X", offset: { x: 6, y: 4 } },
];
const u2Pins: Pin[] = [{ name: "EN", offset: { x: 0, y: 0 } }, { name: "GATE", offset: { x: 6, y: 0 } }];

// ALTIUM: U1 maps three pins (one to two pads), U2 maps both pins.
// TINA: U1 loses OUT_Q, gains NC_X and renames the rest; U2 has no packagePads at all.
const assignments: Record<Library, Pads> = {
  ALTIUM: { 1: [["A3"], ["B12", "B9"], ["TP1x"], []], 2: [["Q7"], ["Q8"]] },
  TINA: { 1: [["t1"], [], ["t3"], ["t4"]], 2: undefined },
};
const expected: Record<Library, Record<number, RegExp[]>> = {
  ALTIUM: { 1: [/^A3$/, /^B12\s*,\s*B9$/, /^TP1x$/], 2: [/^Q7$/, /^Q8$/] },
  TINA: { 1: [/^t1$/, /^t3$/, /^t4$/], 2: [] },
};
const libraryCommand: Record<Library, string> = { ALTIUM: "AltiumPCBProject1", TINA: "TINAPCB1" };

function part(id: number, label: string, pins: Pin[], at: Part["at"]): Part
{
  return { id, kind: "U", label, value: "x", at, rotation: "None", mirrored: false, hidden: false, locked: false, pins };
}

function symbol(id: number, packagePads?: string[][]): PartSymbol
{
  return { id, class: 0x7f01, name: "Synthetic package switch body", available: true,
    bounds: { left: 0, top: 0, right: 6, bottom: 4 }, notices: [], packagePads,
    primitives: [{ type: "shape", mode: "rectangle", from: { x: 0, y: 0 }, to: { x: 6, y: 4 }, stroke: [0, 0, 0], fill: null, width: 0.125 }] };
}

function snapshot(library: Library): Snapshot
{
  const pads = assignments[library];
  return { ...structuredClone(emptySnapshot), documentId: "pcb-library-switch", format: "tsc",
    parts: [part(1, "U1", u1Pins, { x: 10, y: 10 }), part(2, "U2", u2Pins, { x: 30, y: 10 })],
    symbols: [symbol(1, pads[1]), symbol(2, pads[2])] };
}

async function open(page: Page)
{
  await mockTauri(page, ({ documents, analysis }) =>
  {
    let library: "ALTIUM" | "TINA" = "ALTIUM";
    const names: Record<string, "ALTIUM" | "TINA"> = { AltiumPCBProject1: "ALTIUM", TINAPCB1: "TINA" };
    const calls: { command: string; args: Record<string, unknown> }[] = [];
    Object.assign(window, { isTauri: true, __testCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        calls.push({ command, args });
        if (command === "analysis_status") { return analysis; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "pcb_library") { return library; }
        if (command === "select_pcb_library")
        {
          const name = names[String(args.command)];
          if (!name) { throw new Error("Unexpected PCB library command"); }
          library = name;
          return library; // contract unchanged: the name string, no document
        }
        if (command === "open_print_preview") { return {
          session: "pcb-switch", document: structuredClone(documents[library]),
          page: { widthUnits: 595, heightUnits: 842, widthMm: 210, heightMm: 297, setup: { paper: "A4", orientation: "Portrait" } },
        }; }
        if (command === "layout_print_preview") { return { revision: "layout", left: 10, top: 10, scale: 0.6 }; }
        if (command === "edit") { throw new Error("A PCB library switch must not edit the circuit"); }
        return structuredClone(documents[library]);
      } } });
  }, { documents: { ALTIUM: snapshot("ALTIUM"), TINA: snapshot("TINA") }, analysis: emptyAnalysis });
  await page.goto("/");
  await expect(page.locator(".schematic [data-part-id]")).toHaveCount(2);
}

type Call = { command: string; args: Record<string, unknown> };
const calls = (page: Page) => page.evaluate(() => (window as unknown as { __testCalls: Call[] }).__testCalls.slice());

async function selectLibrary(page: Page, library: Library)
{
  await page.getByRole("menuitem", { name: "File", exact: true }).click();
  await page.locator('[data-command-id="pcbdirectory1"]').hover();
  await page.locator(`[data-command-id="${libraryCommand[library]}"]`).click();
}

async function expectLibraryChecked(page: Page, library: Library)
{
  await page.getByRole("menuitem", { name: "File", exact: true }).click();
  await page.locator('[data-command-id="pcbdirectory1"]').hover();
  for (const other of ["ALTIUM", "TINA"] as const)
  {
    await expect(page.locator(`[data-command-id="${libraryCommand[other]}"]`)).toHaveAttribute("aria-checked", String(other === library));
  }
  await page.keyboard.press("Escape");
}

async function expectLabels(scope: Locator, library: Library)
{
  for (const [id, labels] of Object.entries(expected[library]))
  {
    const numbers = scope.locator(`[data-part-id="${id}"] text.package-number`);
    if (labels.length === 0) { await expect(numbers).toHaveCount(0); }
    else { await expect(numbers).toHaveText(labels); }
  }
}

async function openPreview(page: Page)
{
  await page.getByRole("menuitem", { name: "File", exact: true }).click();
  await page.locator('[data-command-id="mnPrintPreview"]').click();
  const print = page.getByRole("dialog", { name: "Print Preview" });
  await expect(print.locator("[data-part-id]")).toHaveCount(2);
  return print;
}

async function closePreview(print: Locator)
{
  await print.getByRole("button", { name: "Close Print Preview" }).click();
  await expect(print).toHaveCount(0);
}

test("Switching the PCB library refreshes package numbers at once, restores them and never edits the circuit", async ({ page }) =>
{
  await open(page);
  await page.getByRole("menuitem", { name: "View", exact: true }).click();
  await page.locator('[data-command-id="view-editor"]').click();
  await expect(page.locator('[data-command-id="mnPackageNumbers"]')).toHaveAttribute("aria-checked", "true");
  await page.keyboard.press("Escape");
  await page.keyboard.press("Escape");
  const sheet = page.locator(".schematic");
  await expectLabels(sheet, "ALTIUM");
  await expectLibraryChecked(page, "ALTIUM");

  // ALTIUM -> TINA: labels change, one appears, U2's disappear; no reload.
  const before = (await calls(page)).length;
  await selectLibrary(page, "TINA");
  await expectLabels(sheet, "TINA");
  await expect(sheet.locator('[data-part-id="1"] text.package-number').filter({ hasText: /^(A3|B12.*|TP1x)$/ })).toHaveCount(0);
  await expectLibraryChecked(page, "TINA");
  const switched = (await calls(page)).slice(before);
  const select = switched.findIndex((call) => call.command === "select_pcb_library");
  expect(switched[select]?.args).toEqual({ command: "TINAPCB1" });
  expect(switched.slice(select + 1).some((call) => call.command === "snapshot"), "snapshot read after the switch").toBe(true);

  let print = await openPreview(page);
  await expectLabels(print, "TINA");
  await closePreview(print);

  // TINA -> ALTIUM restores the original labels, and the preview follows.
  await selectLibrary(page, "ALTIUM");
  await expectLabels(sheet, "ALTIUM");
  await expectLibraryChecked(page, "ALTIUM");
  print = await openPreview(page);
  await expectLabels(print, "ALTIUM");
  await closePreview(print);

  const all = await calls(page);
  expect(all.filter((call) => call.command === "select_pcb_library").map((call) => call.args.command))
    .toEqual(["TINAPCB1", "AltiumPCBProject1"]);
  expect(all.filter((call) => call.command === "edit"), "no circuit edit").toEqual([]);
});
