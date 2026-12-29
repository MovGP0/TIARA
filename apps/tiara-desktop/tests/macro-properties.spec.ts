import { expect, test, type Page } from "@playwright/test";
import type { MacroPropertiesDraft, MacroPropertiesSpec } from "../src/macro-wizard/types";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

type Options = {
  storage?: MacroPropertiesDraft["storage"];
  guard?: "native" | "inspect" | "no-owner" | "multiple" | "none" | "other" | "hidden" | "locked";
  error?: "begin" | "commit" | "preview";
  noDefaults?: boolean;
};
type Host = {
  history: { command: string; args: Record<string, unknown> }[];
  switchScope: () => void;
  releasePreview: () => void;
};

async function open(page: Page, options: Options = {})
{
  await mockTauri(page, ({ empty, options: { storage = "linked", guard, error, noDefaults } }) =>
  {
    const history: Host["history"] = [];
    const spice = storage === "linked" || storage === "embedded";
    const defaults = (spice || storage === "unresolved") && !noDefaults ? "GAIN=1 OFFSET=0" : "";
    const part = (id: number, value = "Buffer") => ({
      id, value, kind: guard === "other" ? "R" : "Macro", label: "U" + id, at: { x: 14 * id, y: 10 },
      rotation: "None", mirrored: false, hidden: guard === "hidden", locked: guard === "locked",
      pins: [{ name: "IN", offset: { x: 0, y: 2 } }, { name: "OUT", offset: { x: 8, y: 2 } }],
    });
    const symbol = (id: number, device: string | null = null) => ({
      id, name: device || "Buffer", available: true, class: null, notices: [],
      bounds: { left: 0, top: 0, right: 8, bottom: 4 },
      primitives: [
        { type: "line", from: { x: 0, y: 2 }, to: { x: 2, y: 2 } },
        device === "Amplifier"
          ? { type: "polyline", points: [{ x: 2, y: 0 }, { x: 6, y: 2 }, { x: 2, y: 4 }, { x: 2, y: 0 }] }
          : { type: "shape", mode: "rectangle", from: { x: 2, y: 0 }, to: { x: 6, y: 4 }, stroke: [0, 0, 0], fill: null, width: 0 },
        { type: "line", from: { x: 6, y: 2 }, to: { x: 8, y: 2 } },
      ],
    });
    let snapshot = {
      ...empty, format: guard === "native" ? "tsc" : "tsm", access: guard === "inspect" ? "inspect" : "edit",
      documentId: "a", interactiveOwner: guard === "no-owner" ? undefined : "a:[5]",
      name: "Circuit", documents: [{ id: "a", name: "Circuit", modified: false }],
      parts: [part(1), part(2)], symbols: [symbol(1), symbol(2)],
      wires: [{ id: 3, from: { x: 22, y: 12 }, to: { x: 28, y: 12 }, kind: "Wire" }],
      selected: guard === "multiple" ? [1, 2] : guard === "none" ? [] : [1],
    };
    const host: Host = {
      history, releasePreview: () => {},
      switchScope: () =>
      {
        snapshot = { ...snapshot, interactiveOwner: "a:[6]" };
        const api = (window as unknown as { __TAURI_INTERNALS__: { invoke(command: string, args: { event: string }): Promise<void> } }).__TAURI_INTERNALS__;
        return api.invoke("plugin:event|emit", { event: "tiara:workspace-refresh" });
      },
    };
    Object.assign(window, { isTauri: true, macroHost: host, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        if (command.includes("macro")) { history.push({ command, args }); }
        const spec = args.spec as MacroPropertiesSpec;
        switch (command)
        {
          case "analysis_status": return { sources: [], canRepeat: false, result: null };
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          case "begin_macro_properties":
            if (error === "begin") { throw new Error("The macro is no longer selected."); }
            return { token: "edit-1", name: "Buffer", label: "U", defaults, parameters: defaults ? "GAIN=2" : "",
              storage, source: spice ? "models/buffer.lib" : "", shape: "Buffer",
              spice: storage === "embedded" ? ".SUBCKT Buffer IN OUT\nR1 IN OUT 1k\n.ENDS Buffer" : undefined,
              shapes: spice ? [{ device: "", pins: ["IN", "OUT"] }, { device: "Amplifier", pins: ["IN", "OUT"] }] : [],
              preview: { part: part(1), symbol: symbol(1) } };
          case "preview_macro_properties":
            if (spec.name === "Slow") { await new Promise<void>(resolve => { host.releasePreview = resolve; }); }
            if (error === "preview" && history.filter(c => c.command === command).length === 1)
            {
              throw new Error("The symbol library is temporarily unavailable.");
            }
            return { part: { ...part(1, spec.name), label: spec.label + "1" }, symbol: symbol(1, spec.device) };
          case "commit_macro_properties":
            if (error === "commit" && history.filter(c => c.command === command).length === 1)
            {
              throw new Error("Could not save this macro.");
            }
            snapshot = { ...snapshot, parts: [part(1, spec.name), part(2)], symbols: [symbol(1, spec.device), symbol(2)] };
            return snapshot;
          case "discard_macro_wizard": case "export_macro": return null;
          default: return snapshot;
        }
      },
    } });
  }, { empty: emptySnapshot, options });
  await page.goto("/");
  await page.getByRole("menuitem", { name: "Tools", exact: true }).click();
  return page.locator('[data-command-id="mnEditMacroProperties"]');
}

