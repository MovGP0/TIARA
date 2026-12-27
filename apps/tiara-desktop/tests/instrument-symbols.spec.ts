import { expect, test } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import { draftSymbols, draftDefinition } from "../src/draftSymbols";
import { benchPalette, instrumentDevice, instrumentDevices } from "../src/instrumentSymbols";
import { emptySnapshot, type Part } from "../src/types";

test("the 16 device models have placement tools and stable channel identities", () =>
{
  expect(new Set(Object.values(instrumentDevices)).size).toBe(16);
  expect(instrumentDevice("constructor")).toBeUndefined();
  expect(instrumentDevice("Ohmmeter")).toBe("impedance");
  expect(instrumentDevice("LcrMeter")).toBe("lcr");
  expect(draftSymbols.Oscilloscope.pins.map(p => p.name)).toEqual([
    "CH1+", "CH1-", "CH2+", "CH2-", "CH3+", "CH3-", "CH4+", "CH4-",
  ]);
  expect(draftSymbols.XYRecorder.pins.map(p => p.name)).toEqual(["X+", "X-", "Y+", "Y-"]);
  const outputs = ["CH1+", "CH1-", "CH2+", "CH2-"].map((name, i) => ({ name, x: 6, y: 2 * i - 3 }));
  const withCounter = [...outputs, { name: "CNT+", x: -6, y: -1 }, { name: "CNT-", x: -6, y: 1 }];
  expect(draftSymbols.FunctionGenerator.pins).toEqual([
    ...withCounter, { name: "SY1+", x: 6, y: -7 }, { name: "SY1-", x: 6, y: -5 },
    { name: "SY2+", x: 6, y: 5 }, { name: "SY2-", x: 6, y: 7 },
  ]);
  for (const pins of [outputs, withCounter])
  {
    const legacy: Part = { id: 1, kind: "FunctionGenerator", label: "FG1", value: "", at: { x: 0, y: 0 },
      rotation: "None", mirrored: false, locked: false, hidden: false,
      pins: pins.map(({ name, x, y }) => ({ name, offset: { x, y } })) };
    expect(draftDefinition(legacy)?.pins).toEqual(pins);
  }
});

test("parallel meters place both leads on the left and retain older inline wiring", () =>
{
  for (const kind of ["Voltmeter", "ImpedanceMeter", "Ohmmeter"]) {
    const inline: Part = { id: 1, kind, label: "M1", value: "", at: { x: 0, y: 0 },
      rotation: "None", mirrored: false, locked: false, hidden: false,
      pins: [{ name: "+", offset: { x: -3, y: 0 } }, { name: "-", offset: { x: 3, y: 0 } }] };
    expect(draftSymbols[kind].pins).toEqual([{ name: "+", x: -3, y: -1 }, { name: "-", x: -3, y: 1 }]);
    expect(draftDefinition(inline)?.pins).toEqual(draftSymbols.Ammeter.pins);
    expect(draftDefinition(inline)?.bounds.right).toBe(36);
  }
});

test("instrument symbols show the actual channel names at their terminals", async ({ page }, info) =>
{
  const parts: Part[] = benchPalette.map(({ kind }, i) => ({
    id: i + 1, kind, label: draftSymbols[kind].instrument!.designator + "1", value: "",
    at: { x: 9 + (i % 5) * 17, y: 12 + Math.floor(i / 5) * 23 },
    rotation: "None", mirrored: false, locked: false, hidden: false,
    pins: draftSymbols[kind].pins.map(({ name, x, y }) => ({ name, offset: { x, y } })),
  }));
  await mockTauri(page, state => Object.assign(window, { isTauri: true,
    __TAURI_INTERNALS__: { invoke: async (command: string) => command === "library_snapshot"
      ? { installed: false, totalModels: 0, categories: [], groups: [] } : structuredClone(state) } }),
    { ...structuredClone(emptySnapshot), parts });
  await page.goto("/");
  await expect(page.locator("[data-part-id]")).toHaveCount(13);
  for (const part of parts)
  {
    const drawing = page.locator(`[data-part-id="${part.id}"]`);
    await expect(drawing.locator(".pin")).toHaveCount(part.pins.length);
    await expect(drawing.locator("[data-symbol-body] text")).toHaveText(part.pins.map(pin => pin.name));
    expect(draftDefinition({ ...part, pins: [...part.pins].reverse() })).toBeUndefined();
  }
  await page.getByLabel("Component group").selectOption({ label: "Instruments" });
  await page.getByRole("button", { name: "Fit", exact: true }).click();
  await page.screenshot({path: info.outputPath("instrument-symbols.png")});
});
