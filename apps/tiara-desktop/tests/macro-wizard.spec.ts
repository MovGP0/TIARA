import { expect, test, type Page } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";
import type { MacroSpec } from "../src/macro-wizard/types";

async function open(page: Page, mode = "normal")
{
  await mockTauri(page, ({ empty, mode }) =>
  {
    const calls: { command: string; args: Record<string, unknown> }[] = [];
    const tabs = [{ id: "a", name: "Circuit", modified: false }];
    const snapshot = { ...empty, format: mode === "native" ? "tsc" : "tsm", access: "edit", interactiveOwner: "a:[]",
      name: "Circuit", documentId: "a", documents: tabs };
    const source = { token: "wizard-1", file: "D:/models/example.lib", schematic: false, canEmbed: true,
      choices: [{ name: "Buf", terminals: ["in", "out"], optionalTerminals: [["VDD","$G_DPWR"],["VSS","$G_DGND"]], defaults: "gain=2", line: 1, endLine: 2 },
        { name: "Pair", terminals: ["p", "n"], optionalTerminals: [], defaults: "", line: 3, endLine: 4 }],
      text: ".subckt Buf in out OPTIONAL: VDD=$G_DPWR VSS=$G_DGND params: gain=2\n.ends\n.subckt Pair p n\n.ends" };
    const preview = { part: { id: 1, kind: "Macro", at: { x: 0, y: 0 }, rotation: "None", mirrored: false, label: "U1",
      value: "Buf", hidden: false, locked: false, pins: [] }, symbol: { id: 1, name: "Buf", available: true, class: null,
        bounds: { left: 0, top: 0, right: 6, bottom: 3 }, notices: [], primitives: [
          { type: "shape", mode: "rectangle", from: { x: 0, y: 0 }, to: { x: 6, y: 3 }, stroke: [0,0,0], fill: null, width: 1 }] } };
    const linked = { ...snapshot, parts: [preview.part], symbols: [preview.symbol], selected: [1],
      spiceLink: { id: 1, model: "Buf", file: "original.lib", resolved: false, legacy: mode === "legacy" } };
    Object.assign(window, { isTauri: true, __macroCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        if (command.includes("macro") || command === "refresh_spice_link") { calls.push({ command, args }); }
        switch (command)
        {
          case "analysis_status": return { sources: [], canRepeat: false, result: null };
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          case "refresh_spice_link":
          {
            const count = calls.filter(c => c.command === command).length;
            if (count === 1) { return null; }
            if (count === 2) { throw new Error(".SUBCKT Buf differs from its saved declaration."); }
            if (count === 4) { throw new Error("The macro source changed. Browse to it again."); }
            linked.spiceLink = { ...linked.spiceLink, file: "replacement.lib", resolved: true };
            return structuredClone(linked);
          }
          case "browse_macro_source":
            if (mode === "bad" && calls.filter(c => c.command === command).length === 2) { throw new Error("Line 3 has a duplicate terminal."); }
            return source;
          case "macro_shapes": return [{ device: "Amplifier", pins: ["A", "B"] }];
          case "preview_macro": return preview;
          case "save_new_macro":
            if (mode === "stale") { throw new Error("The macro source changed. Browse to it again."); }
            return mode === "cancel" ? null : preview;
          case "place_new_macro": return { ...snapshot, parts: [{ ...preview.part, at: args.at }], symbols: [preview.symbol], selected: [1] };
          default: return mode === "linked" || mode === "legacy" ? structuredClone(linked) : snapshot;
        }
      }
    } });
  }, { empty: emptySnapshot, mode });
  await page.goto("/");
  if (mode === "linked" || mode === "legacy") { return; }
  await page.getByRole("menuitem", { name: "Tools", exact: true }).click();
  const item = page.locator('[data-command-id="mnMacroManager"]');
  if (mode === "native") { await expect(item).toBeDisabled(); return; }
  await item.click();
  const dialog = page.getByRole("dialog", { name: "New Macro Wizard" });
  await expect(dialog.getByRole("button", { name: "Browse…" })).toBeFocused();
  await page.keyboard.press("Enter");
  await dialog.getByLabel("Model", { exact: true }).selectOption("0");
  await expect(dialog.getByLabel("Source excerpt")).toContainText("Buf in out");
  await expect(dialog.getByLabel("Source excerpt")).not.toContainText("Pair");
}

