import { expect, test } from "@playwright/test";
import { join } from "node:path";
import { mockTauri } from "./fixtures/tauri";
import type { Page } from "@playwright/test";
import tauriConfig from "../src-tauri/tauri.conf.json" with { type: "json" };
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot } from "../src/types";
import type { ComponentProperties, Edit, GeneratorSignal, PulseDraft, PulseRow, Snapshot, StorageStartup } from "../src/types";

async function start(page: Page, mode = "single")
{
  await mockTauri(page, ({ empty, analysis, mode }) =>
  {
    const state: Snapshot = { ...empty, interactiveOwner: "document-1:[]", parts: [{ id: 1, kind: "R", label: "R1", value: "1k", at: { x: 10, y: 10 }, rotation: "None",
      mirrored: false, hidden: false, locked: mode === "locked", pins: [{ name: "1", offset: { x: 0, y: 0 } }] }], selected: mode === "none" ? [] : [1] };
    if (mode === "multiple") { state.parts.push({ ...state.parts[0], id: 2, label: "R2" }); state.selected.push(2); }
    if (mode === "read-only") { state.access = "inspect"; }
    if (mode === "diode") { Object.assign(state.parts[0], { kind: "D", label: "D1", value: "" }); }
    if (mode === "legacy-passive" || mode === "unsupported-native")
    {
      state.format = "tsc";
      Object.assign(state.parts[0], mode === "legacy-passive"
        ? { kind: "R", label: "R1", value: "300" } : { kind: "Voltmeter", label: "VM1", value: "" });
    }
    if (mode === "track")
    {
      Object.assign(state.parts[0], { kind: "Variable", label: "RV1", value: "1k 40%",
        catalogue: { name: "Variable", catalogue: "example.kicad_sym", category: "Passive", maker: "", kind: "Model",
          symbol: { Default: "POT" }, model_pins: ["1", "2", "3"] } });
    }
    if (mode === "impedance" || mode === "unsupported-meter")
    {
      state.format = "tsc";
      Object.assign(state.parts[0], { kind: "ImpedanceMeter", label: "ZM1", value: mode === "impedance" ? "1000" : "" });
    }
    if (mode === "digital-switch")
    {
      state.format = "tsc";
      Object.assign(state.parts[0], { kind: "HighLowSwitch", label: "U1_D1", value: "" });
    }
    if (mode === "native-ground")
    {
      state.format = "tsc";
      Object.assign(state.parts[0], { kind: "GND", label: "GND1" });
      state.symbols.push({ id: 1, class: 0x203, name: "Ground", available: false,
        bounds: { left: 0, top: 0, right: 0, bottom: 0 }, primitives: [], notices: [] });
    }
    let beforeEdit: Snapshot["parts"][number] | undefined;
    let generatorSignal: GeneratorSignal | undefined;
    let storageStartup: StorageStartup | undefined;
    let fault: ComponentProperties["fault"] = mode === "storage" ? "normal" : undefined;
    let bomParameters: ComponentProperties["bom_parameters"];
    if (mode === "bom")
    {
      state.format = "tsc";
      fault = "normal";
      bomParameters = ["Northwind Components", "RN-1K-0603", "1%", "0603"];
    }
    let digitalPulse: PulseDraft | undefined;
    if (mode === "digital-pulse" || mode === "unsupported-pulse")
    {
      state.format = "tsc";
      Object.assign(state.parts[0], { kind: "PSG", label: "PSG0", value: "" });
      if (mode === "digital-pulse") { digitalPulse = { rows: [{ time: "0", level: "low" }, { time: "400u", level: "high" }], repeatFrom: 0 }; }
    }
    if (mode === "storage" || mode === "legacy-storage")
    {
      state.format = "tsc";
      const legacy = mode === "legacy-storage";
      Object.assign(state.parts[0], legacy
        ? { kind: "L", label: "L1", value: "0.001" }
        : { kind: "ChargedCapacitor", label: "C1", value: "1u" });
      storageStartup = { enabled: true, value: legacy ? "0.005" : "6" };
    }
    if (["generator", "current-generator", "program", "wav-playback", "manual-font"].includes(mode))
    {
      state.format = "tsc";
      Object.assign(state.parts[0], { kind: mode === "current-generator" ? "IG" : "VG", label: "Drive", value: "0" });
      generatorSignal = mode === "wav-playback"
        ? { kind: "wav", values: ["<embedded>", "1", "0", "0", "0", "1"] }
        : mode === "program"
        ? { kind: "program", values: ["Function Signal(t);\nBegin\n  Signal := sin(2*pi*50000*t);\nEnd;", "0.00002", "100"] }
        : { kind: "sine", values: ["1", "200", "-90"] };
    }
    const calls: { command: string; args: Record<string, unknown> }[] = [];
    Object.assign(window, { isTauri: true, __propertyCalls: calls, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      calls.push({ command, args });
      if (command === "analysis_status") { return analysis; }
      if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
      if (command === "edit")
      {
        const edit = args.edit as Edit;
        if (edit.type === "componentPlacement" || edit.type === "componentReference")
        {
          beforeEdit = structuredClone(state.parts[0]);
          if (edit.type === "componentPlacement") { Object.assign(state.parts[0], { at: edit.at, rotation: edit.rotation }); }
          else { state.parts[0].label = edit.label; }
          state.canUndo = true;
        }
        if (edit.type === "undo" && beforeEdit)
        {
          state.parts[0] = beforeEdit;
          state.canUndo = false;
        }
      }
      if (command === "component_properties")
      {
        const value_editor = mode === "diode" ? { kind: "diodeModel" }
          : mode === "track" ? { kind: "potentiometer", resistance: "1k", wiper: "40" }
          : mode === "legacy-passive" ? { kind: "numericPassive" }
          : mode === "unsupported-native" ? { kind: "readOnly" } : { kind: "plain" };
        return { session: "owned-session", part: structuredClone(state.parts[0]), generator_signal: generatorSignal,
          value_editor, fault, bom_parameters: structuredClone(bomParameters),
          impedance_frequency_editable: mode === "impedance" ? true : mode === "unsupported-meter" ? false : undefined,
          storage_startup: storageStartup, storage_startup_can_disable: mode === "legacy-storage" ? false : undefined,
          switch_high: mode === "digital-switch" ? true : undefined,
          digital_pulse: structuredClone(digitalPulse), digital_pulse_error: mode === "unsupported-pulse" ? "unsupported digital pulse mode" : undefined };
      }
      if (command === "pwl_signal_options")
      {
        const text = String(args.text);
        const explicitRepeat = text.includes("REPEAT FOREVER");
        const scales = args.scales as [string, string] | null;
        if (!scales)
        {
          return { text, explicitRepeat, scales: [text.match(/TIME_SCALE_FACTOR=(\S+)/)?.[1] ?? "1",
            text.match(/VALUE_SCALE_FACTOR=(\S+)/)?.[1] ?? "1"] };
        }
        if (!(Number(scales[0]) > 0)) { throw new Error("TIME_SCALE_FACTOR must be positive"); }
        if (!Number.isFinite(Number(scales[1]))) { throw new Error("invalid VALUE_SCALE_FACTOR"); }
        const body = text.replace(/^(TIME|VALUE)_SCALE_FACTOR=.*\n/gm, "");
        return { text: "TIME_SCALE_FACTOR=" + scales[0] + "\nVALUE_SCALE_FACTOR=" + scales[1] + "\n" + body, scales, explicitRepeat };
      }
      if (command === "interpreter_symbols")
      {
        return [
          { name: "DriveA", origin: "Amplitude", value: 1 },
          { name: "Drivew", origin: "Angular frequency (rad/s)", value: 400 * Math.PI },
        ];
      }
      if (command === "test_interpreter_signal")
      {
        if (args.source === "broken") { throw new Error("Define Function Signal(t)."); }
        const { start, end, subdivisions } = args as { start: number; end: number; subdivisions: number };
        return Array.from({ length: subdivisions + 1 }, (_, index) =>
        {
          const time = start + (end - start) * index / subdivisions;
          return [time, Math.sin(2 * Math.PI * 1000 * time)];
        });
      }
      if (command === "preview_component_signal")
      {
        const signal = args.generatorSignal as GeneratorSignal;
        if (signal.kind === "program")
        {
          const [source, duration, count] = signal.values;
          if (source === "broken") { throw new Error("Drive: define Function Signal(t)."); }
          const subdivisions = Number(count);
          if (!Number.isInteger(subdivisions) || subdivisions < 1)
          {
            throw new Error("Drive: Signal(t) preview subdivisions must be a positive 32-bit integer.");
          }
          const frequency = source.includes("50000") ? 50000 : 1000;
          const points = Array.from({ length: subdivisions + 1 }, (_, index) =>
          {
            const time = Number(duration) * index / subdivisions;
            return [time, Number(args.bias) + Math.sin(2 * Math.PI * frequency * time)];
          });
          return { unit: mode === "current-generator" ? "A" : "V", points };
        }
        if (signal.kind === "piecewiseLinear")
        {
          if (signal.values[0].includes("missing")) { throw new Error("Cannot read FILE missing.pwl"); }
          if (signal.values[0].startsWith("TIME_SCALE_FACTOR=3\nVALUE_SCALE_FACTOR=-2\n"))
          {
            return { unit: "V", points: [[0, 0], [0.003, -4], [0.006, 0]] };
          }
          return { unit: "V", points: [[0, 0], [0.001, 2], [0.002, 0]] };
        }
        if (signal.kind === "wav")
        {
          if (!signal.values[0]) { throw new Error("Choose a WAV file"); }
          const level = Number(signal.values[1]) * (signal.values[2] === "2" ? 1 : 0.5);
          return { unit: "V", wav_channels: 2, points: [[0, 0], [0.001, level], [0.002, 0]] };
        }
        if (signal.kind === "noise")
        {
          if (signal.values[1] === "1") { throw new Error("The native noise smoothing filter is not supported"); }
          const level = Number(signal.values[2].replace(/u$/, "e-6"));
          if (level < 0) { throw new Error("The noise RMS level must be nonnegative"); }
          return { unit: "V", points: [[0, 0], [0.001, level], [0.002, -level]] };
        }
        if (signal.values[0] === "bad") { throw new Error("The amplitude is invalid."); }
        if (signal.values[0] === "old")
        {
          await new Promise<void>((resolve) => Object.assign(window, { __releaseSignalPreview: resolve }));
          throw new Error("An older amplitude is invalid.");
        }
        return { unit: mode === "current-generator" ? "A" : "V", points: [[0, 0], [0.005, Number(signal.values[0])], [0.01, 0]] };
      }
      if (command === "open_psg_file")
      {
        const attempt = calls.filter((call) => call.command === command).length;
        if (attempt === 2) { return null; }
        if (attempt === 3) { throw new Error("Row 2: invalid pulse level: HighZZ."); }
        return { name: "Example.PSG", rows: [{ time: "0", level: "high" }, { time: "250u", level: "low" }] };
      }
      if (command === "save_psg_file")
      {
        if ((args.rows as PulseRow[]).at(-1)?.time === "0") { throw new Error("Row 3: enter a later time."); }
        return calls.filter((call) => call.command === command).length === 2 ? null : "new.psg";
      }
      if (command === "choose_axis_font")
      {
        if (mode === "manual-font") { throw new Error("System font picker unavailable."); }
        if (calls.filter(call => call.command === command).length > 1) { return null; }
        return { family: "Courier New", sizePoints: 15, bold: true, italic: true, underline: true, strikeout: true, color: "#bca041" };
      }
      if (command === "open_pwl_signal") { return { name: "generator.pwl", text: "0 0\n1m 2\n2m 0\n" }; }
      if (command === "save_pwl_signal") { return args.saveAs ? "new-waveform.pwl" : "generator.pwl"; }
      if (command === "open_wav_signal")
      {
        const attempt = calls.filter((call) => call.command === command).length;
        if (mode === "wav-playback")
        {
          if (attempt === 3) { return null; }
          return { path: attempt === 1 ? "deferred.wav" : "linked.wav", absolute: false };
        }
        if (attempt === 1) { throw new Error("Cannot open WAV file bad.wav"); }
        return { path: "drive.wav", absolute: false };
      }
      if (command === "read_wav_signal_audio")
      {
        if (args.path === "deferred.wav")
        {
          await new Promise<void>((resolve) => Object.assign(window, { __releaseWavAudio: resolve }));
        }
        const rate = 8000;
        const channels = 2;
        const size = rate * 10 * channels * 2;
        const bytes = new ArrayBuffer(44 + size);
        const wav = new DataView(bytes);
        const chunk = (offset: number, tag: string) =>
        {
          for (let index = 0; index < tag.length; index += 1) { wav.setUint8(offset + index, tag.charCodeAt(index)); }
        };
        chunk(0, "RIFF"); wav.setUint32(4, bytes.byteLength - 8, true);
        chunk(8, "WAVEfmt "); wav.setUint32(16, 16, true);
        wav.setUint16(20, 1, true); wav.setUint16(22, channels, true);
        wav.setUint32(24, rate, true); wav.setUint32(28, rate * channels * 2, true);
        wav.setUint16(32, channels * 2, true); wav.setUint16(34, 16, true);
        chunk(36, "data"); wav.setUint32(40, size, true);
        for (let frame = 0; frame < rate * 10; frame += 1)
        {
          const sample = Math.round(2000 * Math.sin(frame * 2 * Math.PI * 440 / rate));
          wav.setInt16(44 + frame * 4, sample, true);
          wav.setInt16(46 + frame * 4, -sample, true);
        }
        return bytes;
      }
      if (command === "convert_wav_signal_path")
      {
        if (Reflect.get(window, "__noWavBase")) { throw new Error("A relative WAV path needs the circuit directory."); }
        return args.absolute ? "C:\\Circuit\\drive.wav" : "drive.wav";
      }
      if (command === "apply_component_properties")
      {
        if (args.value === "bad") { throw new Error("Owned value is invalid."); }
        const draft = args.digitalPulse as PulseDraft | undefined;
        if (draft?.rows[1]?.time === "-1u") { throw new Error("Row 2: enter a non-negative time."); }
        digitalPulse = draft ?? digitalPulse;
        state.parts[0].label = args.label as string; state.parts[0].value = args.value as string;
        generatorSignal = args.generatorSignal as GeneratorSignal | undefined ?? generatorSignal;
        storageStartup = args.storageStartup as StorageStartup | undefined ?? storageStartup;
        if (args.fault !== undefined) { fault = args.fault as ComponentProperties["fault"]; }
        if (args.bomParameters !== undefined) { bomParameters = args.bomParameters as ComponentProperties["bom_parameters"]; }
        state.modified = true; state.canUndo = true;
      }
      return structuredClone(state);
    } } });
  }, { empty: emptySnapshot, analysis: emptyAnalysis, mode });
  if (mode === "wav-playback")
  {
    const packaged = "http://127.0.0.1:1422/";
    await page.route(packaged, async (route) =>
    {
      const response = await route.fetch();
      await route.fulfill({ response, headers: { ...response.headers(), "content-security-policy": tauriConfig.app.security.csp } });
    });
    await page.goto(packaged);
  }
  else { await page.goto("/"); }
}

