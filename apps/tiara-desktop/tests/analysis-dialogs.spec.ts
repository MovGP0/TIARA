import { expect, test } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import type { SteadyStateAction, SteadyStateDraft } from "../src/steady-state-analysis/types";
import { emptySnapshot } from "../src/types";

test.beforeEach(async ({ page }) =>
{
  await mockTauri(page, (empty) =>
  {
    let result: unknown = null;
    let canRepeat = false;
    const calls: { command: string; args: unknown }[] = [];
    const state = { ...empty, parts: [{ id: 1, kind: "V", label: "V1", value: "10", at: { x: 12, y: 12 }, rotation: "None", mirrored: false, hidden: false, locked: false,
      pins: [{ name: "1", offset: { x: 0, y: -3 } }, { name: "2", offset: { x: 0, y: 3 } }] }] };
    Object.assign(window, { isTauri: true, __calls: calls, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      calls.push({ command, args });
      if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
      if (command === "analysis_status") { return { sources: ["I1", "V1"], canRepeat, result, helpAvailable: true }; }
      if (command === "steady_state_dialog")
      {
        const action = args.action as SteadyStateAction;
        if (action.type === "cancel") { return { info: null, request: null }; }
        const main: SteadyStateDraft = "main" in action ? action.main : {
          values: ["0", "0", "0", "0"], transientControl: "calculateOperatingPoint", drawExcitation: false,
          integrationMethod: "trapezoidal", integrationOrder: 2, method: "transient",
        };
        const mainFields = ["Start display", "Max searching time", "Final checking time", "Final accuracy"]
          .map((caption, i) => ({ caption, unit: i === 3 ? "%" : "s" }));
        return { info: { session: "steady", main, mainFields, options: null, error: null },
          request: action.type === "accept" ? main : null };
      }
      if (command === "analysis_run")
      {
        const request = args.request as { type: string; settings?: { main?: { points: string }; useSwitchModel?: boolean; maxStep?: string } };
        if (request.type === "steadyState")
        {
          const method = (args.request as { settings: SteadyStateDraft }).settings.method;
          if (method === "transient")
          {
            canRepeat = true;
            result = { id: "steady-trace", title: "Steady State Analysis", domain: "time",
              engine: "Built-in solver", summary: "1 curve over 3 points",
              table: { columns: ["time", "V(out)"], rows: [[0, 0], [0.002, 10 * (1 - Math.exp(-20))], [0.005, 10]] } };
            return result;
          }
          throw new Error(`Unavailable steady-state method: ${method}`);
        }
        if (request.settings?.main?.points === "1") { throw new Error("Main sweep Number of points must be an integer between 2 and 100000"); }
        if (request.settings?.maxStep === "0") { throw new Error("Maximum time step must be positive."); }
        if (request.settings?.useSwitchModel) { throw new Error("Use switch model requires a placed SPICE macro with a binary TR_Mode parameter."); }
        canRepeat = true;
        const prepared = { title: request.type === "transient" ? "Transient Analysis" : "DC Transfer Characteristic", engine: "Built-in solver", summary: "2 curves over 2 points",
          table: { columns: ["V1", "V(out) [I1=0.001]", "V(out) [I1=0.01]"], rows: [[0, 0.5, 5], [2, 1.5, 6]] } };
        prepared.table.rows = (window as unknown as { __rows?: number[][] }).__rows ?? prepared.table.rows;
        const columns = (window as unknown as { __transientColumns?: string[] }).__transientColumns;
        if (columns) { Object.assign(prepared, { id: "time-traces", domain: "time" }); prepared.table.columns = columns; }
        if ((window as unknown as { __delayAnalysis?: boolean }).__delayAnalysis)
        {
          await new Promise((resolve) => Object.assign(window, { __finishAnalysis: resolve }));
        }
        result = prepared; return prepared;
      }
      if (command === "help_contents") { return; }
      return structuredClone(state);
    } } });
  }, emptySnapshot);
  await page.goto("/");
});

async function openDc(page: import("@playwright/test").Page)
{
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.locator('[data-command-id="DCAnalysis"]').hover();
  await page.locator('[data-command-id="DCTransferCharacteristic"]').click();
  await expect(page.getByRole("dialog", { name: "DC Transfer Characteristic" })).toBeVisible();
}

async function openTransient(page: import("@playwright/test").Page)
{
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.locator('[data-command-id="Transient"]').click();
  await expect(page.getByRole("dialog", { name: "Transient Analysis" })).toBeVisible();
}

