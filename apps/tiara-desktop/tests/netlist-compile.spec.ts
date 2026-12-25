import { test, expect } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

test.beforeEach(async ({ page }) =>
{
  await mockTauri(page, ({ empty }) =>
  {
    const snapshot = { ...empty, format: "tsm", access: "edit", name: "Circuit", documentId: "a", interactiveOwner: "a:[]",
      documents: [{ id: "a", name: "Circuit", modified: false }] };
    const info = { session: "one", revision: 1, generation: 1, pendingAction: null, openReady: false, warningsVisible: true, fileName: "edited.cir", modified: false, readOnly: false,
      text: "Divider \u{1f600}\r\n* \u03a9 note\nV1 1 0 DC 10\rR1 1 2 1k\nR2 2 0\r\n+ 3e\n.OP\n.END\n",
      selection: { start: 0, end: 0 }, selectionMode: "normal", search: { open: false, replaceOpen: false, options: {}, replaceOptions: {} } };
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: {
      invoke: async (method: string, args: Record<string, unknown> = {}) =>
      {
        if (method === "analysis_status") { return { sources: [], canRepeat: false, result: null }; }
        if (method === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (method !== "netlist_editor_dialog") { return snapshot; }
        const action = args.action as { type: string; session: string; revision: number; command: { type: string; text: string; generation: number; frequency?: string; settings?: { start?: string; end?: string; endDisplay?: string; maxStep?: string; startingPoint?: string; drawExcitation?: boolean; integration?: { method: string; order: number }; points?: string; diagrams?: string[]; main: { input: string; points: string }; nested: { input: string } } } };
        if (action.type === "finishParameters")
        {
          const message = args.action as { request: string; generation: number; action: { type: string; values: string[] } };
          if (action.session !== info.session || action.revision !== info.revision || message.request !== "draft-settings"
            || message.generation !== info.generation) { throw new Error("Wrong owner"); }
          if (message.action.type === "accept")
          {
            if (message.action.values.length !== 45 || message.action.values[22] !== "100n") { throw new Error("Invalid maximum time step"); }
            info.text = info.text.replace("1u 1m", "1u 1m 0 1e-7");
          }
          info.revision++;
          return { ...info };
        }
        if (action.type !== "change") { return { ...info }; }
        if (action.session !== info.session || action.revision !== info.revision) { throw new Error("Stale session"); }
        const command = action.command;
        if (command.type === "acNodalVoltages" && command.frequency === "0") { throw new Error("Frequency must be greater than zero"); }
        info.revision++;
        if (command.type === "beginParameters")
        {
          const { source } = command as unknown as { source: { text: string; generation: number } };
          if (source.text !== info.text || source.generation !== info.generation) { throw new Error("Wrong draft"); }
          const rows = Array.from({ length: 45 }, (_, i) => ({ slot: i + 1, allPosition: i + 1, mainPosition: null,
            caption: i === 22 ? ".TRAN · Maximum time step [s]" : "Parameter " + (i + 1), kind: "real", value: "1", defaultValue: "1" }));
          return { ...info, parameters: { session: "draft-settings", rows, description: "", defaultDescription: "" } };
        }
        if (command.type === "text") { info.text = command.text; info.modified = true; return { ...info }; }
        if (!["compile", "erc", "dcNodalVoltages", "acNodalVoltages", "temperature", "dcTransfer", "acTransfer", "transient", "noise"].includes(command.type) || command.text !== info.text || command.generation !== info.generation) { throw new Error("Wrong draft"); }
        if (info.text.includes("+ 3e"))
        {
          return { ...info, selection: { start: 57, end: 59 }, compilation: { success: false, message: "Line 6 invalid number" } };
        }
        if (command.type === "noise")
        {
          const columns = ["Frequency [Hz]", "Output [V/√Hz]", "Input [A/√Hz]", "Output RMS [V]", "Transimpedance [Ω]", "R2 thermal [V/√Hz]"];
          const rows = [[10, 4e-9, null, 0, 0, 4e-9], [20, 4e-9, null, 4e-9 * Math.sqrt(10), 0, 4e-9]];
          return { ...info, compilation: { success: true, message: "2 samples", transfer: { type: "noiseResults", source: "I1", probe: "V(out,0)", columns, rows } } };
        }
        if (command.type === "erc")
        {
          const targets = ["Bus", "bus"].map(token =>
          {
            const start = new TextEncoder().encode(info.text.slice(0, info.text.indexOf(token))).length;
            return { start, end: start + token.length };
          });
          const findings = info.text.includes("Bus") ? [{ severity: "error", message: "Incompatible pins: V1.1 and R1.1", targets }] : [];
          return { ...info, compilation: { success: true, message: "Electrical rules check complete: " + findings.length + " errors, 0 warnings", findings } };
        }
        if (command.type === "transient")
        {
          if (info.text.startsWith("Diffusive cable"))
          {
            return { ...info, compilation: { success: true, transfer: {
              type: "transientResults", columns: ["time", "V(a)", "I(Vin)"], omitted: [2e-6],
              rows: [[0, 0, 0], [1e-6, 0, 0], [3e-6, 1, -0.02], [4e-6, 1, -0.01]]
            } } };
          }
          if (!info.text.includes(".tran"))
          {
            const settings = command.settings;
            if (!settings) { return { ...info, compilation: { success: true, transfer: { type: "transientSettings" } } }; }
            if (settings.endDisplay !== "1m") { return { ...info, compilation: { success: false, message: "Invalid end time" } }; }
            if (settings.drawExcitation || settings.startingPoint !== "useInitialConditions" || settings.maxStep !== "1u"
              || settings.integration?.method !== "gear" || settings.integration.order !== 3) { throw new Error("Missing transient settings"); }
          }
          else if (command.settings || !info.text.includes(".tran 1u 1m UIC")) { throw new Error("Wrong directive"); }
          const draw = !command.settings;
          const columns = ["time", "V(In)", "V(Out)", "I(Vdrive)", ...(draw ? ["Excitation V(Vdrive)"] : [])];
          const rows = Array.from({ length: 1001 }, (_, n) =>
          {
            const time = n / 1e6;
            const v = 5 - 3 * Math.exp(-time / 0.001);
            return [time, 5, v, (v - 5) / 1000, ...(draw ? [5] : [])];
          });
          return { ...info, compilation: { success: true, transfer: { type: "transientResults", columns, rows } } };
        }
        if (command.type === "acTransfer")
        {
          if (!info.text.includes(".ac"))
          {
            if (!command.settings) { return { ...info, compilation: { success: true, transfer: { type: "acSettings" } } }; }
            if (command.settings.points !== "121") { return { ...info, compilation: { success: false, message: "Invalid point count" } }; }
          }
          else if (command.settings || !info.text.includes(".ac DEC 120 10 100k")) { throw new Error("Wrong directive"); }
          function response(current: boolean)
          {
            const name = current ? "I(V1)" : "V(Out)";
            const rows = Array.from({ length: 121 }, (_, n) =>
            {
              const hz = 10 * 10 ** (n / 30);
              const x = 2 * Math.PI * hz * 0.001;
              const gain = 1 / Math.hypot(1, x);
              return [hz, current ? x * gain / 1000 : gain, -Math.atan(x) * 180 / Math.PI - (current ? 90 : 0)];
            });
            const plots = command.settings?.diagrams?.length === 0 ? [] : ["Bode amplitude", "Phase"].map((title, i) => ({
              title, logarithmic: true, xLabel: "Frequency [Hz]", yLabel: i ? "Phase [deg]" : current ? "Amplitude [dB re 1 A]" : "Amplitude [dBV]",
              curves: [{ name, points: rows.map(([hz, magnitude, phase]) => [hz, i ? phase : 20 * Math.log10(magnitude)]) }]
            }));
            return { columns: ["frequency", name, current ? "P(V1)" : "P(Out)"], rows, plots };
          }
          return { ...info, compilation: { success: true, transfer: { type: "acResults", voltage: response(false), current: response(true) } } };
        }
        if (command.type === "temperature")
        {
          const index = info.text.indexOf(".dc V1");
          if (index >= 0)
          {
            return { ...info, selection: { start: index, end: index + 6 },
              compilation: { success: false, message: "Use DC Transfer Characteristic for this directive." } };
          }
          if (!command.settings && !info.text.includes(".dc TEMP"))
          {
            return { ...info, compilation: { success: true, transfer: { type: "temperatureSettings" } } };
          }
          if (command.settings && command.settings.points !== "3")
          {
            return { ...info, compilation: { success: false, message: "Number of points must be an integer between 2 and 100000" } };
          }
          if (command.settings && (command.settings.start !== "-30" || command.settings.end !== "70"))
          { throw new Error("Wrong temperature settings"); }
          const columns = ["TEMP", "V(In)", "V(Out)", "I(V1)"];
          const rows = [-30, 20, 70].map(t => {
            const current = 6 / (2000 + 10 * (t - 20));
            return [t, 6, 1000 * current, -current];
          });
          return { ...info, compilation: { success: true, transfer: { type: "temperatureResults", columns, rows } } };
        }
        if (command.type === "dcTransfer")
        {
          if (info.text.includes("pair(JS)"))
          {
            const columns = ["NMOS pair(JS)", "V(d) [NMOS pair(TNOM)=27]"];
            const rows = [[0, 2], [1, 2]];
            return { ...info, compilation: { success: true, transfer: { type: "results", columns, rows } } };
          }
          if (info.text.includes("pair(BETATCE)"))
          {
            const columns = ["NJF pair(BETATCE)", "V(d) [NJF pair(VTOTC)=0.002]"];
            const rows = [[-1, 2.5], [0, 2.5]];
            return { ...info, compilation: { success: true, transfer: { type: "results", columns, rows } } };
          }
          if (info.text.includes("amp(TRC1)"))
          {
            const columns = ["NPN amp(TRC1)", "V(c) [NPN amp(TREF)=27]"];
            const rows = [[0, 0.45], [0.002, 0.45]];
            return { ...info, compilation: { success: true, transfer: { type: "results", columns, rows } } };
          }
          if (info.text.includes("pair(EG)"))
          {
            const columns = ["D pair(EG)", "V(out) [D pair(TCV)=0.002]"];
            const rows = [[0.8, 0.6], [0.9, 0.6]];
            return { ...info, compilation: { success: true, transfer: { type: "results", columns, rows } } };
          }
          if (info.text.includes("sheet(RSH)"))
          {
            const primary = info.text.includes(".dc R sheet");
            const columns = primary ? ["R sheet(RSH)", "V(out) [TEMP=17]"] : ["I1", "V(out) [R sheet(RSH)=1000]"];
            const rows = primary ? [[50, 0.375], [100, 0.75]] : [[0, 0], [0.001, 7.5]];
            return { ...info, compilation: { success: true, transfer: { type: "results", columns, rows } } };
          }
          if (info.text.includes(".dc TEMP -43 57 50") || info.text.includes(".dc Vref 0 3 3 TEMP LIST -43 57"))
          {
            const gain = (t: number) => 1 / (2 + 0.001 * (t - 27));
            const primary = info.text.includes(".dc TEMP");
            const columns = primary ? ["TEMP", "V(Out)"] : ["Vref", "V(Out) [TEMP=-43]", "V(Out) [TEMP=57]"];
            const rows = primary ? [-43, 7, 57].map(t => [t, 3 * gain(t)]) : [0, 3].map(x => [x, x * gain(-43), x * gain(57)]);
            return { ...info, compilation: { success: true, transfer: { type: "results", columns, rows } } };
          }
          if (info.text.includes(".dc R1 1k 2k 1k R2 LIST 1k 2k"))
          {
            const columns = ["R1", "V(Out) [R2=1000]", "V(Out) [R2=2000]"];
            const rows = [1000, 2000].map(r => [r, 3000 / (r + 1000), 6000 / (r + 2000)]);
            return { ...info, compilation: { success: true, transfer: { type: "results", columns, rows } } };
          }
          if (!info.text.includes(".dc"))
          {
            if (!command.settings) { return { ...info, compilation: { success: true, transfer: { type: "settings", sources: ["Vref", "Iload", "R1", "R2", "TEMP"] } } }; }
            if (command.settings.main.points !== "51") { return { ...info, compilation: { success: false, message: "Invalid point count" } }; }
            if (command.settings.main.input !== "Vref" || command.settings.nested.input !== "Iload") { throw new Error("Missing sweep settings"); }
          }
          else if (command.settings || !info.text.includes(".dc Vref 0 5 0.1 Iload 0 2m 1m")) { throw new Error("Wrong directive"); }
          const loads = [0, 0.001, 0.002];
          const columns = ["Vref", ...loads.flatMap(i => ["V(In)", "V(Out)", "I(Vref)"].map(name => name + " [Iload=" + i + "]"))];
          const rows = Array.from({ length: 51 }, (_, n) =>
          {
            const x = n / 10;
            return [x, ...loads.flatMap(i => [x, x / 2 - 500 * i, -(x / 2 + 500 * i) / 1000])];
          });
          return { ...info, compilation: { success: true, transfer: { type: "results", columns, rows } } };
        }
        if (command.type === "acNodalVoltages")
        {
          if (command.frequency !== "2k" || !info.text.includes("AC 1 90")) { throw new Error("Wrong frequency or source"); }
          return { ...info, compilation: { success: true, message: "AC magnitudes and phase angles relative to node 0.",
            ac: { input: "2k", hertz: 2000 }, voltages: [{ node: "In", volts: 1, phaseDegrees: 90 },
              { node: "Out", volts: 0.5, phaseDegrees: 90 }, { node: "Null", volts: 0, phaseDegrees: 0 }] } };
        }
        if (command.type === "dcNodalVoltages")
        {
          if (!info.text.includes("Vref Top 0 -12m")) { throw new Error("Missing edited source"); }
          return { ...info, compilation: { success: true, message: "DC node voltages relative to node 0.",
            voltages: [{ node: "Top", volts: -12e-3 }, { node: "007", volts: -9e-3 }] } };
        }
        if (!info.text.includes("+ 3k")) { throw new Error("Correction missing"); }
        return { ...info, compilation: { success: true, message: "Compiled 3 devices, 0 models and 1 analysis request." } };
      }
    } });
  }, { empty: emptySnapshot });
  await page.goto("/");
  await page.getByRole("menuitem", { name: "Tools", exact: true }).click();
  await page.locator('[data-command-id="mnSPiceEditor"]').click();
});

