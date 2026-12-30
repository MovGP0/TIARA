import { test, expect, type Page, type Locator } from "@playwright/test";
import { join } from "node:path";
import { emptySnapshot } from "../src/types";
import type { AnalysisRun, AnalysisStatus } from "../src/analysis";
import type { InterpreterSymbol } from "../src/bridge";
import type { DrawingPreferencesAction, DrawingPreferencesInfo } from "../src/drawing-preferences/types";
import { mockTauri } from "./fixtures/tauri";

const divider = "Vin := 12;\nR1 := 1k;\nR2 := 2k;\nVout := Vin*R2/(R1+R2);\nVout =";
const draw = "R := 1k; C := 2n;\nDraw(1-exp(-t/(R*C)), Rise);\nDraw(exp(-t/(R*C)), Decay)";
const bode = "R := 1k; C := 1u;\nDraw(1/(1+s*R*C), LowPass)";
const impedance = `R := 100; L := 1m;
Function Z(u);
Begin
  Z := u*L + Replus(R, R+u*L);
End;
Draw(Z(s), Impedance);
Draw(Re(Z(s)), Resistance);
Draw(Im(Z(s)), Reactance)`;
const power = "t := 0.25m;\nP := Sqr(TR_result1(t))/R;\nP =";

const examples = [
  [
    "system",
    "Vin := 12;\nSys A, B\n  2*A - B = Vin\n  2*B - A = 0\nEnd;\nA =\nB =",
    "A = [8]\nB = [4]"
  ],
  [
    "calculus",
    "Slope := D(Sqr(2));\nArea := Integ(x^2, 0, 3, x);\nRound(Slope) =\nRound(Area) =",
    "Round(Slope) = [4]\nRound(Area) = [9]"
  ],
  [
    "phasor",
    "R := 1k; C := 1u;\nf := 1/(2*pi*R*C);\nH := 1/(1+j*2*pi*f*R*C);\nRound(1000*Abs(H)) =\nRound(RadToDeg(Arc(H))) =",
    "Round(1000*Abs(H)) = [707]\nRound(RadToDeg(Arc(H))) = [-45]"
  ]
] as const;

interface Session
{
  runs: { source: string; evaluate: boolean }[];
  saves: { source: string; saveAs: boolean }[];
  resets: number;
  helps: number;
  stops: number;
  dirty: boolean;
  clipboard: string;
  holdOpen: boolean;
  finishOpen?: () => void;
  finishRun?: () => void;
  symbols: InterpreterSymbol[];
  holdSymbols?: boolean;
  finishSymbols?: () => void;
  symbolFailure?: string;
}
type Browser = Window & typeof globalThis & { interpreterFixture: Session };

async function capture(window: Locator, name: string)
{
  const path = process.env.TIARA_TEXT_SCREENSHOTS;
  if (path) { await window.screenshot({ path: join(path, name + ".png") }); }
}