test("DC dialog preserves all fields, nested settings and exact native request, then publishes curves and table", async ({ page }) =>
{
  await openDc(page);
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByLabel("Start value", { exact: true })).toHaveValue("0");
  await expect(dialog.getByLabel("End value", { exact: true })).toHaveValue("5");
  await expect(dialog.getByLabel("Number of points")).toHaveValue("100");
  await expect(dialog.getByLabel("Enable hysteresis run")).not.toBeChecked();
  await expect(dialog.getByLabel("Enable fine DC")).not.toBeChecked();
  await expect(dialog.getByLabel("Input", { exact: true })).toHaveValue("I1");
  await expect(dialog.getByText("A", { exact: true })).toHaveCount(2);
  await dialog.getByLabel("Input", { exact: true }).selectOption("V1");
  await expect(dialog.getByText("V", { exact: true })).toHaveCount(2);
  await dialog.getByLabel("Number of points").fill("3");
  await dialog.getByRole("tab", { name: "Nested sweep" }).click();
  await dialog.getByLabel("Input", { exact: true }).selectOption("I1");
  await expect(dialog.getByText("A", { exact: true })).toHaveCount(2);
  await dialog.getByLabel("Start value", { exact: true }).fill("1m");
  await dialog.getByLabel("End value", { exact: true }).fill("10m");
  await dialog.getByLabel("Number of points").fill("2");
  await dialog.getByLabel("Logarithmic", { exact: true }).check();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByRole("img", { name: "Analysis curves" })).toBeVisible();
  const curve = await page.getByRole("img", { name: "Analysis curves" }).locator("polyline").first().getAttribute("points");
  const points = curve!.split(" ").map((point) => point.split(",").map(Number));
  expect(points[0][0]).toBeCloseTo(58); expect(points[0][1]).toBeCloseTo(154);
  expect(points[1][0]).toBeCloseTo(838); expect(points[1][1]).toBeCloseTo(154 - (1.5 - 0.5) / (6 - 0.5) * 132);
  await page.getByRole("tab", { name: "Table", exact: true }).click();
  await expect(page.getByRole("table", { name: "Analysis values" })).toContainText("V(out) [I1=0.01]");
  const calls = await page.evaluate(() => (window as unknown as { __calls: unknown[] }).__calls);
  expect(calls).toContainEqual({ command: "analysis_run", args: { runId: expect.any(String), request: { type: "dcTransfer", settings: {
    main: { start: "0", end: "5", points: "3", input: "V1", sweepType: "linear" },
    nested: { start: "1m", end: "10m", points: "2", input: "I1", sweepType: "logarithmic" }, hysteresis: false, fineDc: false,
  } } } });
  await openDc(page);
  await expect(dialog.getByRole("tab", { name: "Nested sweep" })).toHaveAttribute("aria-selected", "true");
  await dialog.getByLabel("Start value", { exact: true }).fill("changed");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await openDc(page);
  await expect(dialog.getByLabel("Start value", { exact: true })).toHaveValue("1m");
  await dialog.getByRole("tab", { name: "Main sweep" }).click();
  await dialog.getByLabel("Number of points").fill("1");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog.getByRole("alert")).toContainText("Number of points");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(page.getByRole("table", { name: "Analysis values" })).toContainText("V(out) [I1=0.01]");
});

test("modal focus and errors remain local and Escape restores the menu focus", async ({ page }) =>
{
  await openDc(page);
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByLabel("Start value", { exact: true })).toBeFocused();
  await dialog.getByRole("button", { name: "OK", exact: true }).focus();
  await page.keyboard.press("Tab");
  expect(await dialog.evaluate((node) => node.contains(document.activeElement))).toBe(true);
  await dialog.getByLabel("Number of points").fill("1");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog.getByRole("alert")).toContainText("Number of points");
  await page.keyboard.press("Control+n"); await page.keyboard.press("Alt+f");
  await expect(page.getByRole("menu")).toHaveCount(0);
  await dialog.getByRole("button", { name: "Help", exact: true }).click();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(page.getByRole("menuitem", { name: "Analysis", exact: true })).toBeFocused();
  const calls = await page.evaluate(() => (window as unknown as { __calls: { command: string }[] }).__calls);
  expect(calls.some((call) => call.command === "new_document")).toBe(false);
  expect(calls.some((call) => call.command === "help_contents")).toBe(true);
});

