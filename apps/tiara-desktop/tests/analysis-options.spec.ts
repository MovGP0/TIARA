import { expect, test } from "@playwright/test";
import type { AdvancedInfo, AnalysisOptionsAction, AnalysisOptionsInfo } from "../src/analysis-options/types";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

test("Analysis Options stages legacy digital timing, thread counts and matrix compilation across acceleration changes", async ({ page }) =>
{
  await mockTauri(page, (document) =>
  {
    let saved: AnalysisOptionsInfo["options"]["performance"] = { acceleration: true, maximumThreads: 0, matrixCompilation: true };
    let savedLegacy = false;
    const info: AnalysisOptionsInfo = {
      session: "options", options: { numericPrecision: 5, performance: { ...saved },
        digital: { glitchControlEnabled: true }, erc: { applyRules: true, warnUnconnectedPins: true, checkUnconnectedWires: true } },
      page: "analogSimulation", pages: [{ value: "analogSimulation", label: "Analog simulation" }],
      integrationMethod: "trapezoidal", integrationMethods: [{ value: "trapezoidal", label: "Trapezoidal" }],
      integrationOrders: [1, 2], integrationOrder: 2, delayModes: [{ value: "default", label: "Default" }], delayMode: "default",
      nonlinearSolvers: [{ value: "newtonRaphson", label: "Newton-Raphson" }], nonlinearSolver: "newtonRaphson",
      glitchControlText: "50%", glitchEditorEnabled: true, glitchToggleEnabled: true,
      nonlinearPwlEnabled: false, accelerationControlsEnabled: true, ercGrid: [], ercColumns: [], ercRows: [],
      threadChoices: [{ value: 0, label: "Max (4)" }, { value: 65535, label: "Dynamic" },
        ...[1, 2, 3, 4].map(value => ({ value, label: String(value) }))],
      helpAvailable: false, error: null, advanced: null, runtimeNotice: "",
    };
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      if (command === "analysis_options_dialog")
      {
        const request = args.action as AnalysisOptionsAction;
        if (request.type === "open")
        {
          info.options.performance = { ...saved };
          info.options.digital.oldDigitalEngine = savedLegacy;
        }
        else if (request.type === "change" && request.session === info.session)
        {
          const message = request.message;
          if (message.type === "accelerationToggled") { info.options.performance.acceleration = message.value; }
          if (message.type === "maximumThreadsChanged") { info.options.performance.maximumThreads = message.value; }
          if (message.type === "matrixCompilationToggled") { info.options.performance.matrixCompilation = message.value; }
          if (message.type === "oldDigitalEngineToggled") { info.options.digital.oldDigitalEngine = message.value; }
        }
        else if (request.type === "accept" || request.type === "cancel")
        {
          if (request.type === "accept")
          {
            saved = { ...info.options.performance };
            savedLegacy = info.options.digital.oldDigitalEngine ?? false;
          }
          return { info: null, committed: request.type === "accept", document: null };
        }
        info.accelerationControlsEnabled = info.options.performance.acceleration;
        return structuredClone({ info, committed: false, document: null });
      }
      if (command === "analysis_status") { return { sources: [], canRepeat: false, helpAvailable: false }; }
      if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
      return structuredClone(document);
    } } });
  }, emptySnapshot);
  await page.goto("/");
  const dialog = page.getByRole("dialog", { name: "Analysis Options" });
  const threads = dialog.getByRole("combobox", { name: "Number of threads" });
  const acceleration = dialog.getByRole("checkbox", { name: "Acceleration" });
  const matrix = dialog.getByRole("checkbox", { name: "Matrix compilation" });
  const legacy = dialog.getByRole("checkbox", { name: "Use legacy digital timing rules" });
  const open = async () =>
  {
    await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
    await page.locator('[data-command-id="AnalOptions"]').click();
    await expect(dialog).toBeVisible();
  };
  await open();
  await expect(threads.locator("option")).toHaveText(["Max (4)", "Dynamic", "1", "2", "3", "4"]);
  await expect(threads).toHaveValue("0");
  await expect(matrix).toBeChecked();
  await expect(matrix).toHaveAccessibleDescription(/TIARA Spice.*External simulators.*digital.*symbolic.*specialized/);
  await expect(legacy).not.toBeChecked();
  await expect(legacy).toHaveAccessibleDescription(/Run Last Simulation.*only in legacy mode.*rejects incompatible devices/);
  if (process.env.TIARA_MATRIX_SCREENSHOTS)
  {
    await dialog.getByRole("group", { name: "Performance" }).screenshot({ path: process.env.TIARA_MATRIX_SCREENSHOTS + "/matrix-compilation.png" });
  }
  await threads.selectOption("3");
  await acceleration.uncheck();
  await expect(threads).toBeDisabled();
  await expect(matrix).toBeDisabled();
  await legacy.check();
  await expect(legacy).toBeChecked();
  await expect(matrix).toBeChecked();
  await expect(threads).toHaveValue("3");
  await acceleration.check();
  await expect(matrix).toBeEnabled();
  await matrix.uncheck();
  await expect(threads).toBeEnabled();
  await expect(threads).toHaveValue("3");
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await open();
  await expect(threads).toHaveValue("0");
  await expect(matrix).toBeChecked();
  await expect(legacy).not.toBeChecked();
  await legacy.check();
  await matrix.uncheck();
  await threads.selectOption({ label: "Dynamic" });
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await open();
  await expect(threads).toHaveValue("65535");
  await expect(matrix).not.toBeChecked();
  await expect(legacy).toBeChecked();
  if (process.env.TIARA_THREAD_SCREENSHOTS)
  {
    await dialog.locator(".analysis-option-groups").screenshot({ path: process.env.TIARA_THREAD_SCREENSHOTS + "/analysis-threads.png" });
  }
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);
});