async function setup(page: Page, shortcut = false)
{
  await mockTauri(page, ({ snapshot, divider, draw, power, examples, bode, impedance }) =>
  {
    const analysis: AnalysisStatus = { sources: [], result: null, canRepeat: false, helpAvailable: true, pages: [] };
    const stored = new Map<string, AnalysisRun>();
    const drawing: DrawingPreferencesInfo = {
      session: "interpreter-drawing", limitsEnabled: true,
      choices: [{ value: "linearLinear", label: "Lin-Lin" }, { value: "logarithmicLinear", label: "Log-Lin" },
        { value: "bode", label: "Bode" }, { value: "amplitudeAndPhase", label: "Amplitude & Phase" }, { value: "fourier", label: "Fourier" }],
      controls: { drawingType: "linearLinear", parameterUnit: "s", resultUnit: "V", parameterName: "t", resultName: "Out",
        leftLimit: "0", rightLimit: "0.00002", subdivisions: "100" },
    };
    const session: Session = { runs: [], saves: [], resets: 0, helps: 0, stops: 0, dirty: false, clipboard: "", holdOpen: false,
      symbols: [
        { name: "R", value: 250, origin: "Component value" },
        { name: "VGA", value: 4, origin: "Amplitude" },
        { name: "VGw", value: 6283.185307179586, origin: "Angular frequency (rad/s)" },
        { name: "TR_result1", parameter: "t", origin: "Transient · Output voltage [V]" },
      ] };
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: {
      readText: async () => session.clipboard,
      writeText: async (text: string) => { session.clipboard = text; },
    } });
    Object.assign(window, { isTauri: true, interpreterFixture: session, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { source: string; evaluate: boolean; saveAs: boolean; dirty: boolean;
        draft?: { body: string }; session: string; action: DrawingPreferencesAction | { type: "activate"; id: string } }) =>
      {
        switch (command)
        {
          case "snapshot": return snapshot;
          case "new_document":
            session.symbols = [];
            return { ...snapshot, name: "New circuit", documentId: "blank" };
          case "interpreter_symbols": {
            if (session.symbolFailure) { throw new Error(session.symbolFailure); }
            const symbols = structuredClone(session.symbols);
            if (session.holdSymbols)
            {
              session.holdSymbols = false;
              await new Promise<void>(resolve => { session.finishSymbols = resolve; });
            }
            return symbols;
          }
          case "analysis_status": return structuredClone(analysis);
          case "change_result_page": {
            if (args.action.type !== "activate") { throw new Error("Expected page activation."); }
            const result = stored.get(args.action.id);
            if (!result) { throw new Error("Missing Interpreter page."); }
            analysis.result = result;
            return structuredClone(analysis);
          }
          case "result_defaults": return { curveWidth: 0, vectorStyle: 0 };
          case "interactive_status": return { owner: snapshot.interactiveOwner, epoch: "1", mode: "dc",
            page: null, running: false, busy: false, session: null, notice: null, analysis: structuredClone(analysis) };
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          case "open_interpreter":
            if (session.holdOpen) { await new Promise<void>(resolve => { session.finishOpen = resolve; }); }
            return { source: divider.replaceAll("\n", "\r\n"), path: "D:\\Examples\\Divider.ipr" };
          case "new_interpreter": session.resets++; return;
          case "interpreter_dirty": session.dirty = args.dirty; return;
          case "save_interpreter":
            session.saves.push({ source: args.source, saveAs: args.saveAs });
            if (args.source === "Cancel") { return null; }
            if (args.source === "Stale" && !args.saveAs) { throw new Error("The program changed on disk. Use Save As to keep your edits."); }
            return args.saveAs ? "D:\\Examples\\Updated.ipr" : "D:\\Examples\\Divider.ipr";
          case "help_interpreter": session.helps++; return;
          case "open_interpreter_drawing": return structuredClone(drawing);
          case "change_interpreter_drawing":
            if (args.session !== drawing.session) { throw new Error("Wrong drawing owner."); }
            if (args.action.type === "mode")
            {
              const drawingType = args.action.value;
              const controls = { ...drawing.controls, drawingType };
              if (drawingType === "bode")
              {
                Object.assign(controls, { parameterName: "s", parameterUnit: "Hz", resultUnit: "dB|deg",
                  leftLimit: "10000", rightLimit: "1000000" });
              }
              return { info: { ...drawing, controls }, error: null };
            }
            if (args.action.type === "accept")
            {
              const { controls } = args.action;
              if (!Number.isInteger(Number(controls.subdivisions)))
              {
                return { info: { ...drawing, controls }, error: "Interval subdivision is not a valid integer." };
              }
              drawing.controls = controls;
            }
            return { info: null, error: null };
          case "run_interpreter":
            session.runs.push({ source: args.source, evaluate: args.evaluate });
            if (args.source === "Busy")
            {
              await new Promise<void>(resolve => { session.finishRun = resolve; });
              return { output: "", diagnostic: { line: 1, column: 1, message: "Execution stopped." } };
            }
            if (args.evaluate && args.source === "6*7") { return { output: "42" }; }
            if (!args.evaluate && args.source === divider) { return { output: "Vout = [8]" }; }
            if (!args.evaluate && args.source === power) { return { output: "P = [0.1]" }; }
            const example = examples.find(([, source]) => source === args.source);
            if (!args.evaluate && example) { return { output: example[2] }; }
            if (!args.evaluate && (args.source === bode || args.source === impedance))
            {
              const rc = args.source === bode;
              const settings = drawing.controls;
              if (settings.drawingType !== (rc ? "bode" : "logarithmicLinear") || settings.parameterName !== "s"
                || settings.parameterUnit !== (rc ? "Hz" : "f") || settings.resultUnit !== (rc ? "dB|deg" : "Ohm"))
              {
                throw new Error("The accepted frequency sweep settings were not sent.");
              }
              const count = Number(settings.subdivisions);
              const left = Number(settings.leftLimit);
              const labels = rc ? ["LowPass"] : ["Impedance", "Resistance", "Reactance"];
              const samples = Array.from({ length: count + 1 }, (_, index) =>
              {
                const f = left * (Number(settings.rightLimit) / left) ** (index / count);
                const x = 2 * Math.PI * f * 0.001;
                if (rc)
                {
                  const real = 1 / (1 + x * x);
                  const imaginary = -x * real;
                  return { f, amplitude: [20 * Math.log10(Math.hypot(real, imaginary))],
                    phase: [Math.atan2(imaginary, real) * 180 / Math.PI] };
                }
                // Z = jX + R - R²/(2R+jX), with R = 100 Ω and X = 2πfL.
                const ratio = 100 ** 2 / (200 ** 2 + x * x);
                const real = 100 - 200 * ratio;
                const imaginary = x * (1 + ratio);
                return { f, amplitude: [Math.hypot(real, imaginary), real, imaginary],
                  phase: [Math.atan2(imaginary, real) * 180 / Math.PI, 0, 0] };
              });
              function addPage(kind: "amplitude" | "phase", title: string, yLabel: string): AnalysisRun
              {
                const id = "ipr-frequency-" + stored.size;
                const summary = labels.length + (labels.length === 1 ? " curve · " : " curves · ") + samples.length + " samples";
                const xLabel = "Frequency [Hz]";
                const run: AnalysisRun = { id, title, summary, engine: "Interpreter", domain: "frequency",
                  table: { columns: [xLabel, ...labels], rows: samples.map(sample => [sample.f, ...sample[kind]]) },
                  plots: [{ title, xLabel, yLabel, logarithmic: true, logarithmicY: false,
                    curves: labels.map((name, i) => ({ name, points: samples.map(sample => [sample.f, sample[kind][i]]) })) }] };
                stored.set(id, run);
                analysis.pages!.push({ id, name: title, title, summary });
                return run;
              }
              analysis.result = addPage("amplitude", rc ? "Interpreter Bode amplitude" : "Interpreter amplitude",
                rc ? "Amplitude [dB]" : settings.resultName + " [" + settings.resultUnit + "]");
              addPage("phase", "Interpreter phase", "Phase [deg]");
              return { output: "", analysis: structuredClone(analysis) };
            }
            if (!args.evaluate && args.source === draw)
            {
              const count = Number(drawing.controls.subdivisions);
              const rows = Array.from({ length: count + 1 }, (_, index) =>
              {
                const t = Number(drawing.controls.rightLimit) * index / count;
                const decay = Math.exp(-t / (1000 * 2e-9));
                return [t, 1 - decay, decay];
              });
              const page = { id: "ipr-1", title: "Interpreter", summary: "2 curves" };
              analysis.pages = [{ ...page, name: page.title }];
              analysis.result = { ...page, engine: "Interpreter", domain: "time",
                table: { columns: ["t [s]", "Rise", "Decay"], rows },
                plots: [{ title: page.title, xLabel: "t [s]", yLabel: "Out [V]", logarithmic: false, logarithmicY: false,
                  curves: ["Rise", "Decay"].map((name, i) => ({ name, points: rows.map(row => [row[0], row[i + 1]]) })) }] };
              return { output: "", analysis: structuredClone(analysis) };
            }
            // Even a reply carrying the previous analysis cannot reopen it on failure.
            return { output: "", diagnostic: { line: 2, column: 9, message: "Division by zero." },
              analysis: analysis.result ? structuredClone(analysis) : undefined };
          case "stop_interpreter": session.stops++; session.finishRun?.(); return;
          case "translate_equation": return "Vout := 8;\nVout =";
          case "equation_capabilities": return { nativeClipboard: false, mathcad: false };
          case "prepare_result_text": return {
            lines: [[{ type: "text", value: args.draft!.body }]], lineHeight: 1, exponentSize: 0.7,
            exponentOverlap: 0.1, indexSize: 0.7, indexOverlap: 0.1, fractionDistance: 0.2, specialOverlap: 0.1,
          };
          default: return null;
        }
      },
    } });
  }, { snapshot: { ...emptySnapshot, name: "Signal.tsm", interactiveOwner: "interpreter-owner" }, divider, draw, power, examples, bode, impedance });
  await page.goto("/");
  const tools = page.getByRole("menuitem", { name: "Tools", exact: true });
  await expect(tools).toBeVisible();
  if (shortcut) { await page.keyboard.press("Control+Shift+i"); }
  else
  {
    await tools.click();
    await page.locator('[data-command-id="mnInterpreter"]').click();
  }
  const panel = page.getByRole("dialog", { name: "Interpreter", exact: true });
  const source = panel.getByLabel("Interpreter source");
  await expect(source).toBeFocused();
  const output = panel.getByRole("region", { name: "Interpreter output" });
  const prompt = page.getByRole("dialog", { name: "Replace Interpreter program?" });
  const state = () => page.evaluate(() =>
  {
    const { runs, saves, resets, helps, stops, dirty, clipboard } = (window as Browser).interpreterFixture;
    return { runs, saves, resets, helps, stops, dirty, clipboard };
  });
  const button = (name: string) => panel.getByRole("button", { name, exact: true });
  const select = (start: number, end: number) => source.evaluate((pane: HTMLTextAreaElement, range) =>
  {
    pane.focus();
    pane.setSelectionRange(range.start, range.end);
    pane.dispatchEvent(new Event("select", { bubbles: true }));
  }, { start, end });
  const selected = () => source.evaluate((pane: HTMLTextAreaElement) => pane.value.slice(pane.selectionStart, pane.selectionEnd));
  return { panel, source, output, prompt, button, state, tools, select, selected };
}