async function calls(page: Page)
{
  return page.evaluate(() => (window as unknown as { __propertyCalls: { command: string; args: Record<string, unknown> }[] }).__propertyCalls);
}

test("impedance meter test frequency supports keyboard cancellation and submission", async ({ page }) =>
{
  await start(page, "impedance");
  const command = page.getByRole("button", { name: "Edit component properties" });
  const dialog = page.getByRole("dialog", { name: "Properties of ImpedanceMeter" });
  const field = dialog.getByLabel("Test frequency (Hz)");
  await command.click();
  await expect(field).toHaveValue("1000");
  await field.fill("120");
  await field.press("Escape");
  await expect(dialog).not.toBeVisible();
  await command.click();
  await expect(field).toHaveValue("1000");
  await field.fill("50");
  await field.press("Enter");
  await expect(dialog).not.toBeVisible();
  const edits = (await calls(page)).filter(({ command }) => command === "apply_component_properties");
  expect(edits).toHaveLength(1);
  expect(edits[0].args).toMatchObject({ label: "ZM1", value: "50" });
});

test("unrecognized impedance meter layouts allow only label changes", async ({ page }) =>
{
  await start(page, "unsupported-meter");
  await page.getByRole("button", { name: "Edit component properties" }).click();
  const dialog = page.getByRole("dialog", { name: "Properties of ImpedanceMeter" });
  await expect(dialog.getByRole("status")).toContainText("Test frequency unavailable");
  await expect(dialog.getByRole("textbox")).toHaveCount(1);
  await expect(dialog.getByLabel("Label")).toBeEditable();
});

test("digital pulse rows support cancel, correction and one combined edit with the label", async ({ page }) =>
{
  await start(page, "digital-pulse");
  const command = page.getByRole("button", { name: "Edit component properties" });
  const dialog = page.getByRole("dialog", { name: "Properties of PSG" });
  const ok = dialog.getByRole("button", { name: "OK", exact: true });
  const time = (index: number) => dialog.getByLabel(`Time for row ${index}`);
  const level = (index: number) => dialog.getByLabel(`Level for row ${index}`);
  const applies = async () => (await calls(page)).filter(({ command }) => command === "apply_component_properties");
  await command.click();
  await expect(dialog.getByLabel("Value")).toHaveCount(0);
  await expect(time(1)).not.toBeEditable();
  await expect(dialog.getByRole("button", { name: "Remove row 1" })).toBeDisabled();
  await level(1).selectOption("high");
  await dialog.getByRole("button", { name: "Remove row 2" }).click();
  await expect(level(1)).toBeFocused();
  await expect(time(2)).toHaveCount(0);
  await dialog.getByRole("button", { name: "Cancel" }).click();
  expect(await applies()).toEqual([]);
  await command.click();
  await expect(level(1)).toHaveValue("low");
  await expect(time(2)).toHaveValue("400u");
  await dialog.getByLabel("Label", { exact: true }).fill("InputB");
  await dialog.getByRole("button", { name: "Insert after row 1" }).press("Enter");
  await expect(time(2)).toBeFocused();
  await expect(level(2)).toHaveValue("high");
  await expect(time(3)).toHaveValue("400u");
  await time(2).fill("-1u");
  await time(3).fill("0.5m");
  await level(3).selectOption("low");
  await ok.click();
  await expect(dialog.getByRole("alert")).toContainText("Row 2");
  await expect(time(3)).toHaveValue("0.5m");
  await time(2).fill("300u");
  await expect(dialog.getByRole("alert")).toHaveCount(0);
  await ok.click();
  await expect(dialog).toHaveCount(0);
  expect((await applies()).at(-1)?.args).toEqual({ session: "owned-session", label: "InputB", value: "",
    digitalPulse: { rows: [{ time: "0", level: "low" }, { time: "300u", level: "high" }, { time: "0.5m", level: "low" }], repeatFrom: 0 } });
  await command.click();
  await expect(time(2)).toHaveValue("300u");
  await expect(level(3)).toHaveValue("low");
  await ok.click();
  await expect(dialog).toHaveCount(0);
  expect((await applies()).at(-1)?.args).toEqual({ session: "owned-session", label: "InputB", value: "" });
});

test("nonrepeating pulses keep both levels at one instant in the entered order", async ({ page }) =>
{
  await start(page, "digital-pulse");
  const command = page.getByRole("button", { name: "Edit component properties" });
  await command.click();
  const dialog = page.getByRole("dialog", { name: "Properties of PSG" });
  await expect(dialog).toContainText("the last level applies");
  await dialog.getByRole("button", { name: "Insert after row 2" }).click();
  await dialog.getByLabel("Time for row 2").fill("10n");
  await dialog.getByLabel("Time for row 3").fill("10n");
  await dialog.getByLabel("Level for row 3").selectOption("low");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect((await calls(page)).find(({ command }) => command === "apply_component_properties")?.args.digitalPulse)
    .toEqual({ rows: [{ time: "0", level: "low" }, { time: "10n", level: "high" }, { time: "10n", level: "low" }], repeatFrom: 0 });
  await command.click();
  await expect(dialog.getByLabel("Time for row 3")).toHaveValue("10n");
  await expect(dialog.getByLabel("Level for row 2")).toHaveValue("high");
  await expect(dialog.getByLabel("Level for row 3")).toHaveValue("low");
});

