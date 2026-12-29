import { expect, test, type Page } from "@playwright/test";
import type { MacroSpec } from "../src/macro-wizard/types";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

type Args = { token?: string; owner?: string; url?: string; index?: number; spec?: MacroSpec };
type Call = { command: string; args: Args };
const address = "https://example.com/models/passive.zip";

async function openWizard(page: Page)
{
  await mockTauri(page, empty =>
  {
    const snapshot = { ...empty, format: "tsm", access: "edit", interactiveOwner: "a:[]",
      name: "Circuit", documentId: "a", documents: [{ id: "a", name: "Circuit", modified: false }] };
    const calls: Call[] = [];
    const source = { token: "web", file: "example.com / passive.zip", schematic: false, current: false, canEmbed: true,
      mustEmbed: true, members: ["examples/test.lib", "analog/dividers.lib", "analog/invalid.mod"], member: null, choices: [], text: "" };
    const single = { ...source, members: [], file: "example.com / load.lib",
      choices: [{ name: "Load", terminals: ["A", "B"], optionalTerminals: [], defaults: "", line: 1, endLine: 3 }],
      text: ".SUBCKT Load A B\nR1 A B 10k\n.ENDS" };
    const pair = { choices: [...single.choices,
      { name: "Divider", terminals: ["IN", "OUT", "REF"], optionalTerminals: [], defaults: "high=2k low=1k", line: 4, endLine: 7 }],
      text: single.text + "\n.SUBCKT Divider IN OUT REF PARAMS: high=2k low=1k\nR1 IN OUT {high}\nR2 OUT REF {low}\n.ENDS" };
    const preview = { part: { id: 1, kind: "Macro", at: { x: 0, y: 0 }, rotation: "None", mirrored: false, label: "U1",
      value: "Divider", hidden: false, locked: false, pins: [] }, symbol: { id: 1, name: "Divider", available: true, class: null,
        bounds: { left: 0, top: 0, right: 6, bottom: 3 }, notices: [], primitives: [
          { type: "shape", mode: "rectangle", from: { x: 0, y: 0 }, to: { x: 6, y: 3 }, stroke: [0,0,0], fill: null, width: 1 }] } };
    Object.assign(window, { isTauri: true, macroCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Args = {}) =>
      {
        if (command.includes("macro")) { calls.push({ command, args }); }
        switch (command)
        {
          case "analysis_status": return { sources: [], canRepeat: false, result: null };
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          case "browse_macro_source": return { ...source, token: "disk", file: "D:/models/passive.zip" };
          case "download_macro_source":
            if (args.url?.endsWith("cancel.lib")) { return null; }
            if (args.url?.endsWith("missing.lib")) { throw new Error("Download failed (404)."); }
            return args.url?.endsWith(".zip") ? source : single;
          case "select_macro_member":
            if (args.index === 2) { throw new Error("No SPICE subcircuit in this file."); }
            return { ...source, token: args.token, member: args.index, ...(args.index === 1 ? pair
              : { choices: single.choices, text: single.text }) };
          case "macro_shapes": return [];
          case "preview_macro":
            if (args.spec?.member === 0 && args.spec?.token === "disk")
            {
              return new Promise((_, reject) => Object.assign(window, { rejectOld: () => reject(new Error("Late preview")) }));
            }
            return preview;
          case "save_new_macro": return preview;
          default: return snapshot;
        }
      },
    } });
  }, emptySnapshot);
  await page.goto("/");
  await page.getByRole("menuitem", { name: "Tools", exact: true }).click();
  await page.locator('[data-command-id="mnMacroManager"]').click();
  return page.getByRole("dialog", { name: "New Macro Wizard" });
}

function calls(page: Page, command: string)
{
  return page.evaluate(name => (window as unknown as { macroCalls: Call[] }).macroCalls
    .filter(call => call.command === name).map(call => call.args), command);
}