test("Numerical settings stage defaults and report partial writes before saving the program", async ({ page }) =>
{
  const { panel, state, button } = await setup(page);
  await page.evaluate(() => {
    const native = Reflect.get(window, "__TAURI_INTERNALS__");
    const invoke = native.invoke;
    let controls = { notation: 1, angle: 0, complex: 1, imaginary: 0, precision: "2",
      differentiationStep: "0.025", integrationSubdivisions: "64", allowComponentValues: true };
    native.invoke = async (command: string, args: { controls: typeof controls | null; session: string; owner?: string }) => {
      if (command === "open_numerical_format" && !args.owner) { return { session: "program", controls }; }
      if (command === "change_numerical_format" && !args.owner && args.session === "program") {
        if (!args.controls) { return { changed: false }; }
        if (args.controls.precision === "13") { return { changed: false, error: "Display precision must be between 0 and 12." }; }
        if (args.controls.differentiationStep === "0") {
          controls = { ...controls, precision: args.controls.precision };
          return { changed: true, error: "Differentiation step must be a positive finite number." };
        }
        controls = args.controls;
        return { changed: true };
      }
      return invoke(command, args);
    };
  });
  const dialog = page.getByRole("dialog", { name: "Numerical format & Precisions" });
  async function open() {
    await panel.getByRole("menuitem", { name: "Settings", exact: true }).click();
    await page.locator('[data-command-id="miNumericalFormat"]').click();
    await expect(dialog.getByLabel("Notation")).toBeFocused();
  }
  const precision = dialog.getByLabel("Display precision");
  const step = dialog.getByLabel("Differentiation step");
  const ok = dialog.getByRole("button", { name: "OK" });
  await open();
  await expect(precision).toHaveValue("2");
  await capture(dialog, "numerical-format");
  await dialog.getByRole("button", { name: "Defaults" }).click();
  await expect(precision).toHaveValue("4");
  await expect(dialog.getByLabel("Enable modifying component values")).toBeChecked();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  expect((await state()).dirty).toBe(false);
  await open();
  await expect(precision).toHaveValue("2");
  await precision.fill("13");
  await ok.click();
  await expect(dialog.getByRole("alert")).toContainText("12");
  await precision.fill("5");
  await step.fill("0");
  await ok.click();
  await expect(dialog.getByRole("status")).toContainText("already been applied");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect.poll(async () => (await state()).dirty).toBe(true);
  await open();
  await expect(precision).toHaveValue("5");
  await expect(step).toHaveValue("0.025");
  await dialog.getByLabel("Notation").selectOption("2");
  await ok.click();
  await expect(dialog).toHaveCount(0);
  await button("Save").click();
  await expect.poll(async () => (await state()).dirty).toBe(false);
});