test("digital pulse unknown and released levels survive save, reopen and cancel", async ({ page }) =>
{
  await start(page, "digital-pulse");
  const edit = page.getByRole("button", { name: "Edit component properties" });
  const dialog = page.getByRole("dialog", { name: "Properties of PSG" });
  const level = (row: number) => dialog.getByLabel(`Level for row ${row}`);
  const action = (name: string) => dialog.getByRole("button", { name, exact: true });
  await edit.click();
  await level(1).selectOption({ label: "HighZ (Z)" });
  await level(2).selectOption({ label: "Dontcare (X)" });
  const rows = [{ time: "0", level: "highImpedance" }, { time: "400u", level: "dontCare" }];
  await action("Save As…").click();
  expect(await calls(page)).toContainEqual({ command: "save_psg_file", args: { session: "owned-session", rows } });
  await action("OK").click();
  await expect(dialog).toHaveCount(0);
  expect((await calls(page)).find(({ command }) => command === "apply_component_properties")?.args.digitalPulse)
    .toEqual({ rows, repeatFrom: 0 });
  await edit.click();
  await expect(level(1)).toHaveValue("highImpedance");
  await expect(level(2)).toHaveValue("dontCare");
  await action("Clear").click();
  await action("Cancel").click();
  await edit.click();
  await expect(level(1)).toHaveValue("highImpedance");
  await expect(level(2)).toHaveValue("dontCare");
});

test("digital pulse repeat validates the retained row and updates the circuit only on OK", async function pulseRepeat({ page })
{
  await start(page, "digital-pulse");
  const edit = page.getByRole("button", { name: "Edit component properties" });
  const dialog = page.getByRole("dialog", { name: "Properties of PSG" });
  const action = (name: string) => dialog.getByRole("button", { name, exact: true });
  const repeat = dialog.getByRole("checkbox", { name: "Repeat" });
  const from = dialog.getByLabel("Repeat from row");
  const applies = async () => (await calls(page)).filter(({ command }) => command === "apply_component_properties");
  await edit.click();
  await expect(repeat).not.toBeChecked();
  await expect(from).toBeDisabled();
  await repeat.check();
  for (const invalid of ["", "0", "1.5", "-1", "abc", "2", "9999999999"])
  {
    await from.fill(invalid);
    await action("OK").click();
    await expect(dialog.getByRole("alert")).toContainText("Repeat from row");
  }
  await from.fill("2");
  await action("Add New").click();
  await action("Remove Last").click();
  await expect(from).toHaveValue("2");
  await action("Clear").click();
  await action("Load…").click();
  await action("Save As…").click();
  await expect(from).toHaveValue("2");
  await action("OK").click();
  await expect(dialog.getByRole("alert")).toContainText("Repeat from row");
  await action("Add New").click();
  await dialog.getByLabel("Time for row 3").fill("500u");
  await dialog.getByLabel("Level for row 3").selectOption("high");
  await repeat.uncheck();
  await repeat.check();
  await expect(from).toHaveValue("2");
  expect(await applies()).toEqual([]);
  await action("OK").click();
  await expect(dialog).toHaveCount(0);
  const rows = [{ time: "0", level: "high" }, { time: "250u", level: "low" }, { time: "500u", level: "high" }];
  expect((await applies()).at(-1)?.args.digitalPulse).toEqual({ rows, repeatFrom: 2 });
  await edit.click();
  await expect(repeat).toBeChecked();
  await expect(from).toHaveValue("2");
  await repeat.uncheck();
  await action("Cancel").click();
  await edit.click();
  await expect(repeat).toBeChecked();
  await expect(from).toHaveValue("2");
  expect(await applies()).toHaveLength(1);
  await from.fill("bad");
  await repeat.uncheck();
  await action("OK").click();
  await expect(dialog).toHaveCount(0);
  expect((await applies()).at(-1)?.args.digitalPulse).toEqual({ rows, repeatFrom: 0 });
  await edit.click();
  await expect(repeat).not.toBeChecked();
  await action("OK").click();
  await expect(dialog).toHaveCount(0);
  expect((await applies()).at(-1)?.args.digitalPulse).toBeUndefined();
});

test("digital pulse draft commands preserve a first row and never commit on their own", async function pulseDraftCommands({ page })
{
  await start(page, "digital-pulse");
  await page.getByRole("button", { name: "Edit component properties" }).click();
  const dialog = page.getByRole("dialog", { name: "Properties of PSG" });
  const action = (name: string) => dialog.getByRole("button", { name, exact: true });
  await dialog.getByLabel("Label", { exact: true }).fill("Changed");
  await action("Add New").click();
  await expect(dialog.getByLabel("Time for row 3")).toBeFocused();
  await expect(dialog.getByLabel("Time for row 3")).toHaveValue("0");
  await expect(dialog.getByLabel("Level for row 3")).toHaveValue("low");
  await action("Remove Last").click();
  await expect(dialog.getByLabel("Level for row 1")).toBeFocused();
  await expect(dialog.getByLabel("Time for row 3")).toHaveCount(0);
  await expect(dialog.getByLabel("Time for row 2")).toHaveValue("400u");
  await dialog.getByLabel("Level for row 1").selectOption("high");
  await action("Clear").click();
  await expect(dialog.getByLabel("Level for row 1")).toBeFocused();
  await expect(dialog.getByLabel("Level for row 1")).toHaveValue("low");
  await expect(dialog.getByLabel("Time for row 1")).toHaveValue("0");
  await expect(dialog.getByLabel("Time for row 2")).toHaveCount(0);
  await expect(dialog.getByLabel("Label", { exact: true })).toHaveValue("Changed");
  await expect(action("Remove Last")).toBeDisabled();
  await action("Cancel").click();
  expect((await calls(page)).filter(({ command }) => command === "apply_component_properties")).toEqual([]);
});

test("digital pulse files validate and save a draft independently of the circuit", async ({ page }) =>
{
  await start(page, "digital-pulse");
  const edit = page.getByRole("button", { name: "Edit component properties" });
  await edit.click();
  const dialog = page.getByRole("dialog", { name: "Properties of PSG" });
  const action = (name: string) => dialog.getByRole("button", { name, exact: true });
  const file = dialog.getByRole("status");
  await action("Load…").click();
  await expect(file).toHaveText("Example.PSG");
  await expect(dialog.getByLabel("Level for row 1")).toHaveValue("high");
  await expect(dialog.getByLabel("Time for row 2")).toHaveValue("250u");
  await dialog.getByLabel("Time for row 2").fill("275u");
  await action("Load…").click();
  await expect(dialog.getByLabel("Time for row 2")).toHaveValue("275u");
  await action("Load…").click();
  await expect(dialog.getByRole("alert")).toContainText("HighZZ");
  await expect(file).toHaveText("Example.PSG");
  await action("Add New").click();
  await action("Save As…").click();
  await expect(dialog.getByRole("alert")).toContainText("Row 3");
  await dialog.getByLabel("Time for row 3").fill("500u");
  await action("Save As…").click();
  await expect(file).toHaveText("Example.PSG");
  await action("Save As…").click();
  await expect(file).toHaveText("new.psg");
  expect(await calls(page)).toContainEqual({ command: "open_psg_file", args: { session: "owned-session" } });
  expect(await calls(page)).toContainEqual({ command: "save_psg_file", args: { session: "owned-session",
    rows: [{ time: "0", level: "high" }, { time: "275u", level: "low" }, { time: "500u", level: "low" }] } });
  await action("Clear").click();
  await expect(file).toHaveText("new.psg");
  await action("Cancel").click();
  expect((await calls(page)).filter(({ command }) => command === "apply_component_properties")).toEqual([]);
  await edit.click();
  await expect(file).toHaveCount(0);
  await expect(dialog.getByLabel("Time for row 2")).toHaveValue("400u");
});

test("digital pulse with an unknown mode permits caption edits without replacing the sequence", async ({ page }) =>
{
  await start(page, "unsupported-pulse");
  await page.getByRole("button", { name: "Edit component properties" }).click();
  const dialog = page.getByRole("dialog", { name: "Properties of PSG" });
  await expect(dialog.getByRole("status")).toContainText("unsupported digital pulse mode");
  await expect(dialog.getByRole("table")).toHaveCount(0);
  await expect(dialog.getByLabel("Value")).toHaveCount(0);
  await dialog.getByLabel("Label", { exact: true }).fill("Drive");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect(await calls(page)).toContainEqual({ command: "apply_component_properties", args: { session: "owned-session", label: "Drive", value: "" } });
});

test("Properties applies both grid coordinates and rotation in one undoable edit", async ({ page }) =>
{
  await start(page);
  const panel = page.getByRole("complementary", { name: "Properties panel" });
  const x = panel.getByLabel("X", { exact: true });
  const y = panel.getByLabel("Y", { exact: true });
  const rotation = panel.getByLabel("Rotation", { exact: true });
  const apply = panel.getByRole("button", { name: "Apply placement" });
  await expect(apply).toBeDisabled();
  await x.fill("-12.5");
  await expect(apply).toBeDisabled();
  await x.fill("-12");
  await y.fill("24");
  await rotation.selectOption("ThreeQuarters");
  await apply.focus();
  await apply.press("Space");
  expect((await calls(page)).filter(({ command }) => command === "edit")).toEqual([{
    command: "edit", args: { edit: { type: "componentPlacement", owner: "document-1:[]", id: 1,
      from: { x: 10, y: 10 }, fromRotation: "None", at: { x: -12, y: 24 }, rotation: "ThreeQuarters" } },
  }]);
  await expect(apply).toBeDisabled();
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await expect(x).toHaveValue("10");
  await expect(y).toHaveValue("10");
  await expect(rotation).toHaveValue("None");
});

test("Properties renames a component directly and Undo restores its reference", async ({ page }) =>
{
  await start(page);
  const panel = page.getByRole("complementary", { name: "Properties panel" });
  const reference = panel.getByLabel("Reference", { exact: true });
  await expect(reference).toHaveValue("R1");
  await reference.fill("R8");
  await reference.press("Enter");
  await expect(panel.getByRole("button", { name: "Rename", exact: true })).toBeDisabled();
  expect((await calls(page)).filter(({ command }) => command === "edit")).toEqual([{
    command: "edit", args: { edit: { type: "componentReference", owner: "document-1:[]", id: 1, previous: "R1", label: "R8" } },
  }]);
  await expect(panel.getByLabel("Component value")).toHaveValue("1k");
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await expect(reference).toHaveValue("R1");
});