async function calls(page: Page, name: string)
{
  return page.evaluate(command => (window as unknown as { __macroCalls: {command: string; args: {spec: MacroSpec; token: string}}[] })
    .__macroCalls.filter(c => c.command === command).map(c => c.args), name);
}

const next = (page: Page) => page.getByRole("button", { name: "Next", exact: true }).click();
const save = (page: Page) => page.getByRole("button", { name: "Save and place…" });

test("default nodes follow the selected model and stay out of symbol pin assignments", async ({ page }) =>
{
  await open(page);
  const excerpt = page.getByLabel("Source excerpt");
  await expect(excerpt).toHaveAttribute("data-language", "spice");
  await expect(excerpt.locator('[data-token="directive"]').first()).toHaveText(".subckt");
  await expect(excerpt).toHaveJSProperty("textContent", ".subckt Buf in out OPTIONAL: VDD=$G_DPWR VSS=$G_DGND params: gain=2\n.ends");
  const optional = page.getByText("Optional terminal defaults");
  await expect(optional).toContainText("VDD=$G_DPWR, VSS=$G_DGND");
  await expect(page.locator("figcaption")).toContainText("Parameters gain=2");
  const model = page.getByLabel("Model", { exact: true });
  await model.selectOption("1");
  await expect(excerpt).toHaveJSProperty("textContent", ".subckt Pair p n\n.ends");
  await expect(optional).toHaveCount(0);
  await expect(page.locator("figcaption")).not.toContainText("gain=2");
  await model.selectOption("0");
  await expect(optional).toContainText("VDD=$G_DPWR");
  await next(page);
  await next(page);
  await expect(excerpt.locator('[data-token="directive"]').last()).toHaveText(".ends");
  await expect(page.getByLabel(/^Pin \d+ terminal$/)).toHaveCount(2);
  await expect(page.getByLabel("Pin 1 terminal").locator("option")).toHaveCount(2);
});

test("generated symbol keeps pin labels, deliberate assignments and one-shot placement", async ({page}) =>
{
  await open(page);
  await page.getByLabel("Macro name").fill("GainStage");
  await page.getByLabel("Embed source").check();
  await next(page);
  await next(page);
  await page.getByLabel("Pin 1 name").fill("out");
  await expect(save(page)).toBeDisabled();
  await page.getByLabel("Pin 1 name").fill("IN+");
  await page.getByLabel("Move pin 1 down").click();
  await expect(page.getByLabel("Pin 2 name")).toHaveValue("IN+");
  await expect(page.getByLabel("Pin 2 terminal")).toHaveValue("0");
  await page.getByLabel("Pin 1 terminal").selectOption("0");
  await expect(page.getByLabel("Pin 2 terminal")).toHaveValue("1");
  await save(page).click();
  await expect(page.locator(".pending-macro")).toBeVisible();
  expect((await calls(page,"save_new_macro"))[0].spec).toEqual({ token: "wizard-1", name: "GainStage", embed: true,
    device: null, choice: 0, pins: [{ name: "out", terminal: 0 }, { name: "IN+", terminal: 1 }] });
  expect(await calls(page,"place_new_macro")).toHaveLength(0);
  const sheet = page.getByRole("application",{name:"Schematic sheet"});
  await sheet.click({position:{x:140,y:150}});
  await expect(page.locator(".pending-macro")).toHaveCount(0);
  await sheet.click({position:{x:230,y:130}});
  expect(await calls(page,"place_new_macro")).toEqual([expect.objectContaining({token:"wizard-1"})]);
});

test("installed pins are read-only and cancelling save preserves the wizard",async ({page}) =>
{
  await open(page,"cancel");
  await next(page);
  await page.getByLabel(/Amplifier/).check();
  await next(page);
  await expect(page.getByLabel("Pin 1 name")).toHaveValue("A");
  await expect(page.getByLabel("Pin 1 name")).not.toBeEditable();
  await save(page).click();
  await expect(page.getByRole("dialog")).toBeVisible();
  await page.getByRole("button",{name:"Back"}).click();
  await page.keyboard.press("Escape");
  await expect.poll(async () => (await calls(page,"discard_macro_wizard")).length).toBe(1);
  expect(await calls(page,"place_new_macro")).toHaveLength(0);
});

