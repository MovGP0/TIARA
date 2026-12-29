import { readFileSync } from "node:fs";
import { expect, test, type Page } from "@playwright/test";
import type { MacroSource, MacroSpec } from "../src/macro-wizard/types";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

interface Design {
  file: string;
  name: string;
  source: string;
  inputs: string[];
  outputs: string[];
}

const capture: Design = {
  file: "Capture.vhd", name: "Capture", source: readFileSync("examples/vhdl/Capture.vhd", "utf8"),
  inputs: ["clk", "rst", "D(1)", "D(0)"], outputs: ["Q(0)", "Q(1)"],
};
const shift: Design = {
  file: "Shift.v", name: "Shift", source: readFileSync("examples/verilog/Shift.v", "utf8"),
  inputs: ["clk", "rst", "d"], outputs: ["q[1]", "q[0]"],
};
const counter: Design = {
  file: "CounterModel.sv", name: "Counter", source: readFileSync("examples/system-verilog/CounterModel.sv", "utf8"),
  inputs: ["clk", "reset"], outputs: ["q[2]", "q[1]", "q[0]"],
};

async function open(page: Page, design: Design)
{
  await mockTauri(page, ({ empty, design }) => {
    const sheet = { ...empty, format: "tsm", access: "edit", interactiveOwner: "a:[]", documentId: "a" };
    const { file, source, name, inputs, outputs } = design;
    const language = file.endsWith(".vhd") ? "vhdl" : "verilog";
    const terminals = [...inputs, ...outputs];
    const draft: MacroSource = {
      token: "vector", file, text: source, canEmbed: true, mustEmbed: true, schematic: false, current: false,
      choices: [{ name, terminals, optionalTerminals: [], defaults: "", line: 1, endLine: source.trimEnd().split("\n").length }],
      [`${language}Inputs`]: terminals.map((_, i) => i < inputs.length), members: [], member: null,
    };
    const saves: MacroSpec[] = [];
    Object.assign(window, { isTauri: true, vectorSaves: saves, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { spec: MacroSpec }) => {
        switch (command) {
          case "analysis_status": return { sources: [], canRepeat: false, result: null };
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          case "browse_macro_source": return draft;
          case "macro_shapes": return [];
          case "preview_macro": case "save_new_macro": {
            if (command === "save_new_macro") saves.push(args.spec);
            const height = 9 + Math.max(inputs.length, outputs.length) * 3;
            const pins = args.spec.pins.map(({ name, terminal }, row) => {
              const input = terminal < inputs.length;
              const count = input ? inputs.length : outputs.length;
              const y = Math.floor((height - 3 * (count - 1)) / 2) + (input ? row - outputs.length : row) * 3;
              return { name, offset: { x: input ? -2 : 25, y } };
            });
            const text = (value: string, x: number, y: number) => ({ type: "text", at: { x, y }, text: value,
              font: "Segoe UI", emSize: 1.125, metricUnit: 0.125, bold: false, italic: false, color: [0, 0, 0], overbars: [] });
            return { part: { id: 1, kind: "Macro", at: { x: 0, y: 0 }, rotation: "None", mirrored: false, label: "U1",
              value: name, hidden: false, locked: false, pins },
              symbol: { id: 1, available: true, name, hdlSource: language, class: null, notices: [],
                bounds: { left: -2, top: 0, right: 25, bottom: height }, primitives: [
                  { type: "shape", mode: "rectangle", from: { x: 0, y: 0 }, to: { x: 23, y: height }, stroke: [0, 0, 0], fill: null, width: 0 },
                  text(name, 9, Math.floor(height / 2)),
                  ...pins.flatMap(({ name, offset }) => [
                    { type: "line", from: offset, to: { x: offset.x < 0 ? 0 : 23, y: offset.y } },
                    text(name, offset.x < 0 ? 1 : 19, offset.y - 1),
                  ]),
                ] } };
          }
        }
        return sheet;
      },
    } });
  }, { empty: emptySnapshot, design });
  await page.goto("/");
  await page.getByRole("menuitem", { name: "Tools", exact: true }).click();
  await page.locator('[data-command-id="mnMacroManager"]').click();
  const dialog = page.getByRole("dialog", { name: "New Macro Wizard" });
  await dialog.getByRole("button", { name: "Browse…" }).click();
  await expect(dialog).toContainText("Inputs · " + design.inputs.join(", "));
  await expect(dialog).toContainText("Outputs · " + design.outputs.join(", "));
  await expect(dialog).toContainText("in the declared order");
  const next = dialog.getByRole("button", { name: "Next", exact: true });
  await next.click();
  await next.click();
  const save = dialog.getByRole("button", { name: "Save and place…" });
  await expect(save).toBeEnabled();
  return { dialog, save, finish: async () => {
    await save.click();
    await expect(page.locator(".pending-macro")).toBeVisible();
    return page.evaluate(() => (window as unknown as { vectorSaves: MacroSpec[] }).vectorSaves[0]);
  } };
}