test("Interpreter Run proposes component values and only Apply changes the sheet", async ({ page }) =>
{
  const { source, button, output } = await setup(page);
  await page.evaluate(() => {
    const api = Reflect.get(window, "__TAURI_INTERNALS__");
    const invoke = api.invoke;
    const applied: unknown[] = [];
    Reflect.set(window, "appliedValues", applied);
    api.invoke = async (cmd: string, args: unknown) => {
      if (cmd === "run_interpreter") {
        return { output: "R2 = [333.33]", proposal: { id: "proposal-2",
          changes: [{ label: "R2", previous: "1k", value: String(1000 / 3) }] } };
      }
      if (cmd === "discard_interpreter_values") {
        Reflect.set(window, "discardedValues", args);
        return;
      }
      if (cmd === "apply_interpreter_values") {
        applied.push(args);
        return invoke("snapshot");
      }
      return invoke(cmd, args);
    };
  });
  const calls = () => page.evaluate(() => Reflect.get(window, "appliedValues"));
  const dialog = page.getByRole("dialog", { name: "Apply component values?" });
  await source.fill("R2:=1000/3; R2=");
  await source.press("F9");
  await expect(dialog.getByRole("cell")).toHaveText(["R2", "1k", String(1000 / 3)]);
  await capture(dialog, "interpreter-values");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(output).toContainText("333.33");
  await expect(dialog).toHaveCount(0);
  expect(await page.evaluate(() => Reflect.get(window, "discardedValues"))).toEqual({ id: "proposal-2" });
  expect(await calls()).toEqual([]);
  await button("Run").click();
  await dialog.getByRole("button", { name: "Apply", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect(await calls()).toEqual([{ id: "proposal-2" }]);
});

test("Symbols inserts circuit values and analysis functions as undoable source edits", async ({ page }) =>
{
  const { source, panel, output, button, select, selected, state } = await setup(page);
  const draft = power.replace("TR_result1(t)", "voltage").replace("/R", "/");
  await source.fill(draft);
  const at = draft.indexOf("voltage");
  await select(at, at + "voltage".length);
  await panel.getByRole("menuitem", { name: "Edit", exact: true }).click();
  await panel.locator('[data-command-id="miSymbols"]').click();
  const table = panel.getByRole("complementary", { name: "Symbol table" });
  await expect(table.getByRole("heading", { name: "Circuit variables" })).toBeVisible();
  await expect(table.getByRole("heading", { name: "External Functions" })).toBeVisible();
  await expect(button("Insert R")).toContainText("250");
  await expect(button("Insert VGA")).toContainText("Amplitude");
  await expect(button("Insert VGw")).toContainText("Angular frequency (rad/s)");
  await button("Insert TR_result1(t)").click();
  await expect(source).toBeFocused();
  await expect(source).toHaveValue(power.replace("/R", "/"));
  await source.press("Control+z");
  await expect(source).toHaveValue(draft);
  await expect.poll(selected).toBe("voltage");
  await source.press("Control+y");
  const caret = power.indexOf("/R") + 1;
  await select(caret, caret);
  await button("Insert R").click();
  await expect(source).toHaveValue(power);
  await page.evaluate(() => { (window as Browser).interpreterFixture.symbols[1].value = 5; });
  await button("Run").click();
  await expect(output).toContainText("P = [0.1]");
  await expect(button("Insert VGA")).toContainText("5");
  expect((await state()).runs).toEqual([{ source: power, evaluate: false }]);
  await capture(panel, "interpreter-symbols");
  await button("Symbols").click();
  await expect(table).toBeHidden();
});

test("Symbols refreshes on focus and document changes, ignoring late replies and preserving diagnostics", async ({ page }) =>
{
  const { source, panel, output, button } = await setup(page);
  await button("Symbols").click();
  await expect(button("Insert R")).toBeEnabled();
  await page.evaluate(() =>
  {
    (window as Browser).interpreterFixture.symbols[0] = { name: "R", origin: "R", error: "Conflicting resistance values" };
    window.dispatchEvent(new Event("focus"));
  });
  await expect(button("Insert R")).toBeDisabled();
  await expect(button("Insert R")).toContainText("Conflicting resistance values");
  await source.fill("x := 1;\nx := x / 0;");
  await button("Run").click();
  await expect(output.getByRole("alert")).toContainText("Division by zero");
  await page.evaluate(() => { (window as Browser).interpreterFixture.symbolFailure = "Cannot read the active circuit"; });
  await button("Refresh").click();
  const table = panel.getByRole("complementary", { name: "Symbol table" });
  await expect(table.getByRole("alert")).toContainText("Cannot read the active circuit");
  await expect(output.getByRole("alert")).toContainText("Division by zero");
  await page.evaluate(() =>
  {
    const fixture = (window as Browser).interpreterFixture;
    fixture.symbolFailure = "";
    fixture.holdSymbols = true;
  });
  await button("Refresh").click();
  await expect.poll(() => page.evaluate(() => !!(window as Browser).interpreterFixture.finishSymbols)).toBe(true);
  await page.getByRole("menubar", { name: "Main menu" }).getByRole("menuitem", { name: "File", exact: true }).click();
  await page.locator('[data-command-id="mnNew"]').click();
  await expect(table).toContainText("New circuit");
  await expect(table).toContainText("No symbols");
  await page.evaluate(async () =>
  {
    (window as Browser).interpreterFixture.finishSymbols!();
    await new Promise<void>(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve())));
  });
  await expect(table).toContainText("No symbols");
  await expect(button("Insert R")).toHaveCount(0);
});

