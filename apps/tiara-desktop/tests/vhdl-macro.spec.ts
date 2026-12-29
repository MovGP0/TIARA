import { expect, test, type Page } from "@playwright/test";
import type { MacroPropertiesSpec, MacroSource, MacroSpec } from "../src/macro-wizard/types";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

const code = `entity HalfAdder is
  port (A : in bit; S : out bit;
        B : in bit; C : out bit);
end HalfAdder;

architecture rtl of HalfAdder is
begin
  S <= A xor B after 3 ns;
  C <= A and B after 2 ns;
end rtl;
`;

async function open(page: Page, firstError = false)
{
  await mockTauri(page, ({ empty, code, firstError }) =>
  {
    const source: MacroSource = {
      token: "half", file: "HalfAdder.vhd", canEmbed: true, mustEmbed: true, schematic: false, current: false,
      text: code, choices: [{ name: "HalfAdder", terminals: ["A", "S", "B", "C"], optionalTerminals: [],
        defaults: "", line: 1, endLine: code.trimEnd().split("\n").length }],
      vhdlInputs: [true, false, true, false], members: [], member: null,
    };
    const sheet = { ...empty, format: "tsm", access: "edit", interactiveOwner: "a:[]", documentId: "a",
      name: "Full adder", documents: [{ id: "a", name: "Full adder", modified: false }] };
    const pins = ["S", "C", "A", "B"].map((name, row) => ({ name, offset: { x: row < 2 ? 19 : -2, y: 6 + 3 * (row % 2) } }));
    const part = { id: 1, kind: "Macro", at: { x: 0, y: 0 }, rotation: "None", mirrored: false, label: "U1",
      value: "HalfAdder", hidden: false, locked: false, pins };
    const label = (text: string, x: number, y: number) => ({ type: "text", at: { x, y }, text,
      font: "Segoe UI", emSize: 1.125, metricUnit: 0.125, bold: false, italic: false, color: [0, 0, 0], overbars: [] });
    const symbol = { id: 1, available: true, name: "HalfAdder", class: null, notices: [],
      bounds: { left: -2, top: 0, right: 19, bottom: 15 }, primitives: [
        { type: "shape", mode: "rectangle", from: { x: 0, y: 0 }, to: { x: 17, y: 15 }, stroke: [0, 0, 0], fill: null, width: 0 },
        label("HalfAdder", 5, 7),
        ...pins.flatMap(({ name, offset }) => [
          { type: "line", from: offset, to: { x: offset.x < 0 ? 0 : 17, y: offset.y } },
          label(name, offset.x < 0 ? 1 : 15, offset.y - 1),
        ]),
      ] };
    const preview = { part, symbol };
    const calls: { command: string; spec: MacroPropertiesSpec | MacroSpec }[] = [];
    let placed = false;
    Object.assign(window, { isTauri: true, vhdlCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        const spec = args.spec as MacroPropertiesSpec;
        if (spec) { calls.push({ command, spec }); }
        switch (command)
        {
          case "analysis_status": return { sources: [], canRepeat: false, result: null };
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          case "browse_macro_source":
            if (firstError) { firstError = false; throw new Error("Line 8. Unknown VHDL signal X."); }
            return source;
          case "macro_shapes": return [{ device: "Custom", pins: ["a", "b", "s", "c"] }];
          case "preview_macro": case "save_new_macro": return preview;
          case "place_new_macro": placed = true; break;
          case "begin_macro_properties": return { token: "edit", name: "HalfAdder", label: "U", defaults: "", parameters: "",
            storage: "vhdl", source: "VHDL · HalfAdder", vhdl: code, shape: "Custom layout", shapes: [], preview };
          case "preview_macro_properties":
            if (!spec.vhdl?.includes("S : out bit")) { throw new Error("Keep the port names and directions."); }
            if (spec.vhdl.includes("xor X")) { throw new Error("Line 8. Unknown VHDL signal X."); }
            return preview;
          case "commit_macro_properties": code = spec.vhdl ?? ""; break;
        }
        return placed ? { ...sheet, parts: [{ ...part, at: { x: 12, y: 12 } }], symbols: [symbol], selected: [1] } : sheet;
      },
    } });
  }, { empty: emptySnapshot, code, firstError });
  await page.goto("/");
  await page.getByRole("menuitem", { name: "Tools", exact: true }).click();
  await page.locator('[data-command-id="mnMacroManager"]').click();
  return page.getByRole("dialog", { name: "New Macro Wizard" });
}