async function calls(page: Page, name: string)
{
  return page.evaluate(command => (window as unknown as { macroHost: Host }).macroHost.history
    .filter(c => c.command === command).map(c => c.args), name);
}

const dialog = (page: Page) => page.getByRole("dialog", { name: "Edit Macro Properties" });
const apply = (page: Page) => dialog(page).getByRole("button", { name: "Apply", exact: true });
const value = (page: Page, id: number) => page.locator(`[data-part-id="${id}"] .part-value`);

test("Tools can export one selected macro without entering a schematic scope", async ({ page }) =>
{
  await open(page);
  const command = page.locator('[data-command-id="mnExportMacro"]');
  await expect(command).toBeEnabled();
  await command.click();
  await expect.poll(async () => (await calls(page, "export_macro")).length).toBe(1);
  await expect(value(page, 1)).toHaveText("Buffer");
});

test("Tools stages and previews one macro before applying its name, symbol, storage and parameter overrides", async ({ page }) =>
{
  const item = await open(page);
  await expect(item).toBeEnabled();
  await expect(item).not.toContainText("Ctrl");
  await item.click();
  const editor = dialog(page);
  await expect(editor).toContainText("models/buffer.lib");
  expect(await calls(page, "begin_macro_properties")).toEqual([{ owner: "a:[5]", id: 1 }]);
  const preview = editor.getByRole("complementary", { name: "Macro symbol preview" });
  await expect(preview.locator("[data-native-box]")).toBeVisible();
  const wire = page.locator('[data-wire-id="3"]');
  const original = await wire.innerHTML();
  await expect(editor.getByLabel("SPICE defaults")).toHaveValue("GAIN=1 OFFSET=0");
  await expect(editor.getByLabel("SPICE defaults")).not.toBeEditable();
  await expect(editor.getByLabel("Parameter overrides")).toHaveValue("GAIN=2");
  await expect(editor.locator("summary", { hasText: "SPICE source" })).toHaveCount(0);
  await editor.getByLabel("Macro name").fill(" LineDriver ");
  await editor.getByLabel("Default prefix").fill("AMP");
  await expect(editor).toContainText("This instance keeps U1.");
  await editor.getByLabel("Parameter overrides").fill("GAIN=4 OFFSET=1m");
  await editor.getByLabel("Embed a copy").check();
  await editor.getByLabel("Symbol", { exact: true }).selectOption({ label: "Amplifier" });
  const spec = { token: "edit-1", name: "LineDriver", label: "AMP", parameters: "GAIN=4 OFFSET=1m", embed: true, device: "Amplifier" };
  await expect(preview.locator("[data-native-polyline]")).toBeVisible();
  await expect(preview).toContainText("AMP1");
  expect((await calls(page, "preview_macro_properties")).at(-1)).toEqual({ spec });
  await expect(value(page, 1)).toHaveText("Buffer");
  expect(await calls(page, "commit_macro_properties")).toHaveLength(0);
  if (process.env.TIARA_MACRO_SCREENSHOTS)
  {
    await editor.screenshot({ path: process.env.TIARA_MACRO_SCREENSHOTS + "/macro-properties.png" });
  }
  await apply(page).click();
  await expect(editor).toHaveCount(0);
  expect(await calls(page, "commit_macro_properties")).toEqual([{ spec }]);
  expect(await calls(page, "discard_macro_wizard")).toHaveLength(0);
  await expect(value(page, 1)).toHaveText("LineDriver");
  await expect(page.locator('[data-part-id="1"] .part-label')).toHaveText("U1");
  await expect(page.locator('[data-part-id="1"] [data-native-polyline]')).toBeVisible();
  await expect(value(page, 2)).toHaveText("Buffer");
  expect(await wire.innerHTML()).toEqual(original);
});

for (const guard of ["native", "inspect", "no-owner", "multiple", "none", "other", "hidden", "locked"] as const)
{
  test(`Tools disables macro properties for an ineligible selection (${guard})`, async ({ page }) =>
  {
    await expect(await open(page, { guard })).toBeDisabled();
    expect(await calls(page, "begin_macro_properties")).toHaveLength(0);
  });
}

