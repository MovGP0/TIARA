import { expect, test, type Locator, type Page } from "@playwright/test";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot, type Part, type PartSymbol, type Snapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

// Synthetic data only. Pin names are deliberately non-numeric and pad ids are
// alphanumeric, so a renderer that prints pin names, pin indexes or a re-sorted
// pad list instead of PartSymbol.packagePads fails these expectations.

type Pin = Part["pins"][number];
const body = (right: number, bottom: number): PartSymbol["primitives"] =>
  [{ type: "shape", mode: "rectangle", from: { x: 0, y: 0 }, to: { x: right, y: bottom }, stroke: [0, 0, 0], fill: null, width: 0.125 }];

function part(id: number, label: string, value: string, at: Part["at"], pins: Pin[], orientation: Pick<Part, "rotation" | "mirrored">): Part
{
  return { id, kind: "U", label, value, at, ...orientation, hidden: false, locked: false, pins };
}

function symbol(id: number, packagePads?: string[][]): PartSymbol
{
  return { id, class: 0x7f01, name: "Synthetic package test body", available: true,
    bounds: { left: 0, top: 0, right: 6, bottom: 4 }, primitives: body(6, 4), notices: [], packagePads };
}

// U1: rotated a quarter turn and mirrored; one pin has two physical pads, one pin is unmapped.
const u1Pins: Pin[] = [
  { name: "IN_A", offset: { x: 0, y: 0 } },
  { name: "OUT_Q", offset: { x: 6, y: 0 } },
  { name: "VEE", offset: { x: 0, y: 4 } },
  { name: "NC_X", offset: { x: 6, y: 4 } },
];
// Pin order is not the alphabetical order of the pads; B12 precedes B9 to catch numeric re-sorting.
const u1Pads = [["A3"], ["B12", "B9"], ["TP1x"], []];
// R2: a part with no package mapping at all. U3: every pin present but unmapped.
const r2Pins: Pin[] = [{ name: "plus", offset: { x: 0, y: 0 } }, { name: "minus", offset: { x: 6, y: 0 } }];
const u3Pins: Pin[] = [{ name: "EN", offset: { x: 0, y: 0 } }, { name: "GATE", offset: { x: 6, y: 0 } }];
const pinNames = [...u1Pins, ...r2Pins, ...u3Pins].map((pin) => pin.name);

/** One expected label per mapped U1 pin, in part.pins order; multiple pads keep source order, comma separated. */
const expected = [/^A3$/, /^B12\s*,\s*B9$/, /^TP1x$/];

function snapshot(): Snapshot
{
  return { ...structuredClone(emptySnapshot), documentId: "view-package-numbers", format: "tsc",
    parts: [
      part(1, "U1", "amp_core", { x: 10, y: 10 }, u1Pins, { rotation: "Quarter", mirrored: true }),
      part(2, "R2", "4k7", { x: 30, y: 10 }, r2Pins, { rotation: "None", mirrored: false }),
      part(3, "U3", "gate_drv", { x: 30, y: 24 }, u3Pins, { rotation: "None", mirrored: false }),
    ],
    symbols: [symbol(1, u1Pads), symbol(2), symbol(3, [[], []])] };
}

async function open(page: Page)
{
  await mockTauri(page, ({ snapshot, analysis }) =>
  {
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: { invoke: async (command: string) =>
    {
      if (command === "analysis_status") { return analysis; }
      if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
      if (command === "open_print_preview") { return {
        session: "package-numbers", document: snapshot,
        page: { widthUnits: 595, heightUnits: 842, widthMm: 210, heightMm: 297, setup: { paper: "A4", orientation: "Portrait" } },
      }; }
      if (command === "layout_print_preview") { return { revision: "layout", left: 10, top: 10, scale: 0.6 }; }
      return structuredClone(snapshot);
    } } });
  }, { snapshot: snapshot(), analysis: emptyAnalysis });
  await page.goto("/");
  await expect(page.locator(".schematic [data-part-id]")).toHaveCount(3);
}

async function view(page: Page, command: string)
{
  await page.getByRole("menuitem", { name: "View", exact: true }).click();
  return page.locator('[data-command-id="' + command + '"]');
}

async function closeMenu(page: Page) { await page.keyboard.press("Escape"); }

async function expectNumbers(scope: Locator)
{
  const numbers = scope.locator("text.package-number");
  await expect(numbers).toHaveText(expected);
  // Only U1 carries numbers: nothing for R2 (no packagePads), U3 (all empty) or U1's NC_X.
  await expect(scope.locator('[data-part-id="1"] text.package-number')).toHaveCount(3);
  await expect(scope.locator('[data-part-id="2"] .package-number, [data-part-id="3"] .package-number')).toHaveCount(0);
  for (const name of pinNames)
  {
    await expect(numbers.filter({ hasText: new RegExp("^" + name + "$") })).toHaveCount(0);
  }
  await expect(numbers.filter({ hasText: /^[0-4]$/ })).toHaveCount(0); // no pin indexes
}