function calls(page: Page, command: string)
{
  return page.evaluate(name => (window as unknown as { vhdlCalls: { command: string; spec: MacroSpec | MacroPropertiesSpec }[] })
    .vhdlCalls.filter(call => call.command === name).map(call => call.spec), command);
}

test("VHDL import preserves declared ports, maps the generated symbol by side and embeds the source", async ({ page }) =>
{
  const dialog = await open(page, true);
  await expect(dialog).toContainText(".vhd or .vhdl");
  const browse = dialog.getByRole("button", { name: "Browse…" });
  const next = dialog.getByRole("button", { name: "Next", exact: true });
  await browse.click();
  await expect(dialog.getByRole("alert")).toContainText("Line 8");
  await expect(next).toBeDisabled();
  await browse.click();
  await expect(dialog.getByLabel("Embed source")).toBeChecked();
  await expect(dialog.getByLabel("Embed source")).toBeDisabled();
  const excerpt = dialog.getByLabel("Source excerpt");
  await expect(excerpt).toHaveAttribute("data-language", "vhdl");
  await expect(excerpt).toHaveJSProperty("textContent", code);
  await expect(excerpt.locator('[data-token="keyword"]').first()).toHaveText("entity");
  await expect(dialog).toContainText("Inputs · A, B");
  await expect(dialog).toContainText("Outputs · S, C");
  await next.click();
  await next.click();
  await expect(dialog.getByLabel("Pin 1 terminal")).toHaveValue("1");
  await expect(dialog.getByLabel("Pin 3 terminal")).toHaveValue("0");
  await expect(dialog.getByLabel("Pin 1 terminal").locator("option[value='0']")).toBeDisabled();
  await expect(dialog.getByLabel("Move pin 2 down")).toBeDisabled();
  await expect(dialog.getByLabel("Move pin 3 up")).toBeDisabled();
  const save = dialog.getByRole("button", { name: "Save and place…" });
  await expect(save).toBeEnabled();
  await expect(excerpt.locator('[data-token="number"]').first()).toContainText("3");
  await expect(excerpt).toHaveJSProperty("textContent", code);
  if (process.env.TIARA_MACRO_SCREENSHOTS)
  {
    await dialog.screenshot({ path: process.env.TIARA_MACRO_SCREENSHOTS + "/vhdl-pins.png" });
  }
  await dialog.getByLabel("Move pin 3 down").click();
  await expect(dialog.getByLabel("Pin 4 name")).toHaveValue("A");
  await dialog.getByLabel("Pin 1 terminal").selectOption("3");
  await save.click();
  await expect(page.locator(".pending-macro")).toBeVisible();
  expect(await calls(page, "save_new_macro")).toEqual([{ name: "HalfAdder", token: "half", choice: 0,
    pins: [{ name: "S", terminal: 3 }, { name: "C", terminal: 1 }, { name: "B", terminal: 2 }, { name: "A", terminal: 0 }],
    device: null, embed: true }]);
});