test("Compile selects the source error and retries the corrected draft from the Analysis menu", async ({ page }) =>
{
  const source = page.getByLabel("Netlist source", { exact: true });
  await page.getByRole("button", { name: "Compile", exact: true }).click();
  await expect(page.getByText("Line 6 invalid number")).toBeVisible();
  expect(await source.evaluate((field: HTMLTextAreaElement) => field.value.slice(field.selectionStart, field.selectionEnd))).toBe("3e");
  await page.keyboard.insertText("3k");
  await expect(source).toHaveValue(/\+ 3k/);
  await page.getByLabel("Netlist Editor menu", { exact: true }).getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.locator('[data-command-id="MICompile"]').click();
  await expect(page.getByText(/Compiled 3 devices/)).toBeVisible();
  await expect(page.getByText("Line 6 invalid number")).toHaveCount(0);
  await expect(page.getByText("edited.cir *", { exact: true })).toBeVisible();
});


test("DC nodal voltages select errors, use the edited draft and disappear on further edits", async ({ page }) =>
{
  const source = page.getByLabel("Netlist source", { exact: true });
  const result = page.getByRole("table", { name: "DC voltages relative to node 0" });
  async function run()
  {
    await page.getByLabel("Netlist Editor menu", { exact: true }).getByRole("menuitem", { name: "Analysis", exact: true }).click();
    await page.locator('[data-command-id="MIDCAnalysis"]').hover();
    await page.locator('[data-command-id="MIDCCalculateNodalVoltages"]').click();
  }
  await run();
  await expect(page.getByText("Line 6 invalid number")).toBeVisible();
  expect(await source.evaluate((field: HTMLTextAreaElement) => field.value.slice(field.selectionStart, field.selectionEnd))).toBe("3e");
  await expect(result).toHaveCount(0);
  const draft = "Test\nVref Top 0 -12m\nR1 TOP 007 1k\nR2 007 0 3k\n.END";
  await source.fill(draft);
  await run();
  await expect(result.getByRole("rowheader", { name: "007" })).toBeVisible();
  await expect(result.getByRole("cell", { name: "-9 mV" })).toHaveAttribute("title", "-0.009 V");
  await expect(result.getByRole("cell", { name: "-12 mV" })).toBeVisible();
  await expect(page.getByText("edited.cir *", { exact: true })).toBeVisible();
  await expect(source).toHaveValue(draft);
  await page.getByRole("button", { name: "Close DC nodal voltages" }).click();
  await expect(result).toHaveCount(0);
  await run();
  await expect(result).toBeVisible();
  await source.fill(draft.replace("3k", "2k"));
  await expect(result).toHaveCount(0);
});