test("transient accepts saved initial conditions after an invalid switch model request", async ({ page }) =>
{
  await openTransient(page);
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByLabel("End display [s]", { exact: true })).toHaveValue("1u");
  await expect(dialog.getByLabel("Draw excitation")).toBeChecked();
  await dialog.getByLabel("Draw excitation").uncheck();
  await expect(dialog.getByLabel("Use switch model")).not.toBeChecked();
  await dialog.getByLabel("Use switch model").check();
  await dialog.getByLabel("Use initial conditions", { exact: true }).check();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog.getByRole("alert")).toContainText("Use switch model");
  await dialog.getByLabel("Use switch model").uncheck();
  await dialog.getByLabel("End display [s]", { exact: true }).fill("2m");
  await expect(dialog.getByLabel("Integration method")).toHaveValue("default");
  await dialog.getByLabel("Integration method").selectOption("gear");
  await dialog.getByLabel("Integration order").selectOption("1");
  await dialog.getByLabel("End display [s]", { exact: true }).press("Enter");
  await expect(dialog).toHaveCount(0);
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.locator('[data-command-id="RunLastSimulation"]').click();
  const calls = await page.evaluate(() => (window as unknown as { __calls: unknown[] }).__calls);
  expect(calls).toContainEqual({ command: "analysis_run", args: { request: { type: "transient", settings: { startDisplay: "0", endDisplay: "2m", startingPoint: "useInitialConditions", drawExcitation: false, useSwitchModel: false, integration: { method: "gear", order: 1 } } } } });
  expect(calls).toContainEqual({ command: "analysis_run", args: { runId: expect.any(String), request: { type: "repeat" } } });
});

test("transient keeps a corrected maximum step and allows clearing it to automatic", async ({ page }) =>
{
  await openTransient(page);
  const dialog = page.getByRole("dialog");
  const limit = dialog.getByLabel("Maximum time step [s]");
  await expect(limit).toHaveAttribute("placeholder", "Automatic");
  await dialog.getByLabel("End display [s]").fill("50n");
  await limit.fill("0");
  await limit.press("Enter");
  await expect(dialog.getByRole("alert")).toContainText("Maximum time step must be positive");
  await limit.fill("5p");
  await expect(dialog.getByRole("alert")).toHaveCount(0);
  await dialog.getByLabel("Integration method").selectOption("trapezoidal");
  await limit.press("Enter");
  await expect(dialog).toHaveCount(0);
  await openTransient(page);
  await expect(limit).toHaveValue("5p");
  await limit.clear();
  await limit.press("Enter");
  await expect(dialog).toHaveCount(0);
  const requests = await page.evaluate(() => (window as unknown as { __calls: { command: string; args: { request: { settings: { maxStep?: string } } } }[] }).__calls
    .filter((call) => call.command === "analysis_run").map((call) => call.args.request.settings));
  expect(requests[1]).toMatchObject({ maxStep: "5p", endDisplay: "50n", integration: { method: "trapezoidal", order: 2 } });
  expect(requests[2]).toMatchObject({ endDisplay: "50n" });
  expect(requests[2].maxStep).toBeUndefined();
});

test("a busy analysis blocks duplicate submit and Escape until the native job completes", async ({ page }) =>
{
  await openTransient(page);
  await page.evaluate(() => Object.assign(window, { __delayAnalysis: true }));
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog.getByRole("button", { name: "Running…" })).toBeDisabled();
  await page.keyboard.press("Escape"); await page.keyboard.press("Enter");
  await expect(dialog).toBeVisible();
  await page.evaluate(() => (window as unknown as { __finishAnalysis: () => void }).__finishAnalysis());
  await expect(dialog).toHaveCount(0);
  const calls = await page.evaluate(() => (window as unknown as { __calls: { command: string }[] }).__calls);
  expect(calls.filter((call) => call.command === "analysis_run")).toHaveLength(1);
});

test("time plots use SI scales for visible signals and keep the original table in base units", async ({ page }) =>
{
  await page.evaluate(() =>
  {
    Object.assign(window, {
      __transientColumns: ["time", "I(V1)", "I(V4)", "V(pin)"],
      __rows: [[0, 0, 0, 1.65], [25e-9, 0.03, -0.0208, -0.61], [50e-9, 0, 0, 1.65]],
    });
  });
  await openTransient(page);
  await page.getByRole("dialog").getByRole("button", { name: "OK", exact: true }).click();
  const plot = page.getByRole("img", { name: "Analysis curves" });
  await expect(plot.locator('[data-axis-title="x"]')).toHaveText("Time [ns]");
  await expect(plot.locator('[data-axis-tick="x"]')).toHaveText(["0", "10", "20", "30", "40", "50"]);
  await expect(plot.locator('[data-axis-title="y"]')).toHaveText("Value");
  await page.getByRole("checkbox", { name: "V(pin)" }).uncheck();
  await expect(plot.locator('[data-axis-title="y"]')).toHaveText("Current [mA]");
  await expect(plot.locator('[data-axis-tick="y"]').first()).toHaveText("-20.8");
  await expect(plot.locator('[data-axis-tick="y"]').last()).toHaveText("30");
  await page.getByRole("checkbox", { name: "V(pin)" }).check();
  for (const name of ["I(V1)", "I(V4)"]) { await page.getByRole("checkbox", { name }).uncheck(); }
  await expect(plot.locator('[data-axis-title="y"]')).toHaveText("Voltage [V]");
  await page.getByRole("tab", { name: "Table", exact: true }).click();
  for (const value of ["2.5e-8", "-0.0208"]) { await expect(page.locator('td[title="' + value + '"]')).toHaveCount(1); }
});