test("the Interpreter shortcut runs the unsaved divider, evaluates a selection and focuses the diagnostic", async ({ page }) =>
{
  const { source, panel, output, button, state, select } = await setup(page, true);
  await source.fill(divider);
  await source.press("F9");
  await expect(output).toContainText("Vout = [8]");
  await expect(panel.getByRole("status")).toHaveText("Successfully compiled");
  expect(await source.evaluate((pane: HTMLTextAreaElement) => pane.selectionStart)).toBe(divider.lastIndexOf("\n") + 1);
  expect((await state()).saves).toHaveLength(0);
  await capture(panel, "interpreter-divider");
  await source.fill("expression 6*7");
  await select(11, 14);
  await button("Evaluate").click();
  await expect(output).toContainText("42");
  expect((await state()).runs).toEqual([{ source: divider, evaluate: false }, { source: "6*7", evaluate: true }]);
  await source.fill("R := 10;\n  I := 8/0;");
  await button("Run").click();
  await expect(output.getByRole("alert")).toContainText("Line 2, column 9 · Division by zero.");
  await expect(source).toBeFocused();
  expect(await source.evaluate((pane: HTMLTextAreaElement) => pane.selectionStart)).toBe(17);
  await capture(panel, "interpreter-diagnostic");
  await source.press("F1");
  await expect.poll(async () => (await state()).helps).toBe(1);
});

test("Interpreter Drawing Preferences stage, cancel, validate and save a configuration without text edits", async ({ page }) =>
{
  const { source, panel, prompt, button, state } = await setup(page);
  await button("Open…").click();
  await expect(source).toHaveValue(divider);
  const dialog = page.getByRole("dialog", { name: "Drawing Preferences" });
  const intervals = dialog.getByLabel("Interval subdivision");
  const settings = async () =>
  {
    await panel.getByRole("menuitem", { name: "Settings", exact: true }).click();
    await panel.locator('[data-command-id="miDrawing"]').click();
    await expect(dialog).toBeVisible();
  };
  await settings();
  await expect(intervals).toHaveValue("100");
  await capture(dialog, "interpreter-drawing");
  await intervals.fill("250");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(source).toBeFocused();
  expect((await state()).dirty).toBe(false);
  await settings();
  await expect(intervals).toHaveValue("100");
  await intervals.fill("1.5");
  const ok = dialog.getByRole("button", { name: "OK", exact: true });
  await ok.click();
  await expect(dialog.getByRole("alert")).toContainText("not a valid integer");
  expect((await state()).dirty).toBe(false);
  await intervals.fill("250");
  await ok.click();
  await expect(source).toBeFocused();
  await expect.poll(async () => (await state()).dirty).toBe(true);
  await expect(panel.locator("header")).toContainText("Divider.ipr *");
  await button("New").click();
  await prompt.getByRole("button", { name: "Cancel" }).click();
  await settings();
  await expect(intervals).toHaveValue("250");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(source).toHaveValue(divider);
  expect((await state()).dirty).toBe(true);
  expect((await state()).runs).toHaveLength(0);
  await button("Save").click();
  await expect.poll(async () => (await state()).dirty).toBe(false);
  expect((await state()).saves).toEqual([{ source: divider, saveAs: false }]);
});

