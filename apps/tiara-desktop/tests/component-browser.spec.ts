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
  }, { empty: emptySnapshot, basics: palette.filter(item => !item.measurement && (!item.group || item.kind === "GND")) });
  await page.goto("/");
}

async function placedKinds(page: Page)
{
  return page.evaluate(() => (window as unknown as { __calls: { command: string; args: { edit?: { type: string; kind?: string } } }[] })
    .__calls.filter((call) => call.command === "edit" && call.args.edit?.type === "place").map((call) => call.args.edit?.kind));
}

test("each supported component button sends its own type to placement", async ({ page }) =>
{
  test.slow();
  await componentPlacement(page);
  let group = "Basic";
  for (const item of palette)
  {
    if (item.group && item.group !== group)
    {
      group = item.group;
      await page.getByLabel("Component group").selectOption({ label: group });
    }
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

test("built-in details follow selection and preserve single-click placement", async ({ page }) =>
{
  await componentPlacement(page);
  const panel = page.getByLabel("Component library panel");
  const fields = panel.getByRole("table", { name: "Component metadata" });
  await panel.locator('[data-component-id="basic-R"]').press("Enter");
  await expect(fields).toContainText("Resistor");
  await expect(fields).toContainText("1k");
  await expect(panel.getByLabel("Component symbol preview").locator("svg")).toBeVisible();
  await page.locator(".schematic").click({ position: { x: 240, y: 160 } });
  await expect.poll(() => placedKinds(page)).toEqual(["R"]);
  await panel.getByLabel("Component group").selectOption({ label: "Ground" });
  await panel.locator('[data-component-id="basic-GND"]').press("Enter");
  await expect(fields).toContainText("Schematic only");
  await expect(fields).toContainText("GND");
  await expect(fields).not.toContainText("Resistor");
  await panel.getByLabel("Find components").fill("chassis");
  await expect(fields).toHaveCount(0);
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

test("Power and Ground groups expose each drawing once and support rail aliases", async ({ page }) =>
{
  await componentPlacement(page);
  const panel = page.getByLabel("Component library panel");
  const groups = panel.getByLabel("Component group");
  const search = panel.getByLabel("Find components");
  const drawings = panel.locator(".palette button strong");
  await expect(panel.locator('[data-component-id="basic-GND"]')).toHaveCount(0);
  await groups.selectOption({ label: "Power" });
  await expect(drawings).toHaveText(["Supply rail", "Positive supply", "Negative supply", "Neutral"]);
  await search.fill("VDD");
  await expect(drawings).toHaveText(["Supply rail"]);
  await search.clear();
  await groups.selectOption({ label: "Ground" });
  await expect(drawings).toHaveText(["Ground", "Protective earth", "Chassis ground", "Signal ground", "Functional earth", "Equipotential bonding"]);
  await groups.selectOption({ label: "All components" });
  await expect(panel.locator('[data-component-id="basic-GND"]')).toHaveCount(1);
  await search.fill("AGND");
  await expect(drawings).toHaveText(["Ground"]);
  await search.fill("+3V3");
  await expect(drawings).toHaveText(["Supply rail"]);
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
  await page.getByLabel("Component group").selectOption("basic");
  await page.locator('[data-component-id="basic-C"]').click();
  await page.getByLabel("Component group").selectOption({ label: "All models" });
  await page.getByRole("button", { name: "DIODE_MODEL", exact: true }).click();
  await page.locator(".schematic").click({ position: { x: 240, y: 160 } });
  expect(await placedKinds(page)).toEqual([]);
});

test("the browser groups virtual instruments separately without an installation", async ({ page }) =>
{
  await page.goto("/");
  const groups = page.getByRole("combobox", { name: "Component group" });
  await expect(page.getByLabel("Component library panel").getByRole("tab")).toHaveText(["Components"]);
  await expect(page.getByRole("tab", { name: "Installed Models" })).toHaveCount(0);
  const [basic, ...remaining] = mainReference.componentGroups;
  await expect(groups.locator("option")).toHaveText(["All components", basic, "Power", "Ground", "Instruments", ...remaining.filter(group => group !== "Meters")]);
  await expect(groups.locator("optgroup")).toHaveAttribute("label", "Built-in");
  await expect(page.locator(".palette button")).toHaveCount(6);
  await expect(page.locator('[data-component-id="basic-GND"]')).toHaveCount(0);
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
  await expect(page.getByLabel("Component group")).toHaveValue("model:OpAmp");
  await expect(page.getByText("1–100 of 205", { exact: true })).toBeVisible();
  await page.getByRole("button", { name: "AMP1", exact: true }).click();
  await expect(page.getByLabel("Model details")).toContainText("IN+, IN-, OUT");
  await expect(page.getByRole("button", { name: "Place model" })).toBeDisabled();
  await page.getByRole("button", { name: "Next components" }).click();
  await expect(page.getByRole("button", { name: "AMP101", exact: true })).toBeVisible();
  await page.getByRole("textbox", { name: "Find components" }).fill("AMP1");
  await expect(page.getByText("1–1 of 1", { exact: true })).toBeVisible();
  const calls = await page.evaluate(() => (window as unknown as { __calls: { command: string; args: unknown }[] }).__calls);
  expect(calls.some((call) => call.command === "edit")).toBe(false);
  expect(calls).toContainEqual({ command: "catalogue_search", args: { query: { text: "AMP1", category: "OpAmp", offset: 0 } } });
  await page.getByRole("button", { name: "Component library", exact: true }).click();
  await expect(page.getByLabel("Component library panel")).toBeHidden();
  await page.getByRole("button", { name: "Component library", exact: true }).click();
  await expect(page.getByLabel("Component group")).toHaveValue("model:OpAmp");
  await expect(page.getByRole("textbox", { name: "Find components" })).toHaveValue("AMP1");
});

test("one component search pages saved symbols and installed models without repeating short pages", async ({ page }) =>
{
  await mockTauri(page, empty =>
  {
    const rows = Array.from({ length: 102 }, (_, i) => ({ id: 1_000_000+i, library: "Custom", name: "Mixed " + i, kind: "symbol" }));
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        if (command === "library_snapshot")
        {
          return { installed: true, totalModels: 1, categories: ["Analog"], groups: [
            { id: "basic", name: "Basic", entries: [{ id: "r", name: "Mixed resistor", kind: "R", category: null }] },
          ] };
        }
        if (command === "symbol_libraries") { return [{ name: "Custom", count: rows.length, revision: rows[0].id }]; }
        if (command === "find_library_parts")
        {
          const start = Number(args.offset);
          return { total: rows.length, rows: rows.slice(start, start+100) };
        }
        if (command === "catalogue_search")
        {
          // The native catalogue returns its last page for an offset beyond the end.
          return { total: 1, limit: 100, offset: 0, entries: [
            { id: 9, name: "Mixed model", category: "Analog", maker: "Lab", kind: "D", pins: ["1","2"], reason: "Preview unavailable." },
          ] };
        }
        return structuredClone(empty);
      },
    } });
  }, emptySnapshot);
  await page.goto("/");
  const panel = page.getByLabel("Component library panel");
  await expect(panel.getByRole("tab")).toHaveText(["Components"]);
  await panel.getByLabel("Find components").fill("mixed");
  await expect(panel.getByText("1–102 of 104")).toBeVisible();
  await expect(panel.getByText("Mixed resistor")).toBeVisible();
  await expect(panel.getByText("Mixed 0", { exact: true })).toBeVisible();
  await panel.getByRole("button", { name: "Mixed model" }).click();
  await expect(panel.getByLabel("Model details")).toBeVisible();
  await panel.getByRole("button", { name: "Next components" }).click();
  await expect(panel.getByText("103–104 of 104")).toBeVisible();
  await expect(panel.getByLabel("Model details")).toHaveCount(0);
  await expect(panel.getByRole("button", { name: "Mixed model" })).toHaveCount(0);
  await expect(panel.getByText("Mixed 101")).toBeVisible();
  await panel.getByLabel("Component group").selectOption({ label: "Analog" });
  await expect(panel.getByText("1–1 of 1")).toBeVisible();
  await expect(panel.getByRole("button", { name: "Mixed model" })).toBeVisible();
  await expect(panel.getByText("Mixed 0", { exact: true })).toHaveCount(0);
});