for (const design of [capture, shift, counter]) {
  test(`${design.file} keeps each vector bit mapped after changing a display name and swapping outputs`, async ({ page }) => {
    const { dialog, finish } = await open(page, design);
    const expected = [...design.outputs, ...design.inputs].map((name, row) => ({
      name, terminal: row < design.outputs.length ? design.inputs.length + row : row - design.outputs.length,
    }));
    for (const [i, pin] of expected.entries()) {
      await expect(dialog.getByLabel(`Pin ${i + 1} name`)).toHaveValue(pin.name);
      await expect(dialog.getByLabel(`Pin ${i + 1} terminal`)).toHaveValue(String(pin.terminal));
    }
    if (process.env.TIARA_MACRO_SCREENSHOTS) {
      await page.mouse.move(1, 1);
      await dialog.screenshot({ path: process.env.TIARA_MACRO_SCREENSHOTS + "/" + design.name + "-pins.png" });
    }
    await dialog.getByLabel("Pin 1 terminal").selectOption(String(design.inputs.length + 1));
    await dialog.getByLabel("Pin 1 name").fill("Second");
    await dialog.getByLabel("Pin 2 name").fill("First");
    const spec = await finish();
    expect(spec.pins).toEqual([{ name: "Second", terminal: design.inputs.length + 1 },
      { name: "First", terminal: design.inputs.length }, ...expected.slice(2)]);
  });
}

test("a wide bus uses bounded pin ranges and catches duplicate names outside the current range", async ({ page }) => {
  test.slow();
  const bits = Array.from({ length: 256 }, (_, i) => i);
  const { dialog, save, finish } = await open(page, {
    name: "CopyBus", file: "CopyBus.vhd",
    source: "entity CopyBus is port(d:in bit_vector(0 to 255); q:out bit_vector(255 downto 0)); end; architecture logic of CopyBus is begin q <= d; end;",
    inputs: bits.map(i => `d(${i})`), outputs: bits.map(i => `q(${255 - i})`),
  });
  const range = dialog.getByLabel("Pin range");
  await expect(dialog.getByRole("table").locator("tbody tr")).toHaveCount(24);
  await range.selectOption({ label: "505–512" });
  await expect(dialog.getByLabel("Pin 512 name")).toHaveValue("d(255)");
  await dialog.getByLabel("Pin 512 name").fill("q(255)");
  await range.selectOption("0");
  await expect(save).toBeDisabled();
  await dialog.getByRole("button", { name: "Check pin 512" }).click();
  await dialog.getByLabel("Pin 512 name").fill("LastInput");
  const spec = await finish();
  expect(spec.pins).toHaveLength(512);
  expect(spec.pins[0]).toEqual({ name: "q(255)", terminal: 256 });
  expect(spec.pins[511]).toEqual({ name: "LastInput", terminal: 255 });
});