test("AC nodal voltages use the selected frequency and keep draft errors in the editor", async ({ page }) =>
{
  const source = page.getByLabel("Netlist source", { exact: true });
  const result = page.getByRole("table", { name: "AC voltages relative to node 0" });
  const dialog = page.getByRole("dialog", { name: "AC Nodal Voltages", exact: true });
  const field = dialog.getByRole("textbox");
  async function open()
  {
    await page.getByLabel("Netlist Editor menu", { exact: true }).getByRole("menuitem", { name: "Analysis", exact: true }).click();
    await page.locator('[data-command-id="MIACAnalysis"]').hover();
    await page.locator('[data-command-id="MIACCalculateNodalVoltages"]').click();
    await expect(dialog).toBeVisible();
  }
  await open();
  await field.fill("0");
  await field.press("Enter");
  await expect(dialog.getByRole("alert")).toContainText("greater than zero");
  await field.fill("2k");
  await field.press("Enter");
  await expect(dialog).toHaveCount(0);
  await expect(page.getByText("Line 6 invalid number")).toBeVisible();
  expect(await source.evaluate((field: HTMLTextAreaElement) => field.value.slice(field.selectionStart, field.selectionEnd))).toBe("3e");
  await expect(result).toHaveCount(0);
  const draft = "AC\nV1 In 0 AC 1 90\nR1 In Out 1k\nR2 Out 0 1k\nR3 Null 0 1k\n.END";
  await source.fill(draft);
  await open();
  await expect(field).toHaveValue("2k");
  await dialog.getByRole("button", { name: "OK" }).click();
  await expect(page.getByText("2 kHz", { exact: true })).toBeVisible();
  const output = result.getByRole("row").filter({ hasText: "Out" });
  await expect(output.getByRole("cell", { name: "500 mV" })).toBeVisible();
  await expect(output.getByRole("cell", { name: "90°" })).toBeVisible();
  await expect(result.getByTitle("Phase is undefined at zero magnitude")).toHaveText("—");
  await expect(source).toHaveValue(draft);
  await open();
  await field.fill("1234");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(result).toBeVisible();
  await source.fill(draft.replace("90", "0"));
  await expect(result).toHaveCount(0);
});

