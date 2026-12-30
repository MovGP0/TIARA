import { expect, test, type Page } from "@playwright/test";
import type { MacroSpec } from "../src/macro-wizard/types";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

type Call = { command: string; args: { spec?: MacroSpec; owner?: string; token?: string } };

async function openWizard(page: Page, mode: "normal" | "missing" | "retry" | "tsc" = "normal")
{
  await mockTauri(page, ({ empty, mode }) =>
  {
    const calls: Call[] = [];
    const snapshot = {
      ...empty, format: "tsm", access: "edit", interactiveOwner: "a:[5]",
      name: "Buffer", documentId: "a", documents: [{ id: "a", name: "Buffer", modified: true }],
    };
    const source = {
      token: "sheet", file: "Current circuit · Buffer", schematic: true, current: true, canEmbed: true, text: "",
      choices: [{ name: "Buffer", terminals: ["Input", "Output"], optionalTerminals: [], defaults: "", line: 0, endLine: 0 }],
    };
    const preview = {
      part: { id: 1, kind: "Macro", at: { x: 0, y: 0 }, rotation: "None", mirrored: false, label: "U1",
        value: "Buffer", hidden: false, locked: false, pins: [
          { name: "A", offset: { x: 0, y: 2 } }, { name: "Y", offset: { x: 8, y: 2 } },
        ] },
      symbol: { id: 1, name: "Buffer", available: true, class: null, notices: [],
        bounds: { left: 0, top: 0, right: 8, bottom: 4 },
        primitives: [
          { type: "line", from: { x: 0, y: 2 }, to: { x: 2, y: 2 } },
          { type: "polyline", points: [{ x: 2, y: 0 }, { x: 6, y: 2 }, { x: 2, y: 4 }, { x: 2, y: 0 }] },
          { type: "line", from: { x: 6, y: 2 }, to: { x: 8, y: 2 } },
        ] },
    };
    Object.assign(window, { isTauri: true, wizardCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Call["args"] = {}) =>
      {
        if (command.includes("macro")) { calls.push({ command, args }); }
        const count = calls.filter(call => call.command === command).length;
        switch (command)
        {
          case "analysis_status": return { sources: [], canRepeat: false, result: null };
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          case "current_macro_source":
            if (mode === "missing") { throw new Error("The draft has no Macro Pin components."); }
            return source;
          case "browse_macro_source":
            if (mode === "tsc") {
              return { ...source, token: "disk", file: "Divider.TSC", current: false,
                choices: [{ ...source.choices[0], name: "Divider", terminals: ["OUT", "IN", "REF"] }] };
            }
            if (mode === "normal" && count === 1) { return null; }
            if (mode === "normal" && count === 2) { throw new Error("Invalid draft."); }
            return { ...source, token: "disk", file: "Other.tsm", current: false,
              choices: [{ ...source.choices[0], name: "Other", terminals: ["Left", "Right"] }] };
          case "macro_shapes":
            if (mode === "retry" && count === 1) { throw new Error("Catalogue unavailable."); }
            return [
              { device: "Driver", library: "Analog", functions: ["Amplifier"], pins: ["In", "Out"] },
              { device: "Driver", library: "Logic", functions: ["Amplifier", "Buffer"], pins: ["A", "Y"] },
              { device: "Switch", library: null, functions: ["Relay"], pins: ["1", "2"] },
              { device: "Triple", library: "Logic", functions: ["Amplifier"], pins: ["A", "B", "Y"] },
            ];
          case "preview_macro": return preview;
          case "save_new_macro": return count === 1 ? null : preview;
          default: return snapshot;
        }
      },
    } });
  }, { empty: emptySnapshot, mode });
  await page.goto("/");
  await page.getByRole("menuitem", { name: "Tools", exact: true }).click();
  await page.locator('[data-command-id="mnMacroManager"]').click();
  const wizard = page.getByRole("dialog", { name: "New Macro Wizard" });
  if (mode === "tsc") {
    await expect(wizard).toContainText(".tsc");
    await wizard.getByRole("button", { name: "Browse…" }).click();
  } else {
    await wizard.getByRole("button", { name: "Use current circuit" }).click();
  }
  return wizard;
}

function calls(page: Page, command: string)
{
  return page.evaluate(name => (window as unknown as { wizardCalls: Call[] }).wizardCalls
    .filter(call => call.command === name).map(call => call.args), command);
}

test("native TSC schematics embed the original file and expose just the advertised terminals", async ({ page }) =>
{
  const wizard = await openWizard(page, "tsc");
  await expect(wizard.getByLabel("Source file")).toHaveText("Divider.TSC");
  await expect(wizard).toContainText("Terminals: OUT, IN, REF");
  await expect(wizard).toContainText("copy of the original TSC");
  await expect(wizard.getByLabel("Embed source")).toBeChecked();
  await expect(wizard.getByLabel("Embed source")).toBeDisabled();
  await expect(wizard.getByLabel("Source excerpt")).toHaveCount(0);
  if (process.env.TIARA_WIZARD_SCREENSHOTS) {
    await wizard.screenshot({ path: process.env.TIARA_WIZARD_SCREENSHOTS + "/native-macro.png" });
  }
  const next = wizard.getByRole("button", { name: "Next", exact: true });
  await next.click();
  await next.click();
  await expect(wizard.getByLabel(/^Pin \d+ terminal$/)).toHaveCount(3);
  await wizard.getByRole("button", { name: "Save and place…" }).click();
  await expect.poll(() => calls(page, "save_new_macro")).toMatchObject([{ spec: { name: "Divider", embed: true } }]);
});