test("large result curves retain extrema and the table exposes every page", async ({ page }) =>
{
  await openTransient(page);
  await page.evaluate(() => Object.assign(window, { __rows: Array.from({ length: 2500 }, (_, index) => [index, index === 1243 ? 1000 : 0, 0]) }));
  await page.getByRole("dialog").getByRole("button", { name: "OK", exact: true }).click();
  const curve = page.getByRole("img", { name: "Analysis curves" }).locator("polyline").first();
  const points = (await curve.getAttribute("points"))!.split(" ").map((point) => point.split(",").map(Number));
  expect(points.length).toBeLessThanOrEqual(2000);
  expect(Math.min(...points.map((point) => point[1]))).toBeCloseTo(22);
  await page.getByRole("tab", { name: "Table", exact: true }).click();
  await expect(page.getByRole("table").getByRole("row")).toHaveCount(101);
  await page.getByRole("button", { name: "Next analysis rows" }).click();
  await expect(page.getByText("Rows 101–200 of 2500", { exact: true })).toBeVisible();
  await expect(page.getByRole("table").locator('td[title="100"]')).toHaveCount(1);
});

test("reference Ctrl Alt analysis shortcuts open the same dialogs without placing components", async ({ page }) =>
{
  await page.locator(".schematic").focus();
  await page.keyboard.press("F5");
  await page.keyboard.press("Control+Alt+d");
  await page.keyboard.press("Control+Alt+r");
  await expect(page.getByRole("dialog", { name: "DC Transfer Characteristic" })).toBeVisible();
  await page.keyboard.press("Escape");
  await page.locator(".schematic").focus();
  await page.keyboard.press("Control+Alt+t");
  await expect(page.getByRole("dialog", { name: "Transient Analysis" })).toBeVisible();
  await page.getByRole("dialog").getByRole("button", { name: "OK", exact: true }).click();
  await page.locator(".schematic").focus();
  await page.keyboard.press("Control+Alt+l");
  const calls = await page.evaluate(() => (window as unknown as { __calls: { command: string; args: { request?: { type: string } } }[] }).__calls);
  expect(calls.filter((call) => call.command === "edit")).toHaveLength(0);
  expect(calls.filter((call) => call.command === "analysis_run").map((call) => call.args.request?.type)).toEqual(["operatingPoint", "transient", "repeat"]);
});

test("Steady State retains the chosen method and edits when a solver is unavailable", async ({ page }) =>
{
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.locator('[data-command-id="SteadyStateSolver"]').click();
  const dialog = page.getByRole("dialog", { name: "Steady State Analysis" });
  await dialog.getByLabel("Max searching time [s]").fill("2m");
  await dialog.getByLabel("Final checking time [s]").fill("5m");
  await dialog.getByLabel("Final accuracy [%]").fill("0.5");
  await dialog.getByLabel("Gear").check();
  await dialog.getByLabel("Integration order").selectOption("4");
  for (const [label, method] of [["Finite-difference Jacobian", "finiteDifferenceJacobian"], ["Broyden update Jacobian", "broydenUpdateJacobian"]])
  {
    await dialog.getByRole("radio", { name: label, exact: true }).check();
    await dialog.getByRole("button", { name: "OK", exact: true }).click();
    await expect(dialog).toContainText(`Unavailable steady-state method: ${method}`);
    await expect(dialog.getByLabel("Final checking time [s]")).toHaveValue("5m");
    await expect(dialog.getByLabel("Integration order")).toHaveValue("4");
  }
  await dialog.getByRole("radio", { name: "Transient", exact: true }).check();
  await dialog.getByRole("radio", { name: "Zero initial values" }).check();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByRole("img", { name: "Analysis curves" })).toBeVisible();
  await page.getByRole("tab", { name: "Table", exact: true }).click();
  await expect(page.getByRole("table", { name: "Analysis values" })).toContainText("V(out)");
  const calls = await page.evaluate(() => (window as unknown as { __calls: unknown[] }).__calls);
  expect(calls).toContainEqual({ command: "analysis_run", args: { request: { type: "steadyState", settings: {
    values: ["0", "2m", "5m", "0.5"], method: "transient", transientControl: "zeroInitialValues",
    drawExcitation: false, integrationMethod: "gear", integrationOrder: 4,
  } } } });
});