test("Temperature Analysis retries settings, keeps the draft, and routes only temperature axes", async ({ page }) =>
{
  const source = page.getByLabel("Netlist source", { exact: true });
  const dialog = page.getByRole("dialog", { name: "Temperature Analysis", exact: true });
  const run = async () =>
  {
    await page.getByLabel("Netlist Editor menu", { exact: true }).getByRole("menuitem", { name: "Analysis", exact: true }).click();
    await page.locator('[data-command-id="MIDCAnalysis"]').hover();
    await page.locator('[data-command-id="MITemperatureAnalysis"]').click();
  };
  const draft = "Temperature-sensitive divider\nV1 In 0 6\nRfilm In Out 1k TC1=10m DTEMP=7\nRload Out 0 1k\n.end";
  await source.fill(draft);
  await run();
  const start = dialog.getByLabel("Start temperature [C]");
  const end = dialog.getByLabel("End temperature [C]");
  const count = dialog.getByLabel("Number of points");
  await expect(start).toHaveValue("27");
  await start.fill("-30");
  await end.fill("70");
  await count.fill("1");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog.getByRole("alert")).toContainText("between 2 and 100000");
  await expect(start).toHaveValue("-30");
  await count.fill("3");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog.getByRole("img", { name: "Analysis curves" })).toBeVisible();
  await expect(dialog.getByRole("combobox")).toHaveValue("V(Out)");
  await dialog.getByRole("button", { name: "Table", exact: true }).click();
  const table = dialog.getByRole("table", { name: "Analysis values" });
  await expect(table.getByRole("columnheader", { name: "TEMP (°C)" })).toBeVisible();
  await expect(table.getByRole("row")).toHaveCount(4);
  await dialog.getByRole("combobox").selectOption("I(V1)");
  await expect(table.getByRole("columnheader", { name: "I(V1)" })).toBeVisible();
  await dialog.getByRole("button", { name: "Close", exact: true }).click();
  await expect(source).toHaveValue(draft);
  await run();
  await expect(start).toHaveValue("-30");
  await expect(count).toHaveValue("3");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await source.fill(draft.replace(".end", ".dc TEMP -30 70 50\n.end"));
  await run();
  await expect(dialog.getByText("3 samples · 1 curve")).toBeVisible();
  await dialog.getByRole("button", { name: "Close", exact: true }).click();
  await source.fill(draft.replace(".end", ".dc V1 0 6 1\n.end"));
  await run();
  await expect(page.getByText("Use DC Transfer Characteristic for this directive.")).toBeVisible();
  await expect(dialog).toHaveCount(0);
  expect(await source.evaluate((field: HTMLTextAreaElement) => field.value.slice(field.selectionStart, field.selectionEnd))).toBe(".dc V1");
});