test("VHDL placed macro checks code and interface before applying an edit", async ({ page }) =>
{
  const dialog = await open(page);
  await dialog.getByRole("button", { name: "Browse…" }).click();
  const next = dialog.getByRole("button", { name: "Next", exact: true });
  await next.click();
  await dialog.getByLabel("Custom").check();
  await next.click();
  await expect(dialog.getByLabel("Pin 1 terminal")).toHaveValue("0");
  await expect(dialog.getByLabel("Pin 2 terminal")).toHaveValue("2");
  await expect(dialog.getByLabel("Pin 1 terminal").locator("option[value='1']")).toBeEnabled();
  await dialog.getByRole("button", { name: "Back" }).click();
  await dialog.getByLabel("Generated symbol").check();
  await next.click();
  await expect(dialog.getByLabel("Pin 1 terminal")).toHaveValue("1");
  await dialog.getByRole("button", { name: "Save and place…" }).click();
  await expect(page.locator(".pending-macro")).toBeVisible();
  await page.getByRole("application", { name: "Schematic sheet" }).click({ position: { x: 140, y: 150 } });
  await expect(page.locator(".pending-macro")).toHaveCount(0);

  const properties = async () =>
  {
    await page.getByRole("menuitem", { name: "Tools", exact: true }).click();
    await page.locator('[data-command-id="mnEditMacroProperties"]').click();
  };
  await properties();
  const editor = page.getByRole("dialog", { name: "Edit Macro Properties" });
  const source = editor.getByRole("textbox", { name: "VHDL source" });
  const backdrop = editor.locator('.source-editor pre[data-language="vhdl"]');
  const apply = editor.getByRole("button", { name: "Apply", exact: true });
  await expect(source).toHaveValue(code);
  await expect(backdrop).toHaveAttribute("aria-hidden", "true");
  await expect(backdrop).toHaveJSProperty("textContent", code);
  await expect(editor).not.toContainText("SPICE");
  if (process.env.TIARA_MACRO_SCREENSHOTS)
  {
    await editor.screenshot({ path: process.env.TIARA_MACRO_SCREENSHOTS + "/vhdl-properties.png" });
  }
  await source.fill("");
  await expect(apply).toBeDisabled();
  const broken = code.replace("xor B", "xor X") + "\n-- <b>Leave & keep</b>";
  await source.fill(broken);
  await expect(editor.getByRole("alert")).toContainText("Line 8");
  await expect(source).toHaveValue(broken);
  await expect(backdrop).toHaveJSProperty("textContent", broken);
  await expect(backdrop.locator('[data-token="comment"]')).toHaveText("-- <b>Leave & keep</b>");
  await expect(backdrop.locator("b")).toHaveCount(0);
  await expect(apply).toBeDisabled();
  await source.fill(code.replace("S : out bit", "Y : out bit"));
  await expect(editor.getByRole("alert")).toContainText("directions");
  await expect(apply).toBeDisabled();
  expect(await calls(page, "commit_macro_properties")).toHaveLength(0);

  // Keep the text overlay aligned when both scrollbars are active, after
  // resizing the input, and when shortening the document removes both bars.
  const long = code + ("\n-- " + "A long comment. ".repeat(20)).repeat(40);
  await source.fill(long);
  await expect(backdrop).toHaveJSProperty("textContent", long);
  for (const height of [145, 245])
  {
    await source.evaluate((input, height) =>
    {
      input.style.height = height + "px";
      input.scrollTo(120, height * 2);
    }, height);
    await expect(source).toHaveJSProperty("scrollLeft", 120);
    await expect(source).toHaveJSProperty("scrollTop", height * 2);
    await expect(backdrop).toHaveJSProperty("scrollLeft", 120);
    await expect(backdrop).toHaveJSProperty("scrollTop", height * 2);
    const viewport = await source.evaluate(input => [input.clientWidth, input.clientHeight]);
    await expect.poll(() => backdrop.evaluate(pre => [pre.clientWidth, pre.clientHeight])).toEqual(viewport);
  }
  const updated = code.replace("3 ns", "8 ns");
  await source.fill(updated);
  await expect(backdrop).toHaveJSProperty("scrollTop", 0);
  await expect(backdrop).toHaveJSProperty("scrollLeft", 0);
  await expect(backdrop).toHaveJSProperty("textContent", updated);
  await apply.click();
  await expect(editor).toHaveCount(0);
  expect(await calls(page, "commit_macro_properties")).toEqual([{ token: "edit", name: "HalfAdder",
    label: "U", parameters: "", device: null, embed: false, vhdl: updated }]);
  await properties();
  await expect(source).toHaveValue(updated);
  await expect(backdrop).toHaveJSProperty("textContent", updated);
});