test("the selected library, current sheet and manual pin mapping survive Back and canceled choices", async ({ page }) =>
{
  const wizard = await openWizard(page);
  const next = wizard.getByRole("button", { name: "Next", exact: true });
  const back = wizard.getByRole("button", { name: "Back" });
  const browse = wizard.getByRole("button", { name: "Browse…" });
  await expect(wizard.getByLabel("Embed source")).toBeChecked();
  await expect(wizard.getByLabel("Embed source")).toBeDisabled();
  expect(await calls(page, "current_macro_source")).toEqual([{ owner: "a:[5]" }]);
  await next.click();
  await expect(wizard.getByText("Symbol · 2 pins")).toBeVisible();
  const search = wizard.getByRole("searchbox");
  await search.fill("logic driver");
  await expect(wizard.getByRole("radio", { name: /Driver/ })).toHaveCount(1);
  await search.fill("Amplifier");
  await expect(wizard.getByRole("radio")).toHaveCount(3);
  const selected = wizard.getByRole("radio", { name: /Driver Logic/ });
  await selected.check();
  await expect(wizard.getByText("Driver · Logic")).toBeVisible();
  await expect(wizard.getByLabel("Source file")).toHaveText("Current circuit · Buffer");
  if (process.env.TIARA_WIZARD_SCREENSHOTS)
  {
    await wizard.screenshot({ path: process.env.TIARA_WIZARD_SCREENSHOTS + "/current-macro-wizard.png" });
  }
  await next.click();
  await expect(wizard.getByLabel("Pin 1 name")).toHaveValue("A");
  await wizard.getByLabel("Pin 1 terminal").selectOption("1");
  await back.click();
  await back.click();
  await browse.click();
  await expect(wizard.getByLabel("Macro name")).toHaveValue("Buffer");
  await browse.click();
  await expect(wizard.getByRole("alert")).toContainText("Invalid draft");
  await next.click();
  await expect(selected).toBeChecked();
  await expect(search).toHaveValue("Amplifier");
  await next.click();
  await expect(wizard.getByLabel("Pin 1 terminal")).toHaveValue("1");
  const save = wizard.getByRole("button", { name: "Save and place…" });
  await save.click();
  await expect(save).toBeEnabled();
  await save.click();
  await expect(page.locator(".pending-macro")).toBeVisible();
  const spec = { token: "sheet", choice: 0, name: "Buffer", embed: true, device: "Driver", library: "Logic",
    pins: [{ name: "A", terminal: 1 }, { name: "Y", terminal: 0 }] };
  expect((await calls(page, "preview_macro")).at(-1)?.spec).toEqual(spec);
  expect(await calls(page, "save_new_macro")).toEqual([{ spec }, { spec }]);
  expect(await calls(page, "macro_shapes")).toEqual([{ token: "sheet", choice: 0 }]);
});

test("missing macro pins prevent advancing and a file can still be selected", async ({ page }) =>
{
  const wizard = await openWizard(page, "missing");
  await expect(wizard.getByRole("alert")).toContainText("no Macro Pin components");
  await expect(wizard.getByRole("button", { name: "Next" })).toBeDisabled();
  await wizard.getByRole("button", { name: "Browse…" }).click();
  await expect(wizard.getByLabel("Macro name")).toHaveValue("Other");
  await page.keyboard.press("Escape");
  await expect.poll(() => calls(page, "discard_macro_wizard")).toEqual([{ token: "disk" }]);
});

test("retry recovers the catalogue and a new source resets the search, selection and pins", async ({ page }) =>
{
  const wizard = await openWizard(page, "retry");
  const next = wizard.getByRole("button", { name: "Next" });
  await next.click();
  await expect(wizard.getByRole("alert")).toContainText("Catalogue unavailable");
  await wizard.getByRole("button", { name: "Retry" }).click();
  const search = wizard.getByRole("searchbox");
  await search.fill("unavailable");
  await expect(wizard.getByText("No symbols match the search.")).toBeVisible();
  await search.fill("analog");
  await wizard.getByRole("radio", { name: /Driver Analog/ }).check();
  await wizard.getByRole("button", { name: "Back" }).click();
  await wizard.getByRole("button", { name: "Browse…" }).click();
  await expect(wizard.getByLabel("Source file")).toHaveText("Other.tsm");
  await next.click();
  await expect(search).toHaveValue("");
  await expect(wizard.getByRole("radio", { name: "Generated symbol" })).toBeChecked();
  await next.click();
  await expect(wizard.getByLabel("Pin 1 name")).toHaveValue("Left");
  expect((await calls(page, "macro_shapes")).map(call => call.token)).toEqual(["sheet", "sheet", "disk"]);
});