for (const mode of ["locked", "read-only", "multiple", "native-ground"])
{
  test(`Properties respects placement capabilities for ${mode}`, async ({ page }) =>
  {
    await start(page, mode);
    const panel = page.getByRole("complementary", { name: "Properties panel" });
    const x = panel.getByLabel("X", { exact: true });
    const rotation = panel.getByLabel("Rotation", { exact: true });
    await expect(panel.getByLabel("Reference", { exact: true })).toBeDisabled();
    await expect(rotation).toBeDisabled();
    if (mode === "native-ground") { await expect(x).toBeEnabled(); }
    else { await expect(x).toBeDisabled(); }
  });
}

test("Properties opens from the reference menu and applies label and value together", async ({ page }) =>
{
  await start(page);
  await page.getByRole("menuitem", { name: "Edit", exact: true }).click();
  const command = page.getByRole("menuitem", { name: "Properties...", exact: true });
  await expect(command).toBeEnabled();
  await command.click();
  const dialog = page.getByRole("dialog", { name: "Properties of R", exact: true });
  await expect(dialog.getByLabel("Label", { exact: true })).toBeFocused();
  await dialog.getByLabel("Label", { exact: true }).fill("R INPUT");
  await dialog.getByLabel("Value", { exact: true }).fill("2.2k");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect(await calls(page)).toContainEqual({ command: "apply_component_properties", args: { session: "owned-session", label: "R INPUT", value: "2.2k" } });
  await expect(page.locator('[data-part-id="1"] .part-label')).toHaveText("R INPUT");
  await expect(page.locator('[data-part-id="1"] .part-value')).toHaveText("2.2k");
});

test("Properties accepts one combined resistance and wiper edit on a bound catalogue track", async ({ page }) =>
{
  await start(page, "track");
  await page.getByRole("button", { name: "Edit component properties" }).click();
  const dialog = page.getByRole("dialog", { name: "Properties of Variable" });
  await expect(dialog).toContainText("Variable · example.kicad_sym");
  await expect(dialog.getByLabel("Value", { exact: true })).toHaveCount(0);
  const resistance = dialog.getByLabel("Total resistance (Ω)");
  const wiper = dialog.getByLabel("Wiper position (%)");
  await expect(resistance).toHaveValue("1k");
  await expect(wiper).toHaveValue("40");
  await resistance.fill("2k");
  await wiper.fill("25%");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog.getByRole("alert")).toContainText("without the % sign");
  await expect(resistance).toHaveValue("2k");
  await wiper.fill("25");
  await dialog.getByLabel("Label", { exact: true }).fill("RV9");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect((await calls(page)).filter(call => call.command === "apply_component_properties")).toEqual([
    { command: "apply_component_properties", args: { session: "owned-session", label: "RV9", value: "2k 25%" } },
  ]);
});

test("diode Properties exposes a model name without waveform or startup parameters", async ({ page }) =>
{
  await start(page, "diode");
  await page.getByRole("button", { name: "Edit component properties" }).click();
  const dialog = page.getByRole("dialog", { name: "Properties of D" });
  await expect(dialog.getByRole("textbox")).toHaveCount(2);
  await expect(dialog.getByRole("button", { name: "Edit signal" })).toHaveCount(0);
  await dialog.getByLabel("Model", { exact: true }).fill("D1N4148");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect(await calls(page)).toContainEqual({ command: "apply_component_properties",
    args: { session: "owned-session", label: "D1", value: "D1N4148" } });
});

test("legacy passive Properties sends the engineering entry to the native normalizer", async ({ page }) =>
{
  await start(page, "legacy-passive");
  await page.getByRole("button", { name: "Edit component properties" }).click();
  const dialog = page.getByRole("dialog", { name: "Properties of R" });
  await expect(dialog).toContainText("2.2k is saved as 2200");
  await expect(dialog.getByText("Bill of Materials", { exact: true })).toHaveCount(0);
  await expect(dialog.getByRole("combobox", { name: "Fault" })).toHaveCount(0);
  await dialog.getByLabel("Value", { exact: true }).fill("2.2k");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect(await calls(page)).toContainEqual({ command: "apply_component_properties",
    args: { session: "owned-session", label: "R1", value: "2.2k" } });
});

test("Bill of Materials parameters cancel, apply with Properties, reopen and clear independently", async ({ page }) =>
{
  await start(page, "bom");
  const command = page.getByRole("button", { name: "Edit component properties" });
  const dialog = page.getByRole("dialog", { name: "Properties of R", exact: true });
  const summary = dialog.locator("summary", { hasText: "Bill of Materials" });
  const field = (number: number) => dialog.getByLabel("Parameter " + number, { exact: true });
  const ok = dialog.getByRole("button", { name: "OK", exact: true });
  const applies = async () => (await calls(page)).filter(({ command }) => command === "apply_component_properties").map(call => call.args);
  await command.click();
  await expect(summary).toBeVisible();
  await expect(field(2)).toBeHidden();
  await summary.press("Enter");
  await expect(field(2)).toHaveValue("RN-1K-0603");
  await expect(field(2)).toHaveAttribute("maxlength", "252");
  await field(2).fill("Discarded");
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect(await applies()).toEqual([]);

  await command.click();
  await summary.click();
  await expect(field(2)).toHaveValue("RN-1K-0603");
  await dialog.getByLabel("Label", { exact: true }).fill("R7");
  await dialog.getByLabel("Value", { exact: true }).fill("4.7k");
  await field(2).fill("RN-4K7-0603");
  await field(3).fill("0.5%");
  await summary.click();
  await ok.click();
  await expect(dialog).toHaveCount(0);
  const base = { session: "owned-session", label: "R7", value: "4.7k" };
  const parameters = ["Northwind Components", "RN-4K7-0603", "0.5%", "0603"];
  expect(await applies()).toEqual([{ ...base, bomParameters: parameters }]);

  await command.click();
  await summary.click();
  for (const [index, value] of parameters.entries()) { await expect(field(index + 1)).toHaveValue(value); }
  const screenshots = process.env.TIARA_TEXT_SCREENSHOTS;
  if (screenshots) { await dialog.screenshot({ path: join(screenshots, "bom-parameters.png") }); }
  await field(1).clear();
  await dialog.getByRole("combobox", { name: "Fault", exact: true }).selectOption("open");
  await ok.click();
  await expect(dialog).toHaveCount(0);
  expect((await applies()).at(-1)).toEqual({ ...base, fault: "open", bomParameters: ["", ...parameters.slice(1)] });

  await command.click();
  await summary.click();
  await expect(field(1)).toHaveValue("");
  await expect(field(4)).toHaveValue("0603");
  await field(4).fill("0805");
  await field(4).fill("0603");
  await ok.click();
  await expect(dialog).toHaveCount(0);
  expect((await applies()).at(-1)).toEqual(base);
});

test("Properties only exposes a label for native components without a writable value", async ({ page }) =>
{
  await start(page, "unsupported-native");
  await page.getByRole("button", { name: "Edit component properties" }).click();
  const dialog = page.getByRole("dialog", { name: "Properties of Voltmeter" });
  await expect(dialog.getByRole("textbox")).toHaveCount(1);
  await dialog.getByLabel("Label", { exact: true }).fill("Sense");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect(await calls(page)).toContainEqual({ command: "apply_component_properties",
    args: { session: "owned-session", label: "Sense", value: "" } });
});

test("native storage Properties stages the preset until OK and can disable it", async ({ page }) =>
{
  await start(page, "storage");
  const command = page.getByRole("button", { name: "Edit component properties" });
  const dialog = page.getByRole("dialog", { name: "Properties of ChargedCapacitor", exact: true });
  const voltage = dialog.getByLabel("Initial voltage (V)", { exact: true });
  const enabled = dialog.getByRole("checkbox", { name: "Use saved initial condition" });
  await command.click();
  await expect(dialog.getByLabel("Capacitance (F)", { exact: true })).toHaveValue("1u");
  await expect(voltage).toHaveValue("6");
  await enabled.uncheck();
  await expect(voltage).toBeDisabled();
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect((await calls(page)).filter(({ command }) => command === "apply_component_properties")).toEqual([]);

  await command.click();
  await expect(enabled).toBeChecked();
  await voltage.fill("4.7");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect(await calls(page)).toContainEqual({ command: "apply_component_properties", args: {
    session: "owned-session", label: "C1", value: "1u", storageStartup: { enabled: true, value: "4.7" }
  } });

  await command.click();
  await enabled.uncheck();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect(await calls(page)).toContainEqual({ command: "apply_component_properties", args: {
    session: "owned-session", label: "C1", value: "1u", storageStartup: { enabled: false, value: "4.7" }
  } });
});

test("native passive Properties stages faults with the value and initial condition and reopens the saved mode", async ({ page }) =>
{
  await start(page, "storage");
  const command = page.getByRole("button", { name: "Edit component properties" });
  const dialog = page.getByRole("dialog", { name: "Properties of ChargedCapacitor", exact: true });
  const fault = dialog.getByRole("combobox", { name: "Fault", exact: true });
  const voltage = dialog.getByLabel("Initial voltage (V)", { exact: true });
  const ok = dialog.getByRole("button", { name: "OK", exact: true });
  const applies = async () => (await calls(page)).filter(({ command }) => command === "apply_component_properties");
  await command.click();
  await expect(fault).toHaveValue("normal");
  await expect(fault.getByRole("option")).toHaveText(["Normal", "Open circuit", "Short circuit"]);
  await expect(fault).toHaveAccessibleDescription(/Analysis → Faults enabled/);
  await fault.selectOption("short");
  await voltage.fill("9");
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect(await applies()).toEqual([]);
  expect(await calls(page)).toContainEqual({ command: "cancel_component_properties", args: { session: "owned-session" } });

  await command.click();
  await expect(fault).toHaveValue("normal");
  await expect(voltage).toHaveValue("6");
  await dialog.getByLabel("Label", { exact: true }).fill("C2");
  await dialog.getByLabel("Capacitance (F)", { exact: true }).fill("47u");
  await voltage.fill("5");
  await fault.selectOption("open");
  await ok.click();
  await expect(dialog).toHaveCount(0);
  const base = { session: "owned-session", label: "C2", value: "47u" };
  expect((await applies()).map(call => call.args)).toEqual([
    { ...base, fault: "open", storageStartup: { enabled: true, value: "5" } }
  ]);
  await command.click();
  await expect(fault).toHaveValue("open");
  await expect(voltage).toHaveValue("5");
  const screenshots = process.env.TIARA_TEXT_SCREENSHOTS;
  if (screenshots) { await dialog.screenshot({ path: join(screenshots, "fault-properties.png") }); }
  for (const mode of ["short", "normal"])
  {
    await fault.selectOption(mode);
    await ok.click();
    await expect(dialog).toHaveCount(0);
    expect((await applies()).at(-1)?.args).toEqual({ ...base, fault: mode });
    await command.click();
    await expect(fault).toHaveValue(mode);
  }
  await fault.selectOption("open");
  await fault.selectOption("normal");
  await ok.click();
  await expect(dialog).toHaveCount(0);
  expect((await applies()).at(-1)?.args).toEqual(base);
});

