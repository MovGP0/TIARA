import { expect, test, type Locator, type Page } from "@playwright/test";
import { join } from "node:path";
import { emptyAnalysis } from "../src/analysis";
import type { AnalysisOptionsAction, AnalysisOptionsInfo, AnalysisOptionsReply } from "../src/analysis-options/types";
import type { FpgaProjectAction, FpgaProjectInfo } from "../src/fpga-project/types";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

const disabled = "Enable Generate synthesizable code in Analysis Options → Digital Simulation before creating FPGA files.";
const title = "Create VHD & UCF File";
// Match the native digital/adder.tsc export fixture.
const ports = ["Input_A", "Input_B", "Sum", "Carry"].map((name, i) => ({ name, input: i < 2 }));
const locations = ["A1", "B2", "C3", "D4"];
const tools: FpgaProjectInfo["tools"] = [
  { target: "ucf", name: "Xilinx ISE", available: false },
  { target: "xdc", name: "Xilinx Vivado", available: true },
  { target: "qsf", name: "Intel Quartus", available: false },
];

async function capture(subject: Locator, name: string)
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
    runtimeNotice: "ERC settings apply to circuit checks. Transient analyses inherit the integration method and order unless overridden. Other solver, digital timing, diagram and advanced runtime options are stored only.",
  };
}

async function setup(page: Page, enabled = true)
{
  const calls: FpgaProjectAction[] = [];
  const changes: AnalysisOptionsAction[] = [];
  const host = { error: "", cancelled: false, hold: Promise.resolve() };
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
    if (!enabled) { throw new Error(disabled); }
    if (host.error) { throw new Error(host.error); }
    if (action.type === "open") { return { session: "project-" + ++generation, ports, tools }; }
    if (action.session !== "project-" + generation) { throw new Error("Wrong FPGA session"); }
    if (action.type === "cancel" || host.cancelled) { return null; }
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
  const dialog = page.getByRole("dialog", { name: title, exact: true });
  const entity = dialog.getByLabel("Entity name");
  const format = dialog.getByLabel("Constraint format");
  const pin = (index: number) => dialog.getByLabel("Pin for " + ports[index].name);
  const bind = async () =>
  {
    await expect(entity).toBeFocused();
    await entity.fill("HalfAdder");
    for (let i = ports.length - 1; i >= 0; --i) { await pin(i).fill(locations[i]); }
  };
  const save = dialog.getByRole("button", { name: "Save to folder…" });
  const saved = page.getByRole("status", { name: "Saved FPGA files" });
  return { calls, changes, host, open, dialog, entity, format, pin, bind, save, saved };
}

test("only accepted Digital simulation options enable or disable T&M synthesis", async ({ page }) =>
{
  const { open, dialog, changes, calls } = await setup(page, false);
  const options = page.getByRole("dialog", { name: "Analysis Options" });
  const checkbox = options.getByRole("checkbox", { name: "Generate synthesizable code" });
  const change = async (value: boolean, accept: boolean) =>
  {
    await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
    await page.locator('[data-command-id="AnalOptions"]').click();
    await options.getByLabel("Options page").selectOption("digitalSimulation");
    await expect(options.getByLabel("Options page")).toHaveValue("digitalSimulation");
    await expect(checkbox).toBeChecked({ checked: !value });
    await checkbox.click();
    await expect(checkbox).toBeChecked({ checked: value });
    await expect(checkbox).toBeEnabled();
    expect(changes.at(-1)).toEqual({ type: "change", session: "options", message: { type: "synthesisToggled", value } });
    if (accept && value)
    {
      await capture(options, "fpga-options");
      await capture(options.getByRole("group", { name: "Digital simulation" }), "fpga-digital");
    }
    await options.getByRole("button", { name: accept ? "OK" : "Cancel", exact: true }).click();
    await expect(options).toHaveCount(0);
  };
  const rejected = async () =>
  {
    await open();
    await expect(page.getByRole("alert")).toContainText(disabled);
    await expect(dialog).toHaveCount(0);
    await page.getByRole("button", { name: "Dismiss message" }).click();
  };
  await change(true, false);
  await rejected();
  await change(true, true);
  await change(false, false);
  await open();
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(dialog).toHaveCount(0);
  await change(false, true);
  await rejected();
  expect(calls).toEqual([{ type: "open" }, { type: "open" }, { type: "cancel", session: "project-1" }, { type: "open" }]);
});

