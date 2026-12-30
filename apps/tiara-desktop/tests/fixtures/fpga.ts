import { expect, type Locator, type Page } from "@playwright/test";
import { join } from "node:path";
import { emptyAnalysis } from "../../src/analysis";
import type { AnalysisOptionsAction, AnalysisOptionsInfo, AnalysisOptionsReply } from "../../src/analysis-options/types";
import type { FpgaCommand, FpgaProjectAction, FpgaProjectFiles, FpgaProjectInfo } from "../../src/fpga-project/types";
import { emptySnapshot } from "../../src/types";
import { mockTauri } from "./tauri";

export const disabled = "Enable Generate synthesizable code in Analysis Options → Digital Simulation before creating FPGA files.";
export const stale = "The schematic or FPGA session changed. Close and reopen the FPGA export dialog.";
export const title = "Create VHD & UCF File";
// Match the native digital/adder.tsc export fixture.
export const ports = ["Input_A", "Input_B", "Sum", "Carry"].map((name, i) => ({ name, input: i < 2 }));
export const locations = ["A1", "B2", "C3", "D4"];
export const tools: FpgaProjectInfo["tools"] = [
  { target: "ucf", name: "Xilinx ISE", available: false },
  { target: "xdc", name: "Xilinx Vivado", available: true },
  { target: "qsf", name: "Intel Quartus", available: false },
];

export async function capture(subject: Locator, name: string)
{
  const directory = process.env.TIARA_FPGA_SCREENSHOTS;
  if (directory) { await subject.screenshot({ path: join(directory, name + ".png") }); }
}

function options(generateSynthesizableCode: boolean): AnalysisOptionsInfo
{
  return {
    session: "options", options: { numericPrecision: 5, performance: { acceleration: true },
      digital: { glitchControlEnabled: true, generateSynthesizableCode },
      erc: { applyRules: true, warnUnconnectedPins: true, checkUnconnectedWires: true } },
    page: "analogSimulation", pages: [{ value: "analogSimulation", label: "Analog simulation" },
      { value: "digitalSimulation", label: "Digital simulation" }],
    integrationMethod: "trapezoidal", integrationMethods: [{ value: "trapezoidal", label: "Trapezoidal" }],
    integrationOrders: [1, 2], integrationOrder: 2, delayModes: [{ value: "default", label: "Default" }], delayMode: "default",
    nonlinearSolvers: [{ value: "newtonRaphson", label: "Newton-Raphson" }], nonlinearSolver: "newtonRaphson",
    glitchControlText: "50%", glitchEditorEnabled: true, glitchToggleEnabled: true,
    nonlinearPwlEnabled: false, accelerationControlsEnabled: true,
    ercRows: ["I", "O", "BIDI", "PWR", "PAS", "3S", "OC", "OE", "uc"],
    ercColumns: ["In (I)", "Out (O)", "Bidirectional (BIDI)", "Power (PWR)", "Passive (PAS)", "3-State (3S)",
      "Open Collector (OC)", "Open Emitter (OE)", "Unconnected (uc)"],
    ercGrid: ["", " E", " WW", " EW", "", " E E", " E E", " E E  WW", "W"].map(row => [...row.padEnd(9)]),
    helpAvailable: false, error: null, advanced: null,
    runtimeNotice: "ERC settings apply to circuit checks. Transient analyses inherit the integration method and order unless overridden. Delay mode, glitch control and other solver, diagram and advanced runtime options are stored only.",
  };
}

export async function setup(page: Page, enabled = true, vendor?: string)
{
  const calls: FpgaProjectAction[] = [];
  const changes: AnalysisOptionsAction[] = [];
  const host = { error: "", cancelled: false, hold: Promise.resolve(),
    files: undefined as FpgaProjectFiles | undefined, foreign: undefined as FpgaCommand | undefined };
  let owner: FpgaCommand | undefined;
  let info = options(enabled);
  let generation = 0;
  await page.exposeFunction("optionsDialog", (action: AnalysisOptionsAction): AnalysisOptionsReply =>
  {
    changes.push(action);
    if (action.type === "open") { info = options(enabled); }
    else if (action.session !== info.session) { throw new Error("Wrong options session"); }
    else if (action.type === "change")
    {
      const { message } = action;
      if (message.type === "pageChanged") { info.page = message.value; }
      if (message.type === "synthesisToggled") { info.options.digital.generateSynthesizableCode = message.value; }
    }
    else if (action.type === "accept" || action.type === "cancel")
    {
      if (action.type === "accept") { enabled = !!info.options.digital.generateSynthesizableCode; }
      return { info: null, committed: action.type === "accept", document: null };
    }
    return { info, committed: false, document: null };
  });
  await page.exposeFunction("project", async (action: FpgaProjectAction) =>
  {
    calls.push(action);
    await host.hold;
    if (host.error) { throw new Error(host.error); }
    if (action.type === "open")
    {
      if (!action.command && !enabled) { throw new Error(disabled); }
      owner = host.foreign ?? action.command;
      return { session: "project-" + ++generation, ports, tools, command: owner };
    }
    if (action.session !== "project-" + generation) { throw new Error("Wrong FPGA session"); }
    if (action.type === "cancel" || host.cancelled) { return null; }
    if (owner && host.files) { return host.files; }
    const base = "C:\\Example designs\\Board A\\" + action.entity;
    return { vhdl: base + ".vhd", constraints: base + "." + action.target };
  });
  await mockTauri(page, ({ analysis, document }) =>
  {
    const bridge = window as unknown as {
      project: (action: unknown) => Promise<unknown>;
      optionsDialog: (action: unknown) => Promise<unknown>;
    };
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      switch (command)
      {
        case "fpga_project": return bridge.project(args.action);
        case "analysis_options_dialog": return bridge.optionsDialog(args.action);
        case "analysis_status": return analysis;
        case "interactive_status": return { owner: document.interactiveOwner, epoch: "1", mode: "dc", running: false, busy: false, analysis };
        case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
        default: return structuredClone(document);
      }
    } } });
  }, { analysis: emptyAnalysis, document: { ...emptySnapshot, documentId: "1", name: "adder.tsc",
    interactiveOwner: "1:[]", format: "tsc", documents: [{ name: "adder.tsc", id: "1", modified: false }] } });
  await page.goto("/");
  const menu = page.getByRole("menu", { name: "T&M", exact: true });
  const command = menu.getByRole("menuitem", { name: title + "…", exact: true });
  const open = async (screenshot = false) =>
  {
    await page.locator('[data-command-id="mnTM"]').click();
    await expect(command).toHaveAttribute("data-command-id", "draft-fpga-project");
    if (screenshot) { await command.hover(); await capture(menu, "fpga-menu"); }
    await command.click();
  };
  const dialog = page.getByRole("dialog", { name: vendor ? "Export to " + vendor : title, exact: true });
  const entity = dialog.getByLabel("Entity name");
  const format = dialog.getByLabel("Constraint format");
  const pin = (index: number) => dialog.getByLabel("Pin for " + ports[index].name);
  const bind = async () =>
  {
    await expect(entity).toBeFocused();
    await entity.fill("HalfAdder");
    for (let i = ports.length - 1; i >= 0; --i) { await pin(i).fill(locations[i]); }
  };
  const save = dialog.getByRole("button", { name: vendor ? "Save files…" : "Save to folder…" });
  const saved = page.getByRole("status", { name: "Saved FPGA files" });
  return { calls, changes, host, open, dialog, entity, format, pin, bind, save, saved };
}