for (const storage of ["block", "schematic", "unresolved", "embedded"] as const)
{
  test(`${storage} storage cannot be converted to a link and keeps its source on cancel`, async ({ page }) =>
  {
    await (await open(page, { storage })).click();
    const editor = dialog(page);
    await expect(editor).toBeVisible();
    await expect(editor.getByRole("checkbox")).toHaveCount(0);
    if (storage === "embedded") {
      await expect(editor.getByLabel("Parameter overrides")).toBeEditable();
      await editor.locator("summary", { hasText: "SPICE source" }).click();
      const code = editor.getByLabel("SPICE source", { exact: true });
      await expect(code.locator('[data-token="device"]')).toHaveText("R1");
      await expect(code.locator('[data-token="number"]')).toHaveText("1k");
    }
    else
    {
      if (storage === "unresolved")
      {
        await expect(editor.getByLabel("Parameter overrides")).toHaveValue("GAIN=2");
        await expect(editor.getByLabel("Parameter overrides")).not.toBeEditable();
      }
      else { await expect(editor.getByLabel("Parameter overrides")).toHaveCount(0); }
      await expect(editor.getByLabel("Symbol", { exact: true })).toBeDisabled();
    }
    await editor.getByLabel("Macro name").fill("Changed");
    await expect(apply(page)).toBeEnabled();
    if (storage === "embedded") { await page.keyboard.press("Escape"); }
    else { await editor.getByRole("button", { name: "Cancel" }).click(); }
    await expect(editor).toHaveCount(0);
    expect(await calls(page, "discard_macro_wizard")).toEqual([{ token: "edit-1" }]);
    expect(await calls(page, "commit_macro_properties")).toHaveLength(0);
    await expect(value(page, 1)).toHaveText("Buffer");
  });
}

test("prefix validation, blank prefix fallback and automatic shape preserve a link without defaults", async ({ page }) =>
{
  await (await open(page, { noDefaults: true })).click();
  const editor = dialog(page);
  await expect(editor.getByLabel("Parameter overrides")).not.toBeEditable();
  await editor.getByLabel("Macro name").fill(" ");
  await expect(apply(page)).toBeDisabled();
  await editor.getByLabel("Default prefix").fill("Å1");
  await editor.getByLabel("Macro name").fill("Driver");
  await expect(editor.getByRole("alert")).toContainText("letters");
  await expect(apply(page)).toBeDisabled();
  expect(await calls(page, "preview_macro_properties")).toHaveLength(0);
  await editor.getByLabel("Default prefix").fill("");
  await editor.getByLabel("Symbol", { exact: true }).selectOption({ label: "Automatic" });
  await apply(page).click();
  await expect(editor).toHaveCount(0);
  expect(await calls(page, "commit_macro_properties")).toEqual([
    { spec: { token: "edit-1", name: "Driver", label: "U", parameters: "", device: "", embed: false } },
  ]);
});

test("begin failure shows an error without creating a session", async ({ page }) =>
{
  await (await open(page, { error: "begin" })).click();
  await expect(page.getByRole("alert")).toContainText("no longer selected");
  await expect(dialog(page)).toHaveCount(0);
  expect(await calls(page, "discard_macro_wizard")).toHaveLength(0);
});

for (const error of ["preview", "commit"] as const)
{
  test(`a failed ${error} preserves edits and allows retry with the same token`, async ({ page }) =>
  {
    await (await open(page, { error })).click();
    const editor = dialog(page);
    await editor.getByLabel("Macro name").fill("NewName");
    if (error === "commit") { await apply(page).click(); }
    await expect(editor.getByRole("alert")).toContainText(error === "commit" ? "Could not save" : "temporarily unavailable");
    await expect(editor.getByLabel("Macro name")).toHaveValue("NewName");
    await expect(value(page, 1)).toHaveText("Buffer");
    if (error === "preview")
    {
      await expect(apply(page)).toBeDisabled();
      await editor.getByRole("button", { name: "Retry preview" }).click();
    }
    await apply(page).click();
    await expect(editor).toHaveCount(0);
    await expect(value(page, 1)).toHaveText("NewName");
    expect(await calls(page, "begin_macro_properties")).toHaveLength(1);
    expect((await calls(page, "commit_macro_properties")).at(-1)).toEqual({
      spec: { token: "edit-1", name: "NewName", label: "U", parameters: "GAIN=2", embed: false, device: null },
    });
    expect(await calls(page, "discard_macro_wizard")).toHaveLength(0);
  });
}

test("late previews cannot replace newer edits and switching scope discards the session", async ({ page }) =>
{
  await (await open(page)).click();
  const editor = dialog(page);
  await editor.getByLabel("Macro name").fill("Slow");
  await expect.poll(async () => (await calls(page, "preview_macro_properties")).length).toBe(1);
  await expect(apply(page)).toBeDisabled();
  await editor.getByLabel("Macro name").fill("Newer");
  await expect(apply(page)).toBeEnabled();
  await page.evaluate(() => (window as unknown as { macroHost: Host }).macroHost.releasePreview());
  await expect(editor.getByRole("status")).toContainText("Newer");
  await page.evaluate(() => (window as unknown as { macroHost: Host }).macroHost.switchScope());
  await expect(editor).toHaveCount(0);
  await expect.poll(() => calls(page, "discard_macro_wizard")).toEqual([{ token: "edit-1" }]);
  expect(await calls(page, "commit_macro_properties")).toHaveLength(0);
});