for (const { target, name, available } of tools)
{
  test("T&M exports the half-adder with ordered pins and reports both " + target.toUpperCase() + " project paths", async ({ page }) =>
  {
    const { open, dialog, format, bind, calls, save, saved } = await setup(page);
    await open(target === "ucf");
    await bind();
    await expect(dialog.getByRole("rowheader")).toHaveText(ports.map(port => port.name));
    await expect(dialog.getByRole("cell", { name: /^(Input|Output)$/ })).toHaveText(["Input", "Input", "Output", "Output"]);
    await expect(format).toHaveValue("ucf");
    await format.selectOption(target);
    await expect(dialog).toContainText(name + (available ? " found." : " not found."));
    await expect(dialog).toContainText("Tools are optional for file creation.");
    await expect(dialog.getByText("HalfAdder.vhd", { exact: true })).toBeVisible();
    await expect(dialog.getByText("HalfAdder." + target, { exact: true })).toBeVisible();
    if (target === "ucf") { await save.focus(); await capture(dialog, "fpga-project"); }
    await save.click();
    await expect(dialog).toHaveCount(0);
    expect(calls).toEqual([{ type: "open" }, { type: "save", session: "project-1", entity: "HalfAdder", locations, target }]);
    await expect(saved).toContainText("C:\\Example designs\\Board A\\HalfAdder.vhd");
    await expect(saved).toContainText("C:\\Example designs\\Board A\\HalfAdder." + target);
    await saved.getByRole("button", { name: "Dismiss FPGA files" }).click();
    await expect(saved).toHaveCount(0);
  });
}

test("unsupported HDL and stale session errors surface without presenting success or retaining the old session", async ({ page }) =>
{
  const { open, host, dialog, entity, bind, calls, save, saved } = await setup(page);
  host.error = "Sequential devices are unsupported for FPGA synthesis.";
  await open();
  await expect(page.getByRole("alert")).toContainText(host.error);
  await expect(dialog).toHaveCount(0);
  await page.getByRole("button", { name: "Dismiss message" }).click();
  host.error = "";
  await open();
  await bind();
  host.error = "The schematic or FPGA session changed. Close and reopen Create VHD & UCF File.";
  await save.click();
  await expect(dialog.getByRole("alert")).toContainText(host.error);
  await expect(saved).toHaveCount(0);
  host.error = "";
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  expect(calls.at(-1)).toEqual({ type: "cancel", session: "project-1" });
  await open();
  await expect(entity).toBeFocused();
  await dialog.getByRole("button", { name: "Close " + title }).click();
  await expect(dialog).toHaveCount(0);
  expect(calls.at(-1)).toEqual({ type: "cancel", session: "project-2" });
});

test("missing pins and existing output files leave the same project open for correction", async ({ page }) =>
{
  const { open, bind, entity, pin, dialog, host, calls, save, saved } = await setup(page);
  await open();
  await bind();
  await pin(0).clear();
  host.error = 'Invalid FPGA package pin location "".';
  await save.click();
  await expect(dialog.getByRole("alert")).toContainText(host.error);
  expect(calls.at(-1)).toMatchObject({ locations: ["", "B2", "C3", "D4"] });
  await pin(0).fill("A1");
  host.error = "C:\\Example designs\\Board A\\HalfAdder.ucf already exists. Choose a new entity or folder.";
  await save.click();
  await expect(dialog.getByRole("alert")).toContainText(host.error);
  await expect(saved).toHaveCount(0);
  host.error = "";
  await entity.fill("HalfAdder2");
  await entity.press("Enter");
  await expect(saved).toContainText("HalfAdder2.ucf");
  expect(calls.at(-1)).toEqual({ type: "save", session: "project-1", entity: "HalfAdder2", locations, target: "ucf" });
});

test("pin errors and cancelled folder picker retain edits, pending export blocks duplicate requests", async ({ page }) =>
{
  const { open, host, dialog, entity, format, pin, bind, calls, save, saved } = await setup(page);
  await open();
  await page.setViewportSize({ width: 320, height: 600 });
  await bind();
  await format.selectOption("qsf");
  await pin(3).fill("a1");
  host.error = "Duplicate FPGA package pin PIN_A1.";
  await save.click();
  await expect(dialog.getByRole("alert")).toContainText(host.error);
  await expect(pin(3)).toHaveValue("a1");
  expect(calls.at(-1)).toMatchObject({ locations: ["A1", "B2", "C3", "a1"] });
  await pin(3).fill("D4");
  host.error = "";
  host.cancelled = true;
  await save.click();
  await expect(save).toBeEnabled();
  await expect(dialog.getByRole("alert")).toHaveCount(0);
  await expect(saved).toHaveCount(0);
  await expect(entity).toHaveValue("HalfAdder");
  await expect(format).toHaveValue("qsf");
  for (const [i, location] of locations.entries()) { await expect(pin(i)).toHaveValue(location); }
  expect(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
  host.cancelled = false;
  let release!: () => void;
  host.hold = new Promise(resolve => { release = resolve; });
  await save.click();
  await expect(dialog.getByRole("button", { name: "Cancel" })).toBeDisabled();
  await page.keyboard.press("Enter");
  await page.keyboard.press("Escape");
  await expect(dialog).toBeVisible();
  release();
  await expect(saved).toBeVisible();
  const request = { type: "save", session: "project-1", entity: "HalfAdder", locations, target: "qsf" };
  expect(calls.slice(2)).toEqual([request, request]);
});
