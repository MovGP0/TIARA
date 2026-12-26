import { expect, test } from "@playwright/test";
import type { AdvancedInfo, AnalysisOptionsAction, AnalysisOptionsInfo } from "../src/analysis-options/types";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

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