test("Advanced Options stages AVR folders and lets the HDL manager cancel or return search paths", async ({ page }) =>
{
  await mockTauri(page, (document) =>
  {
    const info: AnalysisOptionsInfo = {
      session: "options", options: { numericPrecision: 5, performance: { acceleration: false },
        digital: { glitchControlEnabled: false }, erc: { applyRules: true, warnUnconnectedPins: true, checkUnconnectedWires: true } },
      page: "analogSimulation", pages: [{ value: "analogSimulation", label: "Analog simulation" }],
      integrationMethod: "trapezoidal", integrationMethods: [{ value: "trapezoidal", label: "Trapezoidal" }],
      integrationOrders: [1, 2], integrationOrder: 2, delayModes: [], delayMode: null, nonlinearSolvers: [],
      nonlinearSolver: null, glitchControlText: "50", glitchEditorEnabled: false, glitchToggleEnabled: false,
      nonlinearPwlEnabled: false, accelerationControlsEnabled: false, ercGrid: [], ercColumns: [], ercRows: [],
      helpAvailable: false, error: null, advanced: null, runtimeNotice: "",
    };
    const staged: AdvancedInfo = {
      session: "advanced", error: null, subdivision: "1", subdivisionEnabled: false, manager: null,
      tools: ["Arduino is not configured.", "Atmel Studio is not configured."],
      options: { rollbackEnabled: false, rollbackSubdivision: 1, librarySearchList: "work", arduinoPath: "", atmelStudioPath: "" },
    };
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      const reply = () => ({ info, committed: false, document: null });
      if (command === "select_atmel_studio_folder")
      {
        if (args.folder === "arduino" && args.session === staged.session)
        {
          staged.options.arduinoPath = "C:\\Arduino";
          staged.tools[0] = "All four AVR tools found.";
        }
        if (args.folder === "library" && args.session === staged.manager?.session && staged.manager)
        {
          staged.manager.paths.push("C:\\Designs\\Logic");
          staged.manager.selected = staged.manager.paths.length - 1;
        }
        return reply();
      }
      if (command === "analysis_options_dialog")
      {
        const request = args.action as AnalysisOptionsAction;
        if (request.type === "advancedOpen") { info.advanced = staged; }
        if (request.type === "manageLibraries")
        {
          staged.manager = { session: "hdl", paths: request.libraries.split(";"), selected: 0, output: [], error: null };
        }
        if (request.type === "library" && staged.manager)
        {
          const action = request.action;
          if (action.type === "rebuild") { staged.manager.output = ["C:\\Designs\\Logic\\counter.vhd: entity counter, architecture rtl of counter"]; }
          if (action.type === "accept" || action.type === "cancel") { staged.manager = null; }
        }
        if (request.type === "advancedCancel") { info.advanced = null; }
        if (request.type === "cancel") { return { info: null, committed: false, document: null }; }
        return reply();
      }
      if (command === "analysis_status") { return { sources: [], canRepeat: false, helpAvailable: false }; }
      if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
      return structuredClone(document);
    } } });
  }, emptySnapshot);
  await page.goto("/");
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.locator('[data-command-id="AnalOptions"]').click();
  const parent = page.getByRole("dialog", { name: "Analysis Options" });
  await parent.getByRole("button", { name: "Advanced…" }).click();
  const child = page.getByRole("dialog", { name: "Advanced Options" });
  await child.getByRole("button", { name: "Select Arduino folder" }).click();
  await expect(child.getByLabel("Arduino folder", { exact: true })).toHaveValue("C:\\Arduino");
  const list = child.getByLabel("Library search list", { exact: true });
  await list.fill("work;ieee");
  const manager = page.getByRole("dialog", { name: "HDL Library Manager" });
  for (const result of ["Cancel", "OK"])
  {
    await child.getByRole("button", { name: "Manage Libraries…" }).click();
    await manager.getByRole("button", { name: "Add folder…" }).click();
    await expect(manager.getByRole("option", { selected: true })).toHaveText("C:\\Designs\\Logic");
    await manager.getByRole("button", { name: "Rebuild index" }).click();
    await expect(manager.getByRole("status")).toContainText("entity counter");
    await manager.getByRole("button", { name: result, exact: true }).click();
    await expect(list).toHaveValue(result === "OK" ? "work;ieee;C:\\Designs\\Logic" : "work;ieee");
  }
  await child.getByRole("button", { name: "Cancel", exact: true }).click();
  await parent.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(parent).toHaveCount(0);
});