test("bad replacement clears any previous choice",async ({page}) =>
{
  await open(page,"bad");
  await page.getByRole("button",{name:"Browse…"}).click();
  await expect(page.getByRole("alert")).toContainText("duplicate terminal");
  await expect(page.getByLabel("Macro name")).toHaveCount(0);
  await expect(page.getByRole("button",{name:"Next",exact:true})).toBeDisabled();
});

test("changed source keeps the error in the wizard",async ({page}) =>
{
  await open(page,"stale");
  await next(page);
  await next(page);
  await save(page).click();
  await expect(page.getByRole("alert")).toContainText("source changed");
  expect(await calls(page,"place_new_macro")).toHaveLength(0);
});

test("Escape discards the placement preview without changing the saved file",async ({page}) =>
{
  await open(page);
  await next(page);
  await next(page);
  await save(page).click();
  await expect(page.locator(".pending-macro")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.locator(".pending-macro")).toHaveCount(0);
  await expect.poll(async () => (await calls(page,"discard_macro_wizard")).length).toBe(1);
  expect(await calls(page,"place_new_macro")).toHaveLength(0);
});

test("native sheets cannot accept TIARA macro placements",async ({page}) => { await open(page,"native"); });

test("Ctrl+Shift+M reopens the wizard and a different declaration replaces the mapping", async ({page}) =>
{
  await open(page);
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await page.getByRole("application",{name:"Schematic sheet"}).focus();
  await page.keyboard.press("Control+Shift+m");
  const dialog = page.getByRole("dialog",{name:"New Macro Wizard"});
  await dialog.getByRole("button",{name:"Browse…"}).click();
  await dialog.getByLabel("Model",{exact:true}).selectOption("1");
  await expect(dialog.getByLabel("Macro name")).toHaveValue("Pair");
  await next(page);
  await next(page);
  await expect(dialog.getByLabel("Pin 1 name")).toHaveValue("p");
  await expect(dialog.getByLabel("Source excerpt")).toContainText("Pair p n");
  await save(page).click();
  await expect(page.locator(".pending-macro")).toBeVisible();
  expect((await calls(page,"save_new_macro"))[0].spec.choice).toBe(1);
  await page.keyboard.press("Enter");
  await expect(page.locator(".pending-macro")).toHaveCount(0);
  expect(await calls(page,"place_new_macro")).toHaveLength(1);
});

test("a linked placement keeps its last accepted file across cancel and stale refresh", async ({page}) =>
{
  await open(page, "linked");
  const panel = page.getByRole("region", { name: "Linked SPICE model" });
  await expect(panel).toContainText("original.lib");
  await expect(panel).toContainText("entire file");
  const choose = panel.getByRole("button", { name: "Choose SPICE library…" });
  await choose.click();
  await expect(choose).toBeEnabled();
  await expect(panel).toContainText("original.lib");
  await choose.click();
  await expect(page.getByText(/differs from its saved declaration/)).toBeVisible();
  await expect(panel).toContainText("original.lib");
  await choose.click();
  await expect(panel).toContainText("replacement.lib");
  await expect(panel).toContainText("Simulation uses the saved copy");
  await panel.getByRole("button", { name: "Refresh SPICE library…" }).click();
  await expect(page.getByText(/macro source changed/)).toBeVisible();
  await expect(panel).toContainText("replacement.lib");
  expect(await calls(page, "refresh_spice_link")).toEqual(Array(4).fill({owner:"a:[]",id:1}));
});

test("old links with no recorded terminal defaults explain how to rebuild", async ({page}) =>
{
  await open(page, "legacy");
  const panel = page.getByRole("region", { name: "Linked SPICE model" });
  await expect(panel).toContainText("Rebuild it in New Macro Wizard");
  await expect(panel.getByRole("button")).toHaveCount(0);
});