test("DC transfer selects diagnostics, runs nested draft sweeps and switches curves and table", async ({ page }) =>
{
  const source = page.getByLabel("Netlist source", { exact: true });
  const result = page.getByRole("dialog", { name: "DC Transfer Characteristic", exact: true });
  async function run()
  {
    await page.getByLabel("Netlist Editor menu", { exact: true }).getByRole("menuitem", { name: "Analysis", exact: true }).click();
    await page.locator('[data-command-id="MIDCAnalysis"]').hover();
    await page.locator('[data-command-id="MIDCTransferCharacteristic"]').click();
  }
  await run();
  await expect(page.getByText("Line 6 invalid number")).toBeVisible();
  expect(await source.evaluate((field: HTMLTextAreaElement) => field.value.slice(field.selectionStart, field.selectionEnd))).toBe("3e");
  const divider = "Loaded divider\nVref In 0 DC 3\nR1 In Out 1k\nR2 Out 0 1k\nIload Out 0 DC 0\n";
  const draft = divider + ".dc Vref 0 5 0.1 Iload 0 2m 1m\n.end";
  await source.fill(draft);
  await run();
  await expect(result.getByRole("img", { name: "Analysis curves" })).toBeVisible();
  await expect(result.locator("polyline.curve-line")).toHaveCount(3);
  await expect(result.getByRole("combobox")).toHaveValue("V(Out)");
  await expect(result.getByText("Vref (V)", { exact: true })).toBeVisible();
  await expect(result.getByText("V(Out) (V)", { exact: true })).toBeVisible();
  await result.getByRole("button", { name: "Table", exact: true }).click();
  const values = result.getByRole("table", { name: "Analysis values" });
  await expect(values.getByRole("columnheader", { name: "V(Out) [Iload = 1 mA]" })).toBeVisible();
  await expect(values.locator("tbody tr").last().locator("td").last()).toHaveAttribute("title", "1.5");
  await result.getByRole("combobox").selectOption("I(Vref)");
  await expect(values.locator("tbody tr").last().locator("td").last()).toHaveAttribute("title", "-0.0035");
  await result.getByRole("button", { name: "Close", exact: true }).click();
  await expect(source).toHaveValue(draft);
  await source.fill(divider + ".end");
  await run();
  await expect(result.getByLabel("Input")).toHaveValue("Vref");
  await expect(result.getByLabel("Input").locator("option[value=R1]")).toHaveCount(1);
  await expect(result.getByLabel("Input").locator("option[value=TEMP]")).toHaveCount(1);
  await result.getByLabel("Number of points").fill("1");
  await result.getByRole("button", { name: "OK", exact: true }).click();
  await expect(result.getByRole("alert")).toHaveText("Invalid point count");
  await result.getByLabel("Number of points").fill("51");
  await result.getByRole("tab", { name: "Nested sweep" }).click();
  await result.getByLabel("Input").selectOption("Iload");
  await result.getByLabel("End value").fill("2m");
  await result.getByLabel("Number of points").fill("3");
  await result.getByRole("button", { name: "OK", exact: true }).click();
  await expect(result.locator("polyline.curve-line")).toHaveCount(3);
  await page.keyboard.press("Escape");
  await expect(result).toHaveCount(0);
  await expect(source).toHaveValue(divider + ".end");
  await source.fill(divider + ".dc R1 1k 2k 1k R2 LIST 1k 2k\n.end");
  await run();
  await expect(result.getByText("R1 (Ω)", { exact: true })).toBeVisible();
  await expect(result.locator("polyline.curve-line")).toHaveCount(2);
  await result.getByRole("button", { name: "Table", exact: true }).click();
  await expect(values.getByRole("columnheader", { name: "R1 (Ω)" })).toBeVisible();
  await expect(values.getByRole("columnheader", { name: "V(Out) [R2 = 2 kΩ]" })).toBeVisible();
  for (const directive of [".dc TEMP -43 57 50", ".dc Vref 0 3 3 TEMP LIST -43 57"])
  {
    await result.getByRole("button", { name: "Close", exact: true }).click();
    await source.fill(divider.replace("R1 In Out 1k", "R1 In Out 1k TC1=1m") + directive + "\n.end");
    await run();
    const primary = directive.startsWith(".dc TEMP");
    if (primary) { await expect(result.getByText("TEMP (°C)", { exact: true })).toBeVisible(); }
    await result.getByRole("button", { name: "Table", exact: true }).click();
    await expect(values.getByRole("columnheader", { name: primary ? "TEMP (°C)" : "V(Out) [TEMP = -43 °C]" })).toBeVisible();
  }
  await result.getByRole("button", { name: "Close", exact: true }).click();
  await source.fill("Diode\nI1 0 out 1m\nD1 out 0 pair\n.model pair D(EG=.8 BV=5 TCV=2m)\n.dc D pair(EG) .8 .9 .1 D pair(TCV) LIST 2m\n.end");
  await run();
  await result.getByRole("button", { name: "Table", exact: true }).click();
  await expect(values.getByRole("columnheader", { name: "D pair(EG) (eV)" })).toBeVisible();
  await expect(values.getByRole("columnheader", { name: "V(out) [D pair(TCV) = 2 mV/K]" })).toBeVisible();
  await result.getByRole("button", { name: "Close", exact: true }).click();
  await source.fill("Bipolar\nVC c 0 .45\nQ1 c c 0 amp TEMP=77\n.model amp NPN(TNOM=27 RC=10 TRC1=1m)\n.dc NPN amp(TRC1) 0 2m 2m NPN amp(TREF) LIST 27\n.end");
  await run();
  await result.getByRole("button", { name: "Table", exact: true }).click();
  await expect(values.getByRole("columnheader", { name: "NPN amp(TRC1) (K⁻¹)" })).toBeVisible();
  await expect(values.getByRole("columnheader", { name: "V(c) [NPN amp(TREF) = 27 °C]" })).toBeVisible();
  await result.getByRole("button", { name: "Close", exact: true }).click();
  await source.fill("JFET\nVD d 0 2.5\nJ1 d 0 0 pair TEMP=77\n.model pair NJF(VTOTC=2m BETATCE=-1)\n.dc NJF pair(BETATCE) -1 0 1 NJF pair(VTOTC) LIST 2m\n.end");
  await run();
  await result.getByRole("button", { name: "Table", exact: true }).click();
  await expect(values.getByRole("columnheader", { name: "NJF pair(BETATCE) (%/K)" })).toBeVisible();
  await expect(values.getByRole("columnheader", { name: "V(d) [NJF pair(VTOTC) = 2 mV/K]" })).toBeVisible();
  await result.getByRole("button", { name: "Close", exact: true }).click();
  await source.fill("MOS1\nVD d 0 2\nM1 d 0 0 0 pair TEMP=77\n.model pair NMOS(JS=0 TNOM=27)\n.dc NMOS pair(JS) 0 1 1 NMOS pair(TNOM) LIST 27\n.end");
  await run();
  await result.getByRole("button", { name: "Table", exact: true }).click();
  await expect(values.getByRole("columnheader", { name: "NMOS pair(JS) (A/m²)" })).toBeVisible();
  await expect(values.getByRole("columnheader", { name: "V(d) [NMOS pair(TNOM) = 27 °C]" })).toBeVisible();
  for (const directive of [".dc R sheet(RSH) 50 100 50 TEMP LIST 17", ".dc I1 0 1m 1m R sheet(RSH) LIST 1k"])
  {
    await result.getByRole("button", { name: "Close", exact: true }).click();
    await source.fill("Film\nI1 0 out 1m\nR1 out 0 sheet NRS=10 M=2 SCALE=1.5\n.model sheet R(RSH=100)\n" + directive + "\n.end");
    await run();
    const primary = directive.startsWith(".dc R");
    if (primary) { await expect(result.getByText("R sheet(RSH) (Ω/□)", { exact: true })).toBeVisible(); }
    await result.getByRole("button", { name: "Table", exact: true }).click();
    await expect(values.getByRole("columnheader", { name: primary ? "R sheet(RSH) (Ω/□)" : "V(out) [R sheet(RSH) = 1 kΩ/□]" })).toBeVisible();
  }
});