test("web ZIP member and model survive review and submit exactly the previewed assignments", async ({ page }) =>
{
  const wizard = await openWizard(page);
  const next = wizard.getByRole("button", { name: "Next", exact: true });
  await wizard.getByRole("button", { name: "From web…" }).click();
  const input = wizard.getByLabel("SPICE model or ZIP address");
  await input.fill(address);
  if (process.env.TIARA_DOWNLOAD_SCREENSHOTS)
  {
    await wizard.screenshot({ path: process.env.TIARA_DOWNLOAD_SCREENSHOTS + "/download-address.png" });
  }
  await input.press("Enter");
  const member = wizard.getByLabel("File in ZIP");
  await expect(member).toBeVisible();
  expect(await calls(page, "download_macro_source")).toEqual([{ owner: "a:[]", url: address }]);
  await expect(next).toBeDisabled();
  await member.selectOption("1");
  await expect(next).toBeDisabled();
  await wizard.getByLabel("Model", { exact: true }).selectOption("1");
  await expect(wizard.getByLabel("Embed source")).toBeChecked();
  await expect(wizard.getByLabel("Embed source")).toBeDisabled();
  await expect(wizard.getByText(/offline/)).toBeVisible();
  await expect(wizard.getByLabel("Source excerpt")).toContainText("R2 OUT REF {low}");
  await expect(wizard.getByLabel("Source excerpt")).not.toContainText("Load");
  expect(await calls(page, "select_macro_member")).toEqual([{ token: "web", index: 1 }]);
  if (process.env.TIARA_DOWNLOAD_SCREENSHOTS)
  {
    await wizard.screenshot({ path: process.env.TIARA_DOWNLOAD_SCREENSHOTS + "/download-macro.png" });
  }
  await next.click();
  await next.click();
  await expect(wizard.getByLabel("Source excerpt")).toContainText("Divider IN OUT REF");
  await wizard.getByLabel("Pin 1 terminal").selectOption("1");
  await wizard.getByRole("button", { name: "Save and place…" }).click();
  await expect(page.locator(".pending-macro")).toBeVisible();
  const spec = { token: "web", member: 1, choice: 1, name: "Divider", embed: true, device: null,
    pins: [{ name: "IN", terminal: 1 }, { name: "OUT", terminal: 0 }, { name: "REF", terminal: 2 }] };
  expect((await calls(page, "preview_macro")).at(-1)).toEqual({ spec });
  expect(await calls(page, "save_new_macro")).toEqual([{ spec }]);
  expect(await calls(page, "download_macro_source")).toHaveLength(1);
});

test("HTTPS validation, declined confirmation, download errors and direct-file retry", async ({ page }) =>
{
  const wizard = await openWizard(page);
  const web = wizard.getByRole("button", { name: "From web…" });
  const download = wizard.getByRole("button", { name: "Download…" });
  const input = wizard.getByLabel("SPICE model or ZIP address");
  await web.click();
  for (const bad of ["", "http://example.com/a.lib", "https://user:pass@example.com/a.lib", "file:///C:/test.lib"])
  {
    await input.fill(bad);
    await expect(download).toBeDisabled();
  }
  expect(await calls(page, "download_macro_source")).toHaveLength(0);
  await input.fill("https://example.com/cancel.lib");
  await download.click();
  await expect(download).toBeEnabled();
  await expect(wizard.getByRole("alert")).toHaveCount(0);
  await input.fill("https://example.com/missing.lib");
  await download.click();
  await expect(wizard.getByRole("alert")).toContainText("404");
  await input.fill("https://example.com/load.lib?temporary=yes");
  await download.click();
  await expect(wizard.getByLabel("Macro name")).toHaveValue("Load");
  await expect(wizard.getByLabel("Embed source")).toBeChecked();
  await expect(wizard.getByLabel("File in ZIP")).toHaveCount(0);
  await web.click();
  await expect(input).toHaveValue("");
  await wizard.getByRole("button", { name: "Keep current source" }).click();
  await page.keyboard.press("Escape");
  await expect.poll(() => calls(page, "discard_macro_wizard")).toEqual([{ token: "web" }]);
  expect(await calls(page, "save_new_macro")).toHaveLength(0);
});

test("local ZIP selection clears stale mappings, ignores delayed previews and allows retry", async ({ page }) =>
{
  const wizard = await openWizard(page);
  const next = wizard.getByRole("button", { name: "Next", exact: true });
  const back = wizard.getByRole("button", { name: "Back" });
  const member = wizard.getByLabel("File in ZIP");
  await wizard.getByRole("button", { name: "Browse…" }).click();
  await member.selectOption("0");
  await next.click();
  await next.click();
  await wizard.getByLabel("Pin 1 name").fill("Previous");
  await expect.poll(async () => (await calls(page, "preview_macro")).at(-1)?.spec?.pins[0].name).toBe("Previous");
  await back.click();
  await back.click();
  await member.selectOption("2");
  await expect(wizard.getByRole("alert")).toContainText("No SPICE subcircuit");
  await expect(wizard.getByLabel("Macro name")).toHaveCount(0);
  await expect(next).toBeDisabled();
  await member.selectOption("1");
  await wizard.getByLabel("Model", { exact: true }).selectOption("1");
  await next.click();
  await next.click();
  await expect(wizard.getByLabel("Pin 1 name")).toHaveValue("IN");
  const save = wizard.getByRole("button", { name: "Save and place…" });
  await expect(save).toBeEnabled();
  await page.evaluate(() => (window as unknown as { rejectOld: () => void }).rejectOld());
  await expect(wizard.getByText("Late preview")).toHaveCount(0);
  await save.click();
  await expect(page.locator(".pending-macro")).toBeVisible();
  expect((await calls(page, "save_new_macro"))[0].spec).toMatchObject({ token: "disk", member: 1, choice: 1, embed: true });
  expect(await calls(page, "download_macro_source")).toHaveLength(0);
});