test("Draw shows both RC curves and the sample table and keeps the accepted result after a diagnostic", async ({ page }) =>
{
  const { source, output, button, state } = await setup(page);
  await source.fill(draw);
  await button("Run").click();
  const results = page.getByRole("dialog", { name: "Analysis results", exact: true });
  await expect(results.getByRole("tab", { name: "Curves", exact: true })).toHaveAttribute("aria-selected", "true");
  const graph = results.locator("svg[data-result-canvas]");
  await expect(graph).toBeFocused();
  await expect(graph.locator("[data-result-curve] polyline.curve-line")).toHaveCount(2);
  await expect(results.getByLabel("Show Rise")).toBeChecked();
  await expect(results.getByLabel("Show Decay")).toBeChecked();
  await capture(results, "interpreter-curves");
  await results.getByRole("tab", { name: "Table", exact: true }).click();
  const table = results.getByRole("table", { name: "Analysis values" });
  await expect(table.getByRole("columnheader")).toHaveText(["t [s]", "Rise", "Decay"]);
  const sample = table.locator("tbody tr").nth(10).getByRole("cell");
  const tau = 1000 * 2e-9;
  expect(Number(await sample.nth(0).innerText())).toBeCloseTo(tau, 12);
  expect(Number(await sample.nth(1).innerText())).toBeCloseTo(1 - Math.exp(-1), 6);
  expect(Number(await sample.nth(2).innerText())).toBeCloseTo(Math.exp(-1), 6);
  await results.getByRole("button", { name: "Close Analysis results" }).click();
  await expect(source).toBeFocused();
  await expect(source).toHaveValue(draw);
  expect((await state()).dirty).toBe(true);
  const docked = page.getByRole("region", { name: "Results", exact: true });
  await expect(docked.getByRole("tab", { name: "Curves", exact: true })).toHaveAttribute("aria-selected", "true");
  await source.fill("R := 10;\n  I := 8/0;");
  await source.press("F9");
  await expect(output.getByRole("alert")).toContainText("Division by zero.");
  await expect(results).toHaveCount(0);
  await expect(source).toBeFocused();
  await expect(docked.locator("polyline.curve-line")).toHaveCount(2);
});

async function captureFrequency(panel: Locator, name: string)
{
  const path = process.env.TIARA_IPR_SCREENSHOTS;
  if (path)
  {
    await panel.page().mouse.move(8, 8);
    await panel.screenshot({ path: join(path, name + ".png") });
  }
}