test("AC transfer plots a draft, pages signed current phasors and retries dialog settings", async ({ page }) =>
{
  const source = page.getByLabel("Netlist source", { exact: true });
  const result = page.getByRole("dialog", { name: "AC Transfer Characteristic", exact: true });
  async function run()
  {
    await page.getByLabel("Netlist Editor menu", { exact: true }).getByRole("menuitem", { name: "Analysis", exact: true }).click();
    await page.locator('[data-command-id="MIACAnalysis"]').hover();
    await page.locator('[data-command-id="MIACTransferCharacteristic"]').click();
  }
  await run();
  await expect(page.getByText("Line 6 invalid number")).toBeVisible();
  const rc = "Low pass\nV1 In 0 AC 1\nR1 In Out 1k\nC1 Out 0 1u\n";
  await source.fill(rc + ".ac DEC 120 10 100k\n.end");
  await run();
  await expect(result.getByRole("img", { name: "Bode amplitude" })).toBeVisible();
  await expect(result.getByRole("img", { name: "Phase" })).toBeVisible();
  await expect(result.getByText("Amplitude [dBV]", { exact: true })).toBeVisible();
  await expect(result.getByRole("img", { name: "Bode amplitude" }).getByText("1 kHz", { exact: true })).toBeVisible();
  await result.getByRole("combobox").selectOption("current");
  await expect(result.getByText("Amplitude [dB re 1 A]", { exact: true })).toBeVisible();
  await expect(result.getByText("Bode amplitude uses 1 A as its reference.")).toBeVisible();
  await expect(result.getByText(/uses 1 V/)).toHaveCount(0);
  await result.getByRole("button", { name: "Table", exact: true }).click();
  const values = result.getByRole("table", { name: "Analysis values" });
  await expect(values.getByRole("columnheader", { name: "Phase I(V1) [°]" })).toBeVisible();
  await result.getByLabel("Next analysis rows").click();
  await expect(values.locator("tbody tr")).toHaveCount(21);
  await expect(values.locator("tbody tr").last().locator("td").first()).toHaveAttribute("title", "100000");
  await page.keyboard.press("Escape");
  await source.fill(rc + ".end");
  await run();
  await result.getByLabel("Number of points").fill("0");
  await result.getByRole("button", { name: "OK", exact: true }).click();
  await expect(result.getByRole("alert")).toHaveText("Invalid point count");
  await result.getByLabel("Number of points").fill("121");
  await result.getByLabel("End frequency").fill("100k");
  await result.getByLabel("Ampl & Phase (Bode)").uncheck();
  await result.getByRole("button", { name: "OK", exact: true }).click();
  await expect(result.getByRole("button", { name: "Curves" })).toBeDisabled();
  await expect(values.getByRole("columnheader", { name: "V(Out) [V]" })).toBeVisible();
  await result.getByRole("button", { name: "Close", exact: true }).click();
  await expect(source).toHaveValue(rc + ".end");
});