test("legacy storage Properties clears a numeric-only preset by entering zero", async ({ page }) =>
{
  await start(page, "legacy-storage");
  await page.getByRole("button", { name: "Edit component properties" }).click();
  const dialog = page.getByRole("dialog", { name: "Properties of L", exact: true });
  const current = dialog.getByLabel("Initial current (A)", { exact: true });
  await expect(dialog.getByRole("combobox", { name: "Fault" })).toHaveCount(0);
  await expect(dialog.getByRole("checkbox", { name: "Use saved initial condition" })).toHaveCount(0);
  await expect(current).toHaveValue("0.005");
  await current.fill("0");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect(await calls(page)).toContainEqual({ command: "apply_component_properties", args: {
    session: "owned-session", label: "L1", value: "0.001", storageStartup: { enabled: true, value: "0" }
  } });
});

test("the Signal Editor previews every waveform and stages edits until Properties accepts", async ({ page }) =>
{
  await start(page, "generator");
  await page.getByRole("menuitem", { name: "Edit", exact: true }).click();
  await page.getByRole("menuitem", { name: "Properties...", exact: true }).click();
  const properties = page.getByRole("dialog", { name: "Properties of VG", exact: true });
  const signalLink = properties.getByRole("button", { name: "Edit signal" });
  await properties.getByLabel("DC level").fill("0.5");
  await signalLink.focus();
  await page.keyboard.press("Enter");
  const editor = page.getByRole("dialog", { name: "Signal Editor", exact: true });
  const waveform = editor.getByRole("combobox", { name: "Waveform", exact: true });
  const plot = editor.getByRole("img", { name: "Waveform preview in V" });
  await expect(waveform).toBeFocused();
  await expect(editor.getByLabel("Frequency [Hz]")).toHaveValue("200");
  for (const [kind, field] of [
    ["pulse", "Width [s]"], ["unitStep", "Time shift [s]"], ["trapezoidal", "Interval 6 [s]"],
    ["sine", "Phase [°]"], ["square", "Rise/fall time [s]"], ["triangle", "Frequency [Hz]"], ["cosine", "Phase [°]"]
  ])
  {
    await waveform.selectOption(kind);
    await expect(editor.getByLabel(field, { exact: true })).toBeVisible();
    await expect(plot).toBeVisible();
    expect(await calls(page)).toContainEqual({ command: "preview_component_signal", args: {
      session: "owned-session", bias: "0.5", generatorSignal: expect.objectContaining({ kind })
    } });
  }
  await editor.getByLabel("Amplitude [V]").fill("2.5");
  await expect(plot).toContainText("2.5 V");
  await editor.getByRole("button", { name: "OK", exact: true }).click();
  await expect(editor).toHaveCount(0);
  await expect(signalLink).toHaveText("Cosine…");
  await expect(signalLink).toBeFocused();
  expect((await calls(page)).filter(({ command }) => command === "apply_component_properties")).toEqual([]);
  await properties.getByRole("button", { name: "OK", exact: true }).click();
  await expect(properties).toHaveCount(0);
  expect(await calls(page)).toContainEqual({ command: "apply_component_properties", args: {
    session: "owned-session", label: "Drive", value: "0.5", generatorSignal: { kind: "cosine", values: ["2.5", "50", "0"] }
  } });
});