async function frequencySweep(page: Page, mode: "bode" | "logarithmicLinear")
{
  const { panel, source, button, state } = await setup(page);
  const rc = mode === "bode";
  const program = rc ? bode : impedance;
  await source.fill(program);
  await panel.getByRole("menuitem", { name: "Settings", exact: true }).click();
  await panel.locator('[data-command-id="miDrawing"]').click();
  const dialog = page.getByRole("dialog", { name: "Drawing Preferences" });
  const type = dialog.getByRole("combobox");
  await type.selectOption(mode);
  await expect(type).toHaveValue(mode);
  if (rc)
  {
    await expect(dialog.getByLabel("Name of parameter")).toHaveValue("s");
    await expect(dialog.getByLabel("Unit of parameter")).toHaveValue("Hz");
    await expect(dialog.getByLabel("Unit of result")).toHaveValue("dB|deg");
  }
  else
  {
    await dialog.getByLabel("Name of parameter").fill("s");
    await dialog.getByLabel("Unit of parameter").fill("f");
    await dialog.getByLabel("Unit of result").fill("Ohm");
  }
  await dialog.getByLabel("Name of result").fill(rc ? "Amplitude" : "ZAbs");
  await dialog.getByLabel("Left limit").fill(rc ? "5" : "10000");
  await dialog.getByLabel("Right limit").fill(rc ? "50000" : "10000000");
  await dialog.getByLabel("Interval subdivision").fill(rc ? "80" : "60");
  await captureFrequency(dialog, rc ? "interpreter-bode-settings" : "interpreter-impedance-settings");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(source).toBeFocused();
  await button("Run").click();
  const results = page.getByRole("dialog", { name: "Analysis results", exact: true });
  const tabs = results.getByRole("tablist", { name: "Result pages" });
  const amplitude = rc ? "Interpreter Bode amplitude" : "Interpreter amplitude";
  const phase = "Interpreter phase";
  await expect(tabs.getByRole("tab")).toHaveText([amplitude, phase]);
  await expect(tabs.getByRole("tab", { selected: true })).toHaveText(amplitude);
  const graph = results.locator("svg[data-result-canvas]");
  await expect(graph.locator('[data-axis-title="x"]')).toHaveText("Frequency [Hz] · logarithmic");
  await expect(graph.locator('[data-axis-title="y"]')).toHaveText(rc ? "Amplitude [dB]" : "ZAbs [Ohm]");
  const labels = rc ? ["LowPass"] : ["Impedance", "Resistance", "Reactance"];
  await expect(graph.locator("[data-result-curve] polyline.curve-line")).toHaveCount(labels.length);
  for (const label of labels) { await expect(results.getByLabel("Show " + label, { exact: true })).toBeChecked(); }
  await captureFrequency(results, rc ? "interpreter-bode-amplitude" : "interpreter-impedance");
  expect((await state()).runs).toEqual([{ source: program, evaluate: false }]);
  async function sample(index: number)
  {
    await results.getByRole("tab", { name: "Table", exact: true }).click();
    const table = results.getByRole("table", { name: "Analysis values" });
    await expect(table.getByRole("columnheader")).toHaveText(["Frequency [Hz]", ...labels]);
    await expect(table.locator("tbody tr")).toHaveCount(rc ? 81 : 61);
    const cells = table.locator("tbody tr").nth(index).getByRole("cell");
    return cells.evaluateAll(items => items.map(item => Number(item.getAttribute("title"))));
  }
  async function showPhase()
  {
    await tabs.getByRole("tab", { name: phase }).click();
    await expect(tabs.getByRole("tab", { selected: true })).toHaveText(phase);
    await expect(graph.locator('[data-axis-title="x"]')).toHaveText("Frequency [Hz] · logarithmic");
    await expect(graph.locator('[data-axis-title="y"]')).toHaveText("Phase [deg]");
    await captureFrequency(results, rc ? "interpreter-bode-phase" : "interpreter-impedance-phase");
  }
  return { sample, showPhase, amplitudeTab: tabs.getByRole("tab", { name: amplitude }) };
}

test("Bode shows the RC low-pass gain and phase at 5 kHz on two selectable pages", async ({ page }) =>
{
  const { sample, showPhase, amplitudeTab } = await frequencySweep(page, "bode");
  const x = 2 * Math.PI * 5000 * 1000 * 1e-6;
  const gain = await sample(60);
  expect(gain[0]).toBeCloseTo(5000, 9);
  expect(gain[1]).toBeCloseTo(-10 * Math.log10(1 + x * x), 10);
  await showPhase();
  const phase = await sample(60);
  expect(phase[0]).toBe(gain[0]);
  expect(phase[1]).toBeCloseTo(-Math.atan(x) * 180 / Math.PI, 10);
  await amplitudeTab.click();
  await expect(amplitudeTab).toHaveAttribute("aria-selected", "true");
  expect(await sample(60)).toEqual(gain);
});

test("Log-Lin impedance overlays Z, resistance and reactance with the corresponding phase grid", async ({ page }) =>
{
  const { sample, showPhase } = await frequencySweep(page, "logarithmicLinear");
  const x = 2 * Math.PI * 10000 * 0.001;
  const r = 100;
  // Combine the parallel branch as an admittance, then add the series inductor.
  const g = 1 / r + r / (r * r + x * x);
  const b = -x / (r * r + x * x);
  const real = g / (g * g + b * b);
  const imaginary = x - b / (g * g + b * b);
  const values = await sample(0);
  expect(values[0]).toBe(10000);
  expect(values[1]).toBeCloseTo(Math.hypot(real, imaginary), 10);
  expect(values[2]).toBeCloseTo(real, 10);
  expect(values[3]).toBeCloseTo(imaginary, 10);
  expect((await sample(20))[0]).toBeCloseTo(100000, 8);
  expect((await sample(60))[0]).toBe(10000000);
  await showPhase();
  const phase = await sample(0);
  expect(phase[1]).toBeCloseTo(Math.atan(imaginary / real) * 180 / Math.PI, 10);
  expect(phase.slice(2)).toEqual([0, 0]);
});