test("Transient integrates the edited deck, switches units and keeps settings across a rejected run", async ({ page }) =>
{
  const source = page.getByLabel("Netlist source", { exact: true });
  const result = page.getByRole("dialog", { name: "Transient Analysis", exact: true });
  async function run()
  {
    await page.getByLabel("Netlist Editor menu", { exact: true }).getByRole("menuitem", { name: "Analysis", exact: true }).click();
    await page.locator('[data-command-id="MITransient"]').click();
  }
  await run();
  await expect(page.getByText("Line 6 invalid number")).toBeVisible();
  const rc = "Charge\nVdrive In 0 PWL(0 5 1m 5)\nR1 In Out 1k\nC1 Out 0 1u IC=2\n";
  await source.fill(rc + ".tran 1u 1m UIC\n.end");
  await run();
  await expect(result.getByRole("img", { name: "Analysis curves" })).toBeVisible();
  await expect(result.getByText("Time [ms]", { exact: true })).toBeVisible();
  await expect(result.getByText("Voltage [V]", { exact: true })).toBeVisible();
  await expect(result.getByRole("checkbox", { name: "V(Vdrive) · excitation", exact: true })).toBeVisible();
  await result.getByRole("combobox").selectOption("Currents");
  await expect(result.getByText("Current [mA]", { exact: true })).toBeVisible();
  await result.getByRole("button", { name: "Table", exact: true }).click();
  const values = result.getByRole("table", { name: "Analysis values" });
  await expect(result.getByText("Table units · Time [s] · Currents [A]")).toBeVisible();
  await expect(values.getByRole("columnheader", { name: "I(Vdrive)" })).toBeVisible();
  await expect(values.locator("tbody tr").first().locator("td").last()).toHaveAttribute("title", "-0.003");
  await result.getByLabel("Next analysis rows").click();
  await expect(result.getByText("Rows 101–200 of 1001")).toBeVisible();
  await page.keyboard.press("Escape");
  await source.fill(rc + ".end");
  await run();
  await result.getByLabel("End display").fill("0");
  await result.getByLabel("Maximum time step").fill("1u");
  await result.getByLabel("Use initial conditions").check();
  await result.getByLabel("Draw excitation").uncheck();
  await result.getByLabel("Integration method").selectOption("gear");
  await result.getByLabel("Integration order").selectOption("3");
  await result.getByRole("button", { name: "OK", exact: true }).click();
  await expect(result.getByRole("alert")).toHaveText("Invalid end time");
  await result.getByLabel("End display").fill("1m");
  await result.getByRole("button", { name: "OK", exact: true }).click();
  await expect(result.getByRole("img", { name: "Analysis curves" })).toBeVisible();
  await expect(result.getByText("V(Vdrive) · excitation", { exact: true })).toHaveCount(0);
  await result.getByRole("button", { name: "Close", exact: true }).click();
  await expect(source).toHaveValue(rc + ".end");
});