test("Package Numbers is on by default and labels each mapped pin with its own pads", async ({ page }) =>
{
  await open(page);
  const command = await view(page, "mnPackageNumbers");
  await expect(command).toHaveAttribute("aria-checked", "true");
  await expect(command).toBeEnabled();
  await closeMenu(page);
  await expectNumbers(page.locator(".schematic"));
});

test("Switching Package Numbers off persists across reload and leaves Values and Units alone", async ({ page }) =>
{
  await open(page);
  const values = page.locator(".schematic .part-value");
  const labels = page.locator(".schematic .part-label");
  const valueTexts = await values.allTextContents();
  const labelTexts = await labels.allTextContents();
  const valuesChecked = await (await view(page, "mnAppendValueToLabel")).getAttribute("aria-checked");
  const unitsChecked = await page.locator('[data-command-id="mnAppendUnitToLabel"]').getAttribute("aria-checked");
  await page.locator('[data-command-id="mnPackageNumbers"]').click();
  await expect(page.locator(".schematic .package-number")).toHaveCount(0);
  await expect(values).toHaveText(valueTexts);
  await expect(labels).toHaveText(labelTexts);
  await expect(await view(page, "mnAppendValueToLabel")).toHaveAttribute("aria-checked", String(valuesChecked));
  await expect(page.locator('[data-command-id="mnAppendUnitToLabel"]')).toHaveAttribute("aria-checked", String(unitsChecked));
  await expect(page.locator('[data-command-id="mnPackageNumbers"]')).toHaveAttribute("aria-checked", "false");
  await closeMenu(page);

  await page.reload();
  await expect(page.locator(".schematic [data-part-id]")).toHaveCount(3);
  await expect(page.locator(".schematic .package-number")).toHaveCount(0);
  await expect(await view(page, "mnPackageNumbers")).toHaveAttribute("aria-checked", "false");
  await page.locator('[data-command-id="mnPackageNumbers"]').click();
  await expectNumbers(page.locator(".schematic"));
  await page.reload();
  await expectNumbers(page.locator(".schematic"));
});

test("Values and Units do not switch Package Numbers", async ({ page }) =>
{
  await open(page);
  await (await view(page, "mnAppendUnitToLabel")).click();
  await expectNumbers(page.locator(".schematic"));
  await (await view(page, "mnAppendValueToLabel")).click();
  await expect(page.locator(".schematic .part-value")).toHaveCount(0);
  await expectNumbers(page.locator(".schematic"));
  await expect(await view(page, "mnPackageNumbers")).toHaveAttribute("aria-checked", "true");
  await expect(page.locator('[data-command-id="mnPackageNumbers"]')).toBeEnabled();
});

test("Print preview shows the same package numbers and follows the preference", async ({ page }) =>
{
  await open(page);
  const openPreview = async () =>
  {
    await page.getByRole("menuitem", { name: "File", exact: true }).click();
    await page.locator('[data-command-id="mnPrintPreview"]').click();
    return page.getByRole("dialog", { name: "Print Preview" });
  };
  let print = await openPreview();
  await expectNumbers(print);
  await print.getByRole("button", { name: "Close Print Preview" }).click();
  await expect(print).toHaveCount(0);
  await (await view(page, "mnPackageNumbers")).click();
  print = await openPreview();
  await expect(print.locator("[data-part-id]")).toHaveCount(3);
  await expect(print.locator(".package-number")).toHaveCount(0);
});

// Covers one orientation only (Quarter + mirrored). It proves each label is
// attached to its own pin after that transform; it does not test other
// rotations, label offset direction or text uprightness.
test("On a rotated, mirrored part each package number sits nearest its own pin", async ({ page }) =>
{
  await open(page);
  const placement = await page.locator('.schematic [data-part-id="1"]').evaluate((element) =>
  {
    const centre = (item: SVGGraphicsElement) =>
    {
      const box = item.getBoundingClientRect();
      return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
    };
    return {
      pins: [...element.querySelectorAll<SVGCircleElement>(".pin")].map((pin) =>
      {
        const point = new DOMPoint(pin.cx.baseVal.value, pin.cy.baseVal.value).matrixTransform(pin.getScreenCTM()!);
        return { x: point.x, y: point.y };
      }),
      numbers: [...element.querySelectorAll<SVGTextElement>("text.package-number")].map((text) => ({ text: text.textContent ?? "", ...centre(text) })),
    };
  });
  expect(placement.pins).toHaveLength(u1Pins.length);
  expect(placement.numbers).toHaveLength(3);
  // Mapped pins are indexes 0..2 of part.pins; NC_X (index 3) has no label.
  placement.numbers.forEach((number, index) =>
  {
    expect(number.text).toMatch(expected[index]);
    const distances = placement.pins.map((pin) => Math.hypot(pin.x - number.x, pin.y - number.y));
    expect(distances.indexOf(Math.min(...distances)), `${number.text} nearest pin`).toBe(index);
  });
});