test("Interpreter IPR commands preserve dirty edits on cancellation, hide and save failure", async ({ page }) =>
{
  const { source, panel, prompt, button, state, tools } = await setup(page);
  await source.press("Control+o");
  await expect(source).toHaveValue(divider);
  await expect(panel.locator("header")).toContainText("Divider.ipr");
  await source.fill("Cancel");
  await source.press("Control+n");
  await prompt.getByRole("button", { name: "Save first" }).click();
  await expect(button("New")).toBeEnabled();
  await expect(source).toHaveValue("Cancel");
  await expect.poll(async () => (await state()).dirty).toBe(true);
  await button("Close Interpreter").click();
  await expect(panel).toBeHidden();
  await tools.click();
  await page.locator('[data-command-id="mnInterpreter"]').click();
  await expect(source).toHaveValue("Cancel");
  await source.fill("Stale");
  await source.press("Control+s");
  await expect(panel.getByRole("alert")).toContainText("changed on disk");
  await expect(source).toHaveValue("Stale");
  await button("Save As…").click();
  await expect(panel.locator("header")).toContainText("Updated.ipr");
  await expect.poll(async () => (await state()).dirty).toBe(false);
  expect((await state()).saves).toEqual([{ source: "Cancel", saveAs: false }, { source: "Stale", saveAs: false },
    { source: "Stale", saveAs: true }]);
  await button("New").click();
  await expect(source).toHaveValue("");
  expect((await state()).resets).toBe(1);
});

test("Interpreter edit commands target only the program and group confirmed replacement", async ({ page }) =>
{
  const { source, panel, select, selected, state } = await setup(page);
  await source.fill("R R1 R R");
  await select(0, 1);
  await panel.getByRole("menuitem", { name: "Edit", exact: true }).click();
  await panel.locator('[data-command-id="miCut"]').click();
  await expect(source).toHaveValue(" R1 R R");
  expect((await state()).clipboard).toBe("R");
  await source.press("Control+z");
  await expect(source).toHaveValue("R R1 R R");
  await source.press("Control+f");
  const find = page.getByRole("dialog", { name: "Find", exact: true });
  await find.getByLabel("Search for").fill("R");
  await find.getByLabel("Whole words only").check();
  await find.getByRole("button", { name: "OK", exact: true }).click();
  await expect.poll(selected).toBe("R");
  await source.press("F3");
  expect(await source.evaluate((pane: HTMLTextAreaElement) => pane.selectionStart)).toBe(5);
  await source.press("Control+r");
  const replace = page.getByRole("dialog", { name: "Replace", exact: true });
  await replace.getByLabel("Replace with").fill("Load");
  await replace.getByRole("button", { name: "OK", exact: true }).click();
  await page.getByRole("dialog", { name: "Replace this match?" }).getByRole("button", { name: "Yes to all" }).click();
  await expect(source).toHaveValue("Load R1 Load Load");
  await source.press("Control+z");
  await expect(source).toHaveValue("R R1 R R");
});

test("Interpreter stop requests cancellation once and keeps the source", async ({ page }) =>
{
  const { source, output, panel, button, state } = await setup(page);
  await source.fill("Busy");
  await button("Run").click();
  await expect(button("Stop")).toBeEnabled();
  await expect(source).not.toBeEditable();
  await source.press("F9");
  await button("Stop").click();
  await expect(output).toContainText("Execution stopped.");
  await expect(panel.getByRole("status")).toHaveText("Stopped");
  expect((await state()).runs).toHaveLength(1);
  expect((await state()).stops).toBe(1);
  await expect(source).toHaveValue("Busy");
});

test("Equation Editor translation waits for an active Open and never runs the generated program", async ({ page }) =>
{
  const { source, tools, prompt, state, panel, button } = await setup(page);
  await page.evaluate(() => { (window as Browser).interpreterFixture.holdOpen = true; });
  await button("Open…").click();
  await expect(source).not.toBeEditable();
  await tools.click();
  await page.locator('[data-command-id="mnSymbolicResults"]').click();
  const equation = page.getByRole("dialog", { name: "Equation Editor" });
  await equation.getByLabel("Equation source").fill("Vout = 8");
  await equation.getByRole("button", { name: "View", exact: true }).click();
  const generate = equation.locator('[data-command-id="EEInterpreterBtn"]');
  await generate.click();
  await expect(source).toBeFocused();
  await expect(prompt).toHaveCount(0);
  await page.evaluate(() => (window as Browser).interpreterFixture.finishOpen?.());
  await expect(prompt).toBeVisible();
  await expect(source).toHaveValue(divider);
  await prompt.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(source).toHaveValue(divider);
  await source.fill("Unsaved work");
  await generate.click();
  await prompt.getByRole("button", { name: "Discard changes" }).click();
  await expect(source).toHaveValue("Vout := 8;\nVout =");
  await expect(panel.locator("header")).toContainText("noname.ipr *");
  expect((await state()).runs).toHaveLength(0);
  expect((await state()).resets).toBe(1);
  await expect(equation.getByLabel("Equation source")).toHaveValue("Vout = 8");
});

test("repeated runs keep every system, calculus and AC input intact and replace earlier output", async ({ page }) =>
{
  const { panel, source, output, state } = await setup(page);
  for (const [name, program, expected] of examples)
  {
    await source.fill(program);
    await source.press("F9");
    await expect(output.locator("pre")).toHaveText(expected);
    await expect(source).toHaveValue(program);
    await expect(panel.getByText("Successfully compiled", { exact: true })).toBeVisible();
    await capture(panel, "interpreter-" + name);
  }
  expect((await state()).runs).toEqual(examples.map(([, source]) => ({ source, evaluate: false })));
});
