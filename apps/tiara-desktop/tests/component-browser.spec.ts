import { expect, test } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import mainReference from "../src/reference/main-ui.json" with { type: "json" };
import { emptySnapshot, palette } from "../src/types";
import type { Page } from "@playwright/test";

async function componentPlacement(page: Page)
{
  await mockTauri(page, ({ empty, basics }) =>
  {
    const calls: { command: string; args: Record<string, unknown> }[] = [];
    Object.assign(window, { isTauri: true, __calls: calls,
      __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        calls.push({ command, args });
        if (command === "library_snapshot")
        {
          return { installed: true, totalModels: 1, categories: ["Diode"], groups: [
            { id: "basic", name: "Basic", entries: [...basics.map((item) => ({ id: `basic-${item.kind}`, name: item.name, kind: item.kind, category: null })),
              { id: "unsupported", key: "library-fixture:unsupported", name: "Potentiometer", kind: null, category: null },
              { id: "diodes", name: "Diodes", kind: null, category: "Diode" }] },
            { id: "other", name: "Other", entries: [] },
          ] };
        }
        if (command === "catalogue_search")
        {
          return { total: 1, offset: 0, limit: 100, entries: [
            { id: 7, name: "DIODE_MODEL", maker: "Owned", category: "Diode", kind: "MODEL", pins: ["A", "K"], reason: "The installed catalogue has no resolved pinout." },
          ] };
        }
        return structuredClone(empty);
      } },
    });
  }, { empty: emptySnapshot, basics: palette.filter(item => !item.measurement) });
  await page.goto("/");
}

async function placedKinds(page: Page)
{
  return page.evaluate(() => (window as unknown as { __calls: { command: string; args: { edit?: { type: string; kind?: string } } }[] })
    .__calls.filter((call) => call.command === "edit" && call.args.edit?.type === "place").map((call) => call.args.edit?.kind));
}

test("each supported component button sends its own type to placement", async ({ page }) =>
{
  await componentPlacement(page);
  for (const item of palette)
  {
    if (item.kind === "Voltmeter")
    {
      await page.getByLabel("Component group").selectOption({ label: "Instruments" });
      await expect(page.locator(".palette button")).toHaveCount(17);
    }
    await page.locator(`[data-component-id="basic-${item.kind}"]`).click();
    await page.locator(".schematic").click({ position: { x: 240, y: 160 } });
    await expect.poll(() => placedKinds(page)).toHaveLength(palette.indexOf(item) + 1);
  }
  expect(await placedKinds(page)).toEqual(palette.map((item) => item.kind));
});

test("choosing an unavailable component cancels the previous capacitor placement", async ({ page }) =>
{
  await componentPlacement(page);
  await page.locator('[data-component-id="basic-C"]').click();
  await page.locator('[data-component-id="unsupported"]').click();
  await expect(page.getByRole("alert")).toContainText("Potentiometer: symbol unavailable.");
  await page.locator(".schematic").click({ position: { x: 240, y: 160 } });
  expect(await placedKinds(page)).toEqual([]);
  await expect(page.locator(".status-bar")).toContainText("Select");
  await page.locator('[data-component-id="basic-R"]').click();
  await page.locator(".schematic").click({ position: { x: 300, y: 160 } });
  await expect.poll(() => placedKinds(page)).toEqual(["R"]);
});

test("component groups, categories and model selection cannot retain an old placement type", async ({ page }) =>
{
  await componentPlacement(page);
  await page.locator('[data-component-id="basic-C"]').click();
  await page.getByRole("combobox", { name: "Component group" }).selectOption("other");
  await page.locator(".schematic").click({ position: { x: 240, y: 160 } });
  expect(await placedKinds(page)).toEqual([]);
  await page.getByRole("combobox", { name: "Component group" }).selectOption("basic");
  await page.locator('[data-component-id="basic-C"]').click();
  await page.locator('[data-component-id="diodes"]').click();
  await page.locator(".schematic").click({ position: { x: 240, y: 160 } });
  expect(await placedKinds(page)).toEqual([]);
  await page.getByRole("tab", { name: "Components", exact: true }).click();
  await page.locator('[data-component-id="basic-C"]').click();
  await page.getByRole("tab", { name: "Installed models", exact: true }).click();
  await page.getByRole("button", { name: "DIODE_MODEL", exact: true }).click();
  await page.locator(".schematic").click({ position: { x: 240, y: 160 } });
  expect(await placedKinds(page)).toEqual([]);
});