test("Signal Editor Set Font seeds from the PWL source and cancellation preserves the accepted presentation", async ({ page }) =>
{
  await start(page, "generator");
  await page.getByRole("button", { name: "Edit component properties" }).click();
  const properties = page.getByRole("dialog", { name: "Properties of VG", exact: true });
  await properties.getByRole("button", { name: "Edit signal" }).click();
  const editor = page.getByRole("dialog", { name: "Signal Editor", exact: true });
  await editor.getByRole("combobox", { name: "Waveform" }).selectOption("piecewiseLinear");
  const text = editor.getByRole("textbox", { name: "PWL text" });
  await editor.getByRole("button", { name: "Open…" }).click();
  const source = "0 0\n1m 2\n2m 0\n";
  await expect(text).toHaveValue(source);
  const plot = editor.getByRole("img", { name: "Waveform preview in V" });
  await expect(plot).toBeVisible();
  const curve = await plot.locator("polyline").getAttribute("points");
  const previews = async () => (await calls(page)).filter(call => call.command === "preview_component_signal");
  const before = await previews();
  const choose = editor.getByRole("button", { name: "Set Font…" });
  await text.click({ button: "right" });
  await editor.getByRole("menuitem", { name: "Set Font…" }).click();
  await expect(text).toBeFocused();
  await expect(text).toHaveCSS("font-size", "20px");
  await expect(text).toHaveCSS("font-family", /Courier New/);
  await expect(text).toHaveCSS("font-weight", "700");
  await expect(text).toHaveCSS("font-style", "italic");
  await expect(text).toHaveCSS("text-decoration-line", "underline line-through");
  await expect(text).toHaveCSS("color", "rgb(188, 160, 65)");
  const applied = await text.getAttribute("style");
  await choose.click();
  await expect(text).toBeFocused();
  const picks = (await calls(page)).filter(call => call.command === "choose_axis_font");
  expect(picks).toHaveLength(2);
  expect(picks[0].args.font).toEqual({ family: "Consolas", sizePoints: 10, bold: false, italic: false, underline: false, strikeout: false, color: null });
  expect(picks[0].args.themeColor).toMatch(/^#[0-9a-f]{6}$/i);
  expect(picks[1].args.font).toEqual({ family: "Courier New", sizePoints: 15, bold: true, italic: true, underline: true, strikeout: true, color: "#bca041" });
  await expect(text).toHaveAttribute("style", applied!);
  await expect(text).toHaveValue(source);
  await expect(editor.getByRole("button", { name: "Save", exact: true })).toBeDisabled();
  await expect(editor.getByText("generator.pwl")).toBeVisible();
  await expect(plot.locator("polyline")).toHaveAttribute("points", curve!);
  expect(await previews()).toEqual(before);
  await editor.getByRole("button", { name: "OK", exact: true }).click();
  await properties.getByRole("button", { name: "OK", exact: true }).click();
  const actions = await calls(page);
  expect(actions.filter(call => call.command === "save_pwl_signal")).toHaveLength(0);
  expect(actions).toContainEqual({ command: "apply_component_properties", args: {
    session: "owned-session", label: "Drive", value: "0", generatorSignal: { kind: "piecewiseLinear", values: [source, "0"] }
  } });
});

test("Signal Editor offers manual font controls when the system chooser is unavailable", async ({ page }) =>
{
  await start(page, "manual-font");
  await page.getByRole("button", { name: "Edit component properties" }).click();
  await page.getByRole("button", { name: "Edit signal" }).click();
  const editor = page.getByRole("dialog", { name: "Signal Editor", exact: true });
  await editor.getByRole("combobox", { name: "Waveform" }).selectOption("piecewiseLinear");
  const text = editor.getByRole("textbox", { name: "PWL text" });
  const source = "0 0\n1m 1\n3m 0\n";
  await text.fill(source);
  const choose = editor.getByRole("button", { name: "Set Font…" });
  await choose.click();
  const picker = page.getByRole("dialog", { name: "Set Font", exact: true });
  await expect(picker.getByRole("alert")).toContainText("System font picker unavailable.");
  const size = picker.getByLabel("Source font size");
  await size.fill("19");
  await picker.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(text).toBeFocused();
  await choose.click();
  await expect(size).toHaveValue("10");
  await size.fill("0");
  const apply = picker.getByRole("button", { name: "OK", exact: true });
  await expect(apply).toBeDisabled();
  await size.fill("12");
  await apply.click();
  await expect(text).toHaveCSS("font-size", "16px");
  await expect(text).toHaveValue(source);
  await editor.getByRole("button", { name: "New", exact: true }).click();
  await expect(choose).toBeDisabled();
  await editor.getByRole("button", { name: "Keep editing" }).click();
  await expect(text).toHaveValue(source);
});

test("PWL Options refresh only on acceptance and stage periodicity and both scales together", async ({ page }) =>
{
  await start(page, "generator");
  await page.getByRole("button", { name: "Edit component properties" }).click();
  const properties = page.getByRole("dialog", { name: "Properties of VG", exact: true });
  await properties.getByRole("button", { name: "Edit signal" }).click();
  const editor = page.getByRole("dialog", { name: "Signal Editor", exact: true });
  const button = editor.getByRole("button", { name: "Options…" });
  await expect(button).toHaveCount(0);
  await editor.getByRole("combobox", { name: "Waveform" }).selectOption("piecewiseLinear");
  const source = editor.getByRole("textbox", { name: "PWL text" });
  const plot = editor.getByRole("img", { name: "Waveform preview in V" });
  const save = editor.getByRole("button", { name: "Save", exact: true });
  const repeat = editor.getByLabel("Repeat entire table");
  const previews = async () => (await calls(page)).filter(call => call.command === "preview_component_signal");
  await editor.getByRole("button", { name: "Open…" }).click();
  const original = "0 0\n1m 2\n2m 0\n";
  await expect(source).toHaveValue(original);
  await expect(plot).toContainText("2 V");
  const before = await previews();
  const options = page.getByRole("dialog", { name: "PWL Options", exact: true });
  const time = options.getByLabel("Time scale factor");
  const value = options.getByLabel("Value scale factor");
  const periodic = options.getByLabel("Periodic");
  const accept = options.getByRole("button", { name: "OK", exact: true });
  await source.click({ button: "right" });
  await editor.getByRole("menuitem", { name: "Options…" }).click();
  await expect(time).toHaveValue("1");
  await expect(value).toHaveValue("1");
  await expect(periodic).not.toBeChecked();
  await time.fill("8");
  await value.fill("3");
  await periodic.check();
  await options.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(source).toHaveValue(original);
  await expect(repeat).not.toBeChecked();
  await expect(save).toBeDisabled();
  await expect(plot).toContainText("2 V");
  await button.click();
  await expect(time).toHaveValue("1");
  await expect(value).toHaveValue("1");
  await time.fill("0");
  await accept.click();
  await expect(options.getByRole("alert")).toContainText("TIME_SCALE_FACTOR");
  await time.fill("3");
  await value.fill("bad");
  await accept.click();
  await expect(options.getByRole("alert")).toContainText("VALUE_SCALE_FACTOR");
  expect(await previews()).toEqual(before);
  await value.fill("-2");
  await periodic.check();
  await accept.click();
  const edited = "TIME_SCALE_FACTOR=3\nVALUE_SCALE_FACTOR=-2\n" + original;
  await expect(source).toBeFocused();
  await expect(source).toHaveValue(edited);
  await expect(repeat).toBeChecked();
  await expect(plot).toContainText("-4 V");
  await expect(plot).toContainText("0.006 s");
  await expect(save).toBeEnabled();
  expect(await previews()).toHaveLength(before.length + 1);
  await button.click();
  await expect(time).toHaveValue("3");
  await expect(value).toHaveValue("-2");
  await expect(periodic).toBeChecked();
  await accept.click();
  await expect.poll(async () => (await previews()).length).toBe(before.length + 2);
  await save.click();
  expect(await calls(page)).toContainEqual({ command: "save_pwl_signal", args: {
    session: "owned-session", text: edited, saveAs: false, repeatEntire: true
  } });
  await editor.getByRole("button", { name: "OK", exact: true }).click();
  await properties.getByRole("button", { name: "OK", exact: true }).click();
  expect(await calls(page)).toContainEqual({ command: "apply_component_properties", args: {
    session: "owned-session", label: "Drive", value: "0", generatorSignal: { kind: "piecewiseLinear", values: [edited, "1"] }
  } });
});

test("PWL Options preserve explicit repeats and Escape leaves the text unchanged", async ({ page }) =>
{
  await start(page, "generator");
  await page.getByRole("button", { name: "Edit component properties" }).click();
  await page.getByRole("button", { name: "Edit signal" }).click();
  const editor = page.getByRole("dialog", { name: "Signal Editor", exact: true });
  await editor.getByRole("combobox", { name: "Waveform" }).selectOption("piecewiseLinear");
  const original = "REPEAT FOREVER\n0 0\n1m 2\n2m 0\nENDREPEAT\n";
  const source = editor.getByRole("textbox", { name: "PWL text" });
  await source.fill(original);
  await editor.getByRole("button", { name: "Options…" }).click();
  const options = page.getByRole("dialog", { name: "PWL Options", exact: true });
  await expect(options.getByLabel("Periodic")).toBeChecked();
  await expect(options.getByLabel("Periodic")).toBeDisabled();
  await options.getByLabel("Time scale factor").fill("3");
  await page.keyboard.press("Escape");
  await expect(options).toHaveCount(0);
  await expect(source).toHaveValue(original);
  await expect(editor.getByLabel("Repeat entire table")).not.toBeChecked();
});

test("Signal Editor reopens and edits a saved generator program without sampling it to PWL", async ({ page }) =>
{
  await start(page, "program");
  const edit = page.getByRole("button", { name: "Edit component properties" });
  await edit.click();
  const properties = page.getByRole("dialog", { name: "Properties of VG", exact: true });
  const link = properties.getByRole("button", { name: "Edit signal" });
  await expect(link).toHaveText("Interpreter program…");
  await properties.getByLabel("DC level").fill("0.5");
  await link.click();
  const editor = page.getByRole("dialog", { name: "Signal Editor", exact: true });
  const waveform = editor.getByRole("combobox", { name: "Waveform", exact: true });
  const source = editor.getByLabel("Signal(t) source");
  const duration = editor.getByLabel("Preview duration [s]");
  const subdivisions = editor.getByLabel("Subdivisions");
  const plot = editor.getByRole("img", { name: "Waveform preview in V" });
  const ok = editor.getByRole("button", { name: "OK", exact: true });
  const saved = "Function Signal(t);\nBegin\n  Signal := sin(2*pi*50000*t);\nEnd;";
  await expect(waveform).toHaveValue("program");
  await expect(source).toHaveValue(saved);
  await expect(duration).toHaveValue("0.00002");
  await expect(subdivisions).toHaveValue("100");
  await expect(plot).toContainText("1.5 V");
  await expect(plot).toContainText("-0.5 V");
  const screenshots = process.env.TIARA_SIGNAL_SCREENSHOTS;
  if (screenshots) { await editor.screenshot({ path: join(screenshots, "signal-program.png") }); }
  await source.fill("broken");
  await expect(editor.getByRole("alert")).toContainText("Drive: define Function Signal(t)");
  await expect(plot).toHaveCount(0);
  await expect(ok).toBeDisabled();
  const updated = saved.replace("50000", "1000");
  await source.fill(updated);
  await duration.fill("0.002");
  await subdivisions.fill("0");
  await expect(editor.getByRole("alert")).toContainText("Drive: Signal(t) preview subdivisions must be a positive");
  await expect(ok).toBeDisabled();
  await subdivisions.fill("200");
  await waveform.selectOption("sine");
  await waveform.selectOption("program");
  await editor.getByRole("button", { name: "User defined…" }).click();
  const dialog = page.getByRole("dialog", { name: "User defined signal", exact: true });
  await expect(dialog.getByLabel("Interpreter program")).toHaveValue(updated);
  await expect(dialog.getByLabel("End [s]")).toHaveValue("0.002");
  await expect(dialog.getByLabel("Subdivisions")).toHaveValue("200");
  await dialog.getByLabel("Interpreter program").fill("discard me");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(source).toHaveValue(updated);
  await expect(plot).toContainText("0.002 s");
  await ok.click();
  expect((await calls(page)).some(call => call.command === "apply_component_properties")).toBe(false);
  await properties.getByRole("button", { name: "OK", exact: true }).click();
  await expect(properties).toHaveCount(0);
  expect(await calls(page)).toContainEqual({ command: "apply_component_properties", args: {
    session: "owned-session", label: "Drive", value: "0.5", generatorSignal: { kind: "program", values: [updated, "0.002", "200"] },
  } });
  await edit.click();
  await link.click();
  await expect(source).toHaveValue(updated);
  await expect(duration).toHaveValue("0.002");
  await expect(subdivisions).toHaveValue("200");
});

test("Signal Editor offers a tested program starting at zero for a current generator", async ({ page }) =>
{
  await start(page, "current-generator");
  await page.getByRole("button", { name: "Edit component properties" }).click();
  const properties = page.getByRole("dialog", { name: "Properties of IG", exact: true });
  const link = properties.getByRole("button", { name: "Edit signal" });
  await link.click();
  const editor = page.getByRole("dialog", { name: "Signal Editor", exact: true });
  await editor.getByRole("button", { name: "User defined…" }).click();
  const dialog = page.getByRole("dialog", { name: "User defined signal", exact: true });
  const use = dialog.getByRole("button", { name: "Use program" });
  const run = dialog.getByRole("button", { name: "Test", exact: true });
  const startTime = dialog.getByLabel("Start [s]");
  const template = await dialog.getByLabel("Interpreter program").inputValue();
  await expect(use).toBeDisabled();
  await startTime.fill("0.0001");
  await run.click();
  await expect(dialog.getByRole("button", { name: "Use samples as PWL" })).toBeEnabled();
  await expect(use).toBeDisabled();
  await startTime.fill("0");
  await expect(use).toBeDisabled();
  await run.click();
  await expect(use).toBeEnabled();
  const screenshots = process.env.TIARA_SIGNAL_SCREENSHOTS;
  if (screenshots) { await dialog.screenshot({ path: join(screenshots, "signal-program-test.png") }); }
  await use.click();
  await expect(editor.getByRole("combobox", { name: "Waveform", exact: true })).toHaveValue("program");
  await expect(editor.getByLabel("Signal(t) source")).toHaveValue(template);
  await expect(editor.getByRole("img", { name: "Waveform preview in A" })).toContainText("1 A");
  await editor.getByRole("button", { name: "Cancel" }).click();
  await expect(link).toHaveText("Sine…");
  expect((await calls(page)).some(call => call.command === "apply_component_properties")).toBe(false);
});

test("Signal Editor tests user defined excitation and only stages confirmed PWL samples", async ({ page }) =>
{
  await start(page, "generator");
  await page.getByRole("button", { name: "Edit component properties" }).click();
  const properties = page.getByRole("dialog", { name: "Properties of VG", exact: true });
  await properties.getByRole("button", { name: "Edit signal" }).click();
  const editor = page.getByRole("dialog", { name: "Signal Editor", exact: true });
  const waveform = editor.getByRole("combobox", { name: "Waveform" });
  const userDefined = editor.getByRole("button", { name: "User defined…" });
  await userDefined.click();
  const dialog = page.getByRole("dialog", { name: "User defined signal", exact: true });
  const source = dialog.getByLabel("Interpreter program");
  const testSignal = dialog.getByRole("button", { name: "Test", exact: true });
  const use = dialog.getByRole("button", { name: "Use samples as PWL" });
  const plot = dialog.getByRole("img", { name: "Waveform preview in V" });
  const subdivisions = dialog.getByLabel("Subdivisions");
  const template = await source.inputValue();
  expect(template).toContain("Function Signal(t);");
  await expect(use).toBeDisabled();
  await source.fill("broken");
  await testSignal.click();
  await expect(dialog.getByRole("alert")).toContainText("Define Function Signal(t)");
  await subdivisions.fill("1001");
  await testSignal.click();
  await expect(dialog.getByRole("alert")).toContainText("1 to 1000");
  await subdivisions.fill("100");
  await source.fill(template.replace("sin(", "*sin("));
  await source.evaluate((pane: HTMLTextAreaElement) =>
  {
    const at = pane.value.indexOf("*sin(");
    pane.setSelectionRange(at, at);
  });
  await dialog.getByRole("button", { name: "Insert DriveA" }).click();
  const program = template.replace("sin(", "DriveA*sin(");
  await expect(source).toHaveValue(program);
  await testSignal.click();
  await expect(plot).toBeVisible();
  await expect(dialog).toContainText("Preview before DC bias · 101 samples");
  await expect(use).toBeEnabled();
  expect(await calls(page)).toContainEqual({ command: "test_interpreter_signal", args: {
    session: "owned-session", source: program, start: 0, end: 0.001, subdivisions: 100,
  } });
  const screenshots = process.env.TIARA_TEXT_SCREENSHOTS;
  if (screenshots) { await dialog.screenshot({ path: join(screenshots, "interpreter-signal.png") }); }
  await subdivisions.fill("4");
  await expect(plot).toHaveCount(0);
  await expect(use).toBeDisabled();
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(waveform).toHaveValue("sine");
  await waveform.selectOption("piecewiseLinear");
  const text = editor.getByRole("textbox", { name: "PWL text" });
  await text.fill("0 10\n1m 20\n");
  const repeat = editor.getByLabel("Repeat entire table");
  await repeat.check();
  await userDefined.click();
  await expect(source).toHaveValue(program);
  await expect(subdivisions).toHaveValue("4");
  await testSignal.click();
  await use.click();
  const confirm = page.getByRole("dialog", { name: "Replace PWL draft?" });
  await confirm.getByRole("button", { name: "Cancel" }).click();
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(text).toHaveValue("0 10\n1m 20\n");
  await expect(repeat).toBeChecked();
  await waveform.selectOption("sine");
  await userDefined.click();
  await testSignal.click();
  await use.click();
  await confirm.getByRole("button", { name: "Replace", exact: true }).click();
  await expect(waveform).toHaveValue("piecewiseLinear");
  const rows = (await text.inputValue()).trim().split("\n").map(row => row.split(" ").map(Number));
  expect(rows.map(([time]) => time)).toEqual([0, 0.00025, 0.0005, 0.00075, 0.001]);
  rows.forEach(([, level], index) => expect(level).toBeCloseTo([0, 1, 0, -1, 0][index], 12));
  await expect(repeat).not.toBeChecked();
  const sampled = await text.inputValue();
  await editor.getByRole("button", { name: "OK", exact: true }).click();
  expect((await calls(page)).some(call => call.command === "apply_component_properties")).toBe(false);
  await properties.getByRole("button", { name: "OK", exact: true }).click();
  expect(await calls(page)).toContainEqual({ command: "apply_component_properties", args: {
    session: "owned-session", label: "Drive", value: "0", generatorSignal: { kind: "piecewiseLinear", values: [sampled, "0"] },
  } });
});

test("the Signal Editor opens, edits, previews, saves and applies a PWL waveform", async ({ page }) =>
{
  await start(page, "generator");
  await page.getByRole("button", { name: "Edit component properties" }).click();
  const properties = page.getByRole("dialog", { name: "Properties of VG", exact: true });
  const signalLink = properties.getByRole("button", { name: "Edit signal" });
  await signalLink.click();
  const editor = page.getByRole("dialog", { name: "Signal Editor", exact: true });
  await editor.getByRole("combobox", { name: "Waveform" }).selectOption("piecewiseLinear");
  const text = editor.getByRole("textbox", { name: "PWL text" });
  const accept = editor.getByRole("button", { name: "OK", exact: true });
  await editor.getByRole("button", { name: "Open…" }).click();
  await expect(text).toHaveValue("0 0\n1m 2\n2m 0\n");
  await expect(editor.getByRole("button", { name: "Save", exact: true })).toBeDisabled();
  await text.fill("FILE missing.pwl\n");
  await expect(editor.getByRole("alert")).toContainText("Cannot read FILE missing.pwl");
  await expect(accept).toBeDisabled();
  await text.fill("VALUE_SCALE_FACTOR=2\nFILE drive.pwl\n");
  await editor.getByRole("checkbox", { name: "Repeat entire table" }).check();
  await expect(editor.getByRole("img", { name: "Waveform preview in V" })).toContainText("2 V");
  await editor.getByRole("button", { name: "Save", exact: true }).click();
  expect(await calls(page)).toContainEqual({ command: "save_pwl_signal", args: {
    session: "owned-session", text: "VALUE_SCALE_FACTOR=2\nFILE drive.pwl\n", saveAs: false, repeatEntire: true
  } });
  await editor.getByRole("button", { name: "Save As…" }).click();
  await expect(editor.getByText("new-waveform.pwl")).toBeVisible();
  await text.fill("0 0\n1m 2\n");
  await editor.getByRole("button", { name: "New", exact: true }).click();
  const confirm = editor.getByRole("group", { name: "Unsaved PWL text" });
  await confirm.getByRole("button", { name: "Keep editing" }).click();
  await expect(text).toHaveValue("0 0\n1m 2\n");
  await editor.getByRole("button", { name: "New", exact: true }).click();
  await confirm.getByRole("button", { name: "Discard text" }).click();
  await expect(text).toHaveValue("");
  await expect(editor.getByRole("checkbox", { name: "Repeat entire table" })).not.toBeChecked();
  await text.fill("0 0\n1m 2\n");
  await expect(accept).toBeEnabled();
  await accept.click();
  await expect(signalLink).toHaveText("Piecewise linear…");
  await properties.getByRole("button", { name: "OK", exact: true }).click();
  expect(await calls(page)).toContainEqual({ command: "apply_component_properties", args: {
    session: "owned-session", label: "Drive", value: "0",
    generatorSignal: { kind: "piecewiseLinear", values: ["0 0\n1m 2\n", "0"] }
  } });
  await page.getByRole("button", { name: "Edit component properties" }).click();
  await signalLink.click();
  await expect(text).toHaveValue("0 0\n1m 2\n");
});

test("WAV path conversion changes only the draft and keeps the previous link on failure", async function wavPathConversion({ page })
{
  await start(page, "generator");
  await page.getByRole("button", { name: "Edit component properties" }).click();
  const properties = page.getByRole("dialog", { name: "Properties of VG", exact: true });
  const signalLink = properties.getByRole("button", { name: "Edit signal" });
  await signalLink.click();
  const editor = page.getByRole("dialog", { name: "Signal Editor", exact: true });
  const waveform = editor.getByRole("combobox", { name: "Waveform" });
  const original = await waveform.inputValue();
  await waveform.selectOption("wav");
  const absolute = editor.getByRole("checkbox", { name: "Use absolute path" });
  const choose = editor.getByRole("button", { name: "Choose WAV…" });
  const conversions = async () => (await calls(page)).filter(call => call.command === "convert_wav_signal_path").map(call => call.args);
  await absolute.check();
  await choose.click();
  await expect(editor.getByRole("alert")).toContainText("Cannot open WAV file bad.wav");
  expect(await calls(page)).toContainEqual({ command: "open_wav_signal", args: { session: "owned-session", absolute: true } });
  await absolute.uncheck();
  await choose.click();
  await expect(editor.getByText("drive.wav", { exact: true })).toBeVisible();
  expect(await conversions()).toEqual([]);
  await editor.getByLabel("Maximum level [V]").fill("3");
  await editor.getByRole("combobox", { name: "Channel" }).selectOption("1");
  await editor.getByLabel("Repeat waveform").check();
  await editor.getByLabel("Embed WAV in circuit").check();
  await absolute.check();
  const full = "C:\\Circuit\\drive.wav";
  await expect(editor.getByText(full, { exact: true })).toBeVisible();
  await page.evaluate(() => Reflect.set(window, "__noWavBase", true));
  await absolute.click();
  await expect(editor.getByRole("alert")).toContainText("needs the circuit directory");
  await expect(absolute).toBeChecked();
  await expect(editor.getByText(full, { exact: true })).toBeVisible();
  await page.evaluate(() => Reflect.set(window, "__noWavBase", false));
  await absolute.uncheck();
  await expect(editor.getByText("drive.wav", { exact: true })).toBeVisible();
  await expect(editor.getByLabel("Maximum level [V]")).toHaveValue("3");
  await expect(editor.getByRole("combobox", { name: "Channel" })).toHaveValue("1");
  await expect(editor.getByLabel("Repeat waveform")).toBeChecked();
  await expect(editor.getByLabel("Embed WAV in circuit")).toBeChecked();
  expect(await conversions()).toEqual([
    { session: "owned-session", path: "drive.wav", absolute: true },
    { session: "owned-session", path: full, absolute: false },
    { session: "owned-session", path: full, absolute: false }
  ]);
  await editor.getByRole("button", { name: "Cancel", exact: true }).click();
  await signalLink.click();
  await expect(waveform).toHaveValue(original);
  expect((await calls(page)).some(call => call.command === "apply_component_properties")).toBe(false);
});

test("the Signal Editor previews WAV channels, converts the reference and stages embedding", async ({ page }) =>
{
  await start(page, "generator");
  await page.getByRole("button", { name: "Edit component properties" }).click();
  const properties = page.getByRole("dialog", { name: "Properties of VG", exact: true });
  const signalLink = properties.getByRole("button", { name: "Edit signal" });
  await signalLink.click();
  const editor = page.getByRole("dialog", { name: "Signal Editor", exact: true });
  await editor.getByRole("combobox", { name: "Waveform" }).selectOption("wav");
  const choose = editor.getByRole("button", { name: "Choose WAV…" });
  const accept = editor.getByRole("button", { name: "OK", exact: true });
  await choose.click();
  await expect(editor.getByRole("alert")).toContainText("Cannot open WAV file bad.wav");
  await expect(accept).toBeDisabled();
  await choose.click();
  await expect(editor.getByText("drive.wav", { exact: true })).toBeVisible();
  const level = editor.getByLabel("Maximum level [V]");
  const channel = editor.getByRole("combobox", { name: "Channel" });
  const plot = editor.getByRole("img", { name: "Waveform preview in V" });
  await expect(channel).toHaveValue("0");
  await level.fill("4");
  await expect(plot).toContainText("2 V");
  await channel.selectOption("2");
  await expect(plot).toContainText("4 V");
  await editor.getByRole("checkbox", { name: "Use absolute path" }).check();
  await expect(editor.getByText("C:\\Circuit\\drive.wav", { exact: true })).toBeVisible();
  expect(await calls(page)).toContainEqual({ command: "convert_wav_signal_path", args: {
    session: "owned-session", path: "drive.wav", absolute: true
  } });
  await editor.getByRole("checkbox", { name: "Embed WAV in circuit" }).check();
  await editor.getByRole("checkbox", { name: "Repeat waveform" }).check();
  await accept.click();
  await expect(signalLink).toHaveText("WAV file…");
  expect((await calls(page)).filter(({ command }) => command === "apply_component_properties")).toEqual([]);
  await properties.getByRole("button", { name: "OK", exact: true }).click();
  expect(await calls(page)).toContainEqual({ command: "apply_component_properties", args: {
    session: "owned-session", label: "Drive", value: "0",
    generatorSignal: { kind: "wav", values: ["C:\\Circuit\\drive.wav", "4", "2", "1", "1", "1"] }
  } });
});

test("the Signal Editor plays PCM, pauses and stops, and discards audio after reselection or close", async ({ page }) =>
{
  await start(page, "wav-playback");
  await page.getByRole("button", { name: "Edit component properties" }).click();
  await page.getByRole("button", { name: "Edit signal" }).click();
  const editor = page.getByRole("dialog", { name: "Signal Editor", exact: true });
  const controls = editor.getByRole("group", { name: "WAV playback" });
  const play = controls.getByRole("button", { name: "Play", exact: true });
  const pause = controls.getByRole("button", { name: "Pause", exact: true });
  const stop = controls.getByRole("button", { name: "Stop", exact: true });
  const choose = editor.getByRole("button", { name: "Choose WAV…" });
  const audio = controls.locator("audio");
  const time = () => audio.evaluate((player: HTMLAudioElement) => player.currentTime);

  await expect(editor.getByRole("checkbox", { name: "Use absolute path" })).toBeDisabled();
  expect((await calls(page)).some(call => call.command === "convert_wav_signal_path")).toBe(false);
  await play.click();
  await expect.poll(time).toBeGreaterThan(0);
  await pause.click();
  expect(await audio.evaluate((player: HTMLAudioElement) => player.paused)).toBe(true);
  const pausedTime = await time();
  await play.click();
  await expect.poll(time).toBeGreaterThan(pausedTime);
  expect((await calls(page)).filter(({ command }) => command === "read_wav_signal_audio")).toEqual([
    { command: "read_wav_signal_audio", args: { session: "owned-session", path: "<embedded>", absolute: false } }
  ]);
  await stop.click();
  await expect(audio).not.toHaveAttribute("src");
  expect(await time()).toBe(0);

  await choose.click();
  await play.click();
  await expect.poll(async () => (await calls(page)).some(({ command, args }) =>
    command === "read_wav_signal_audio" && args.path === "deferred.wav")).toBe(true);
  const pending = await audio.elementHandle();
  await choose.click();
  await expect(editor.getByText("linked.wav", { exact: true })).toBeVisible();
  await page.evaluate(() => (window as unknown as { __releaseWavAudio: () => void }).__releaseWavAudio());
  await expect(play).toBeEnabled();
  await expect(audio).not.toHaveAttribute("src");
  await expect.poll(() => pending.evaluate((player: HTMLAudioElement) => ({
    paused: player.paused, source: player.getAttribute("src")
  }))).toEqual({ paused: true, source: null });
  await pending.dispose();

  await play.click();
  await expect.poll(time).toBeGreaterThan(0);
  await choose.click();
  await expect(pause).toBeEnabled();
  const previous = await audio.elementHandle();
  const waveform = editor.getByRole("combobox", { name: "Waveform" });
  await waveform.selectOption("sine");
  await expect(controls).toHaveCount(0);
  await expect.poll(() => previous.evaluate((player: HTMLAudioElement) => ({
    paused: player.paused, source: player.getAttribute("src")
  }))).toEqual({ paused: true, source: null });
  await previous.dispose();
  await waveform.selectOption("wav");
  await play.click();
  await expect.poll(time).toBeGreaterThan(0);
  const active = await audio.elementHandle();
  await editor.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(editor).toHaveCount(0);
  await expect.poll(() => active.evaluate((player: HTMLAudioElement) => ({
    paused: player.paused, source: player.getAttribute("src")
  }))).toEqual({ paused: true, source: null });
  await active.dispose();
});

test("the Signal Editor previews unfiltered noise and retains its draft until Properties applies", async ({ page }) =>
{
  await start(page, "generator");
  await page.getByRole("button", { name: "Edit component properties" }).click();
  const properties = page.getByRole("dialog", { name: "Properties of VG", exact: true });
  const edit = properties.getByRole("button", { name: "Edit signal" });
  await edit.click();
  const editor = page.getByRole("dialog", { name: "Signal Editor", exact: true });
  await editor.getByRole("combobox", { name: "Waveform" }).selectOption("noise");
  await expect(editor.getByRole("combobox", { name: "Mode" })).toHaveValue("0");
  const accept = editor.getByRole("button", { name: "OK", exact: true });
  await expect(editor.getByRole("alert")).toContainText("noise smoothing filter");
  await expect(accept).toBeDisabled();
  await editor.getByRole("checkbox", { name: "Smoothing filter" }).uncheck();
  await editor.getByLabel("RMS [V]").fill("-1");
  await expect(editor.getByRole("alert")).toContainText("RMS level must be nonnegative");
  await editor.getByLabel("RMS [V]").fill("2");
  await editor.getByLabel("Bandwidth [Hz]").fill("1k");
  const plot = editor.getByRole("img", { name: "Waveform preview in V" });
  await expect(plot).toContainText("-2 V");
  await accept.click();
  await expect(edit).toHaveText("Noise…");
  expect((await calls(page)).filter(({ command }) => command === "apply_component_properties")).toEqual([]);
  await properties.getByRole("button", { name: "OK", exact: true }).click();
  expect(await calls(page)).toContainEqual({ command: "apply_component_properties", args: {
    session: "owned-session", label: "Drive", value: "0",
    generatorSignal: { kind: "noise", values: ["0", "0", "2", "1k"] }
  } });
});

test("the Signal Editor ignores late previews and cancellation stays local", async ({ page }) =>
{
  await start(page, "current-generator");
  const open = page.getByRole("button", { name: "Edit component properties" });
  await open.click();
  const properties = page.getByRole("dialog", { name: "Properties of IG", exact: true });
  const signalLink = properties.getByRole("button", { name: "Edit signal" });
  await signalLink.click();
  const editor = page.getByRole("dialog", { name: "Signal Editor", exact: true });
  const amplitude = editor.getByLabel("Amplitude [A]");
  const plot = editor.getByRole("img", { name: "Waveform preview in A" });
  const acceptable = editor.getByRole("button", { name: "OK", exact: true });
  await amplitude.fill("bad");
  await expect(editor.getByRole("alert")).toContainText("amplitude is invalid");
  await expect(acceptable).toBeDisabled();
  await amplitude.fill("old");
  await expect.poll(async () => (await calls(page)).some(({ command, args }) =>
    command === "preview_component_signal" && (args.generatorSignal as GeneratorSignal).values[0] === "old")).toBe(true);
  await amplitude.fill("4");
  await expect(plot).toContainText("4 A");
  await page.evaluate(() => (window as unknown as { __releaseSignalPreview: () => void }).__releaseSignalPreview());
  await expect(editor.getByRole("alert")).toHaveCount(0);
  await expect(acceptable).toBeEnabled();
  await page.keyboard.press("Escape");
  await expect(editor).toHaveCount(0);
  await expect(signalLink).toHaveText("Sine…");
  await expect(signalLink).toBeFocused();
  await signalLink.click();
  await expect(amplitude).toHaveValue("1");
  await amplitude.fill("5");
  await expect(plot).toContainText("5 A");
  await acceptable.click();
  await properties.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(properties).toHaveCount(0);
  expect((await calls(page)).filter(({ command }) => command === "apply_component_properties")).toEqual([]);
  await open.click();
  await signalLink.click();
  await expect(amplitude).toHaveValue("1");
});

test("Properties cancel and Escape preserve fields and do not dispatch file or circuit shortcuts", async ({ page }) =>
{
  await start(page);
  const open = page.getByRole("button", { name: "Edit component properties", exact: true });
  await open.click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Label", { exact: true }).fill("DISCARDED");
  await dialog.getByLabel("Value", { exact: true }).fill("9k");
  await page.keyboard.press("Control+n");
  await page.keyboard.press("Control+s");
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(open).toBeFocused();
  expect((await calls(page)).filter((call) => ["apply_component_properties", "edit", "new_document", "save_document"].includes(call.command))).toEqual([]);
  expect(await calls(page)).toContainEqual({ command: "cancel_component_properties", args: { session: "owned-session" } });
  await open.click();
  await expect(dialog.getByLabel("Label", { exact: true })).toHaveValue("R1");
  await expect(dialog.getByLabel("Value", { exact: true })).toHaveValue("1k");
});

test("a refused Properties apply retains the draft for correction", async ({ page }) =>
{
  await start(page);
  await page.getByRole("button", { name: "Edit component properties", exact: true }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Label", { exact: true }).fill("R3");
  await dialog.getByLabel("Value", { exact: true }).fill("bad");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog.getByRole("alert")).toContainText("Owned value is invalid");
  await expect(dialog.getByLabel("Label", { exact: true })).toHaveValue("R3");
  await expect(page.locator('[data-part-id="1"] .part-label')).toHaveText("R1");
  await dialog.getByLabel("Value", { exact: true }).fill("3k");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.locator('[data-part-id="1"] .part-label')).toHaveText("R3");
});

for (const mode of ["none", "multiple", "locked"])
{
  test(`Properties refuses ${mode} selection`, async ({ page }) =>
  {
    await start(page, mode);
    await page.getByRole("menuitem", { name: "Edit", exact: true }).click();
    await expect(page.getByRole("menuitem", { name: "Properties...", exact: true })).toBeDisabled();
  });
}

test("a saved high/low switch submits an explicit low and its new caption", async ({ page }) =>
{
  await start(page, "digital-switch");
  await page.getByRole("button", { name: "Edit component properties" }).click();
  const dialog = page.getByRole("dialog", { name: "Properties of HighLowSwitch" });
  await expect(dialog.getByLabel("Saved logic level")).toHaveValue("1");
  await dialog.getByLabel("Saved logic level").selectOption("0");
  await dialog.getByLabel("Label", { exact: true }).fill("InputB");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect(await calls(page)).toContainEqual({ command: "apply_component_properties",
    args: { session: "owned-session", label: "InputB", value: "", switchHigh: false } });
});