test("ERC navigates source tokens and clears results on edits and recheck", async ({ page }) =>
{
  const source = page.getByLabel("Netlist source", { exact: true });
  const result = page.getByRole("complementary", { name: "Electrical rules check" });
  const selected = () => source.evaluate((field: HTMLTextAreaElement) => field.value.slice(field.selectionStart, field.selectionEnd));
  const run = async () =>
  {
    await page.getByLabel("Netlist Editor menu", { exact: true }).getByRole("menuitem", { name: "Analysis", exact: true }).click();
    await page.locator('[data-command-id="MIERC"]').click();
  };
  await run();
  await expect(page.getByText("Line 6 invalid number")).toBeVisible();
  expect(await selected()).toBe("3e");
  await source.fill("Pair \u{1f600}\n* \u03a9 note\nV1 Bus 0 1\nR1 bus 0 1k\n.end");
  await run();
  await expect(result.getByText("Incompatible pins: V1.1 and R1.1")).toBeVisible();
  await expect(page.getByText("Electrical rules check complete: 1 error, 0 warnings")).toBeVisible();
  await result.getByRole("button", { name: "Line 4, col 4" }).click();
  expect(await selected()).toBe("bus");
  await result.getByRole("button", { name: "Line 3, col 4" }).click();
  expect(await selected()).toBe("Bus");
  await source.fill("Load\nR1 out 0 1k\nV1 out 0 1\n.end");
  await expect(result).toHaveCount(0);
  await run();
  await expect(page.getByText("Electrical rules check complete: 0 errors, 0 warnings")).toBeVisible();
  await expect(result).toHaveCount(0);
});

test("Noise Analysis retries a draft, keeps output noise and shows undefined input at zero gain", async ({ page }) =>
{
  const result = page.getByRole("dialog", { name: "Noise Analysis", exact: true });
  async function run()
  {
    await page.getByLabel("Netlist Editor menu", { exact: true }).getByRole("menuitem", { name: "Analysis", exact: true }).click();
    await page.locator('[data-command-id="MINoiseAnalysis"]').click();
  }
  await run();
  await expect(page.getByText("Line 6 invalid number")).toBeVisible();
  await page.getByLabel("Netlist source", { exact: true }).fill("Isolated\nI1 0 a 1m\nR1 a 0 1k\nR2 out 0 1k\n.noise V(out) I1 lin 2 10 20\n.end");
  await run();
  await expect(result.getByRole("img", { name: "Output" })).toBeVisible();
  await expect(result.getByText("Input noise is undefined at zero gain.")).toBeVisible();
  await result.getByRole("combobox").selectOption("2");
  await expect(result.getByText("No input-referred spectrum at zero gain.")).toBeVisible();
  await result.getByRole("button", { name: "Table" }).click();
  await expect(result.getByText("Undefined", { exact: true })).toHaveCount(2);
  await result.getByRole("combobox").selectOption("5");
  await expect(result.getByText("4 nV/√Hz")).toHaveCount(2);
  await result.getByRole("button", { name: "Close", exact: true }).click();
  await expect(result).toHaveCount(0);
});

test("Set Parameters edits the active draft, allows validation retry and leaves cancelled edits alone", async ({ page }) =>
{
  const source = page.getByLabel("Netlist source", { exact: true });
  const draft = "Test\nV1 a 0 1\nR1 a 0 1k\n.tran 1u 1m UIC\n.end\n";
  await source.fill(draft);
  const dialog = page.getByRole("dialog", { name: "Set Parameters", exact: true });
  const open = async () =>
  {
    await page.getByLabel("Netlist Editor menu", { exact: true }).getByRole("menuitem", { name: "Analysis", exact: true }).click();
    await page.locator('[data-command-id="MISetParameters"]').click();
    await expect(dialog.locator(".dialog-field")).toHaveCount(45);
    await expect(dialog).toContainText("Simulation supports TEMP, TNOM, GMIN, ABSTOL, VNTOL, RELTOL, PIVREL, PIVTOL, ITL1, ITL2, ITL4, CHGTOL and TRTOL on .OPTIONS.");
  };
  await open();
  const field = dialog.getByLabel(".TRAN · Maximum time step [s]");
  await field.fill("-1");
  await dialog.getByRole("button", { name: "OK" }).click();
  await expect(dialog.getByRole("alert")).toContainText("Invalid maximum time step");
  await expect(source).toHaveValue(draft);
  await field.fill("100n");
  await dialog.getByRole("button", { name: "OK" }).click();
  await expect(dialog).toBeHidden();
  const updated = draft.replace("1u 1m", "1u 1m 0 1e-7");
  await expect(source).toHaveValue(updated);
  await open();
  await field.fill("2m");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(dialog).toBeHidden();
  await expect(source).toHaveValue(updated);
});

test("Transient marks unbounded samples and leaves a gap in both curve families", async ({ page }) =>
{
  const result = page.getByRole("dialog", { name: "Transient Analysis", exact: true });
  await page.getByLabel("Netlist source", { exact: true }).fill("Diffusive cable\nVin a 0 PULSE(0 1 2u 0 0 5u 10u)\nO1 a 0 b 0 cab\n.model cab LTRA(R=50 C=20n LEN=1)\n.tran 1u 4u\n.end");
  await page.getByLabel("Netlist Editor menu", { exact: true }).getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.locator('[data-command-id="MITransient"]').click();
  await expect(result.getByRole("status")).toContainText(/unbounded at 2\s*[µμu]s/);
  const curves = result.locator("polyline.curve-line");
  await expect(curves).toHaveCount(2);
  await result.getByRole("combobox").selectOption("Currents");
  await expect(curves).toHaveCount(2);
  await result.getByRole("button", { name: "Table", exact: true }).click();
  const rows = result.getByRole("table", { name: "Analysis values" }).locator("tbody tr");
  await expect(rows).toHaveCount(4);
  await expect(rows.nth(2).locator("td").first()).toHaveAttribute("title", "0.000003");
});