test("the browser groups virtual instruments separately without an installation", async ({ page }) =>
{
  await page.goto("/");
  const groups = page.getByRole("combobox", { name: "Component group" });
  const [basic, ...remaining] = mainReference.componentGroups;
  await expect(groups.locator("option")).toHaveText([basic, "Instruments", ...remaining.filter(group => group !== "Meters")]);
  await expect(page.locator(".palette button")).toHaveCount(7);
  await expect(page.getByRole("button", { name: /Resistor/ })).toBeDisabled();
  await groups.selectOption({ label: "Instruments" });
  await expect(page.locator(".palette button")).toHaveCount(17);
  await expect(page.getByRole("button", { name: /Oscilloscope/ })).toBeDisabled();
  await page.getByLabel("Find components").fill("differential");
  await expect(page.locator(".palette button")).toHaveText([/Oscilloscope/]);
  await expect(page.getByText("No installed component library was found.")).toBeVisible();
});

test("installed groups and category buttons use catalogue search and retain device details", async ({ page }) =>
{
  await mockTauri(page, () =>
  {
    Object.assign(window, {
      isTauri: true, __calls: [] as unknown[],
      __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        (window as unknown as { __calls: unknown[] }).__calls.push({ command, args });
        if (command === "library_snapshot")
        {
          return { installed: true, totalModels: 205, categories: ["OpAmp", "Diode"], groups: [
            { id: "basic", name: "Basic", entries: [{ id: "id_component_resistor", name: "Resistor", kind: "R", category: null }] },
            { id: "macros", name: "Spice Macros", entries: [{ id: "id_component_operational_amplifiers", name: "Operational amplifiers", kind: null, category: "OpAmp" }] },
          ] };
        }
        if (command === "catalogue_search")
        {
          const query = args.query as { text: string; offset: number; category: string };
          return { total: query.text ? 1 : 205, offset: query.offset, limit: 100, entries: [
            { id: query.offset, name: query.offset ? "AMP101" : "AMP1", maker: "Test maker", category: "OpAmp", kind: "SUBCKT", pins: ["IN+", "IN-", "OUT"], reason: "The installed catalogue has no resolved pinout." },
          ] };
        }
        return { name: "Empty", parts: [], wires: [], shapes: [], notes: [], selected: [], modified: false, canUndo: false, canRedo: false, notices: [], access: "edit", format: "tsm", symbols: [] };
      } },
    });
  });
  await page.goto("/");
  await page.getByRole("combobox", { name: "Component group" }).selectOption("macros");
  await page.getByRole("button", { name: "Operational amplifiers", exact: true }).click();
  await expect(page.getByRole("combobox", { name: "Model category" })).toHaveValue("OpAmp");
  await expect(page.getByText("205 models", { exact: true })).toBeVisible();
  await page.getByRole("button", { name: "AMP1", exact: true }).click();
  await expect(page.getByLabel("Model details")).toContainText("IN+, IN-, OUT");
  await expect(page.getByRole("button", { name: "Place model" })).toBeDisabled();
  await page.getByRole("button", { name: "Next models" }).click();
  await expect(page.getByRole("button", { name: "AMP101", exact: true })).toBeVisible();
  await page.getByRole("textbox", { name: "Find components" }).fill("AMP1");
  await expect(page.getByText("1 model", { exact: true })).toBeVisible();
  const calls = await page.evaluate(() => (window as unknown as { __calls: { command: string; args: unknown }[] }).__calls);
  expect(calls.some((call) => call.command === "edit")).toBe(false);
  expect(calls).toContainEqual({ command: "catalogue_search", args: { query: { text: "AMP1", category: "OpAmp", offset: 0 } } });
  await page.getByRole("button", { name: "Component library", exact: true }).click();
  await expect(page.getByLabel("Component library panel")).toBeHidden();
  await page.getByRole("button", { name: "Component library", exact: true }).click();
  await expect(page.getByRole("combobox", { name: "Model category" })).toHaveValue("OpAmp");
  await expect(page.getByRole("textbox", { name: "Find components" })).toHaveValue("AMP1");
});
