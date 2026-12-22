import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot } from "../src/types";
import type { Snapshot } from "../src/types";

type Call = { command: string; args: Record<string, unknown> };

async function start(page: Page, mode: "voltage" | "current" | "native-generator", value: string)
{
  await mockTauri(page, ({ empty, analysis, mode, value }) =>
  {
    const state: Snapshot = { ...empty, interactiveOwner: "document-1:[]", selected: [1], parts: [{ id: 1,
      kind: mode === "current" ? "I" : mode === "voltage" ? "V" : "VG", label: mode === "current" ? "I1" : "V1", value,
      at: { x: 10, y: 10 }, rotation: "None", mirrored: false, hidden: false, locked: false, pins: [{ name: "1", offset: { x: 0, y: 0 } }] }] };
    if (mode === "native-generator") { state.format = "tsc"; }
    const unit = mode === "current" ? "A" : "V";
    const calls: Call[] = [];
    Object.assign(window, { isTauri: true, __draftCalls: calls, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      calls.push({ command, args });
      if (command === "analysis_status") { return analysis; }
      if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
      if (command === "component_properties")
      {
        return { session: "draft-session", part: structuredClone(state.parts[0]), draft_source_unit: unit,
          generator_signal: mode === "native-generator" ? { kind: "sine", values: ["1", "200", "-90"] } : undefined };
      }
      if (command === "preview_component_signal") { return { unit, points: [[0, 0], [0.005, 1], [0.01, 0]] }; }
      if (command === "preview_draft_source")
      {
        const text = args.value as string;
        if (args.duration === "0") { throw new Error("Preview time must be positive."); }
        if (text.includes("bad")) { throw new Error("Invalid number 'bad' in SIN amplitude."); }
        if (text.includes("late"))
        {
          await new Promise<void>((resolve) => Object.assign(window, { __releaseDraftPreview: resolve }));
          throw new Error("Invalid number 'late'.");
        }
        return { unit, points: [[0, 0], [0.0005, 3], [0.001, -1]] };
      }
      if (command === "apply_component_properties")
      {
        state.parts[0].value = args.value as string;
        state.parts[0].label = args.label as string;
        state.modified = true;
      }
      return structuredClone(state);
    } } });
  }, { empty: emptySnapshot, analysis: emptyAnalysis, mode, value });
  await page.goto("/");
}

async function calls(page: Page): Promise<Call[]>
{
  return page.evaluate(() => (window as unknown as { __draftCalls: Call[] }).__draftCalls);
}

const previews = async (page: Page) => (await calls(page)).filter(({ command }) => command === "preview_draft_source");
const applies = async (page: Page) => (await calls(page)).filter(({ command }) => command === "apply_component_properties");

function locate(page: Page, kind: string)
{
  const properties = page.getByRole("dialog", { name: `Properties of ${kind}`, exact: true });
  const editor = page.getByRole("dialog", { name: "Signal Editor", exact: true });
  return {
    open: page.getByRole("button", { name: "Edit component properties" }),
    properties, editor,
    signal: properties.getByRole("button", { name: "Edit signal" }),
    rawValue: properties.getByLabel("Value", { exact: true }),
    waveform: editor.getByRole("combobox", { name: "Waveform", exact: true }),
    field: (name: string) => editor.getByLabel(name, { exact: true }),
    result: editor.locator("output"),
    accept: editor.getByRole("button", { name: "OK", exact: true }),
    alert: editor.getByRole("alert")
  };
}

test("draft sine keeps DC/AC clauses, previews with an editable time and commits only through Properties OK", async ({ page }) =>
{
  await start(page, "voltage", "DC 1 AC 1 0 SIN(0 1 1k 0 0 0)");
  const ui = locate(page, "V");
  await ui.open.click();
  await expect(ui.rawValue).toHaveValue("DC 1 AC 1 0 SIN(0 1 1k 0 0 0)");
  await expect(ui.signal).toHaveText("Sine…");
  await ui.signal.click();
  await expect(ui.waveform).toHaveValue("sine");
  await expect(ui.editor.getByText("DC 1 AC 1 0", { exact: true })).toBeVisible();
  await expect(ui.field("Offset [V]")).toHaveValue("0");
  await expect(ui.field("Amplitude [V]")).toHaveValue("1");
  await expect(ui.field("Frequency [Hz]")).toHaveValue("1k");
  await expect(ui.field("Delay [s]")).toHaveCount(0);
  await ui.editor.getByRole("checkbox", { name: "Advanced parameters" }).check();
  await expect(ui.field("Damping [1/s]")).toHaveValue("0");
  await expect(ui.field("Phase [°]")).toHaveValue("0");

  await ui.field("Amplitude [V]").fill("2");
  await ui.field("Phase [°]").fill("90");
  await expect(ui.result).toHaveText("DC 1 AC 1 0 SIN(0 2 1k 0 0 90)");
  const plot = ui.editor.getByRole("img", { name: "Signal preview in V" });
  await expect(plot).toContainText("3 V");
  await expect(plot).toContainText("-1 V");
  expect(await previews(page)).toContainEqual({ command: "preview_draft_source",
    args: { session: "draft-session", value: "DC 1 AC 1 0 SIN(0 2 1k 0 0 90)", duration: "1m" } });

  await ui.field("Preview time [s]").fill("0");
  await expect(ui.alert).toContainText("Preview time must be positive");
  await expect(ui.accept).toBeDisabled();
  await ui.field("Preview time [s]").fill("");
  await expect(ui.alert).toContainText("Enter a preview time.");
  await ui.field("Preview time [s]").fill("2m");
  await expect(plot).toBeVisible();
  await expect(ui.accept).toBeEnabled();
  expect(await previews(page)).toContainEqual({ command: "preview_draft_source",
    args: { session: "draft-session", value: "DC 1 AC 1 0 SIN(0 2 1k 0 0 90)", duration: "2m" } });

  await ui.accept.click();
  await expect(ui.editor).toHaveCount(0);
  await expect(ui.rawValue).toHaveValue("DC 1 AC 1 0 SIN(0 2 1k 0 0 90)");
  expect(await applies(page)).toEqual([]);
  await ui.properties.getByRole("button", { name: "OK", exact: true }).click();
  await expect(ui.properties).toHaveCount(0);
  expect(await applies(page)).toEqual([{ command: "apply_component_properties",
    args: { session: "draft-session", label: "V1", value: "DC 1 AC 1 0 SIN(0 2 1k 0 0 90)" } }]);

  await ui.open.click();
  await expect(ui.rawValue).toHaveValue("DC 1 AC 1 0 SIN(0 2 1k 0 0 90)");
  await ui.signal.click();
  await expect(ui.field("Amplitude [V]")).toHaveValue("2");
  await expect(ui.field("Phase [°]")).toHaveValue("90");
});

test("draft pulse, EXP, SFAM and SFFM build exact SPICE text after a DC value and refuse incomplete fields", async ({ page }) =>
{
  await start(page, "voltage", "5");
  const ui = locate(page, "V");
  await ui.open.click();
  await expect(ui.signal).toHaveText("DC/AC only…");
  await ui.signal.click();
  await expect(ui.waveform).toHaveValue("none");
  await expect(ui.result).toHaveText("5");

  await ui.waveform.selectOption("pulse");
  await expect(ui.field("Low level [V]")).toBeVisible();
  await expect(ui.field("Pulse width [s]")).toBeVisible();
  await expect(ui.field("Rise time [s]")).toHaveCount(0);
  await ui.editor.getByRole("checkbox", { name: "Advanced parameters" }).check();
  await ui.field("Rise time [s]").fill("10n");
  await ui.field("High level [V]").fill("3.3");
  await expect(ui.result).toHaveText("5 PULSE(0 3.3 0 10n 1u 0.5m 1m)");
  await ui.field("Period (optional) [s]").fill("");
  await expect(ui.result).toHaveText("5 PULSE(0 3.3 0 10n 1u 0.5m)");
  await expect.poll(async () => (await previews(page)).some(({ args }) => args.value === "5 PULSE(0 3.3 0 10n 1u 0.5m)")).toBe(true);

  await ui.field("Low level [V]").fill("");
  await expect(ui.alert).toHaveText("Enter Low level [V].");
  await expect(ui.accept).toBeDisabled();
  await ui.field("Low level [V]").fill("1 2");
  await expect(ui.alert).toContainText("Low level [V] must be one value");
  await expect(ui.accept).toBeDisabled();
  await ui.field("Low level [V]").fill("1".repeat(250));
  await expect(ui.alert).toContainText("the limit is 256");
  await expect(ui.accept).toBeDisabled();
  expect((await previews(page)).some(({ args }) => (args.value as string).length > 256)).toBe(false);

  await ui.waveform.selectOption("sfam");
  await expect(ui.field("Carrier frequency [Hz]")).toBeVisible();
  await expect(ui.result).toHaveText("5 SFAM(0 1 10k 0.5 1k)");
  await ui.waveform.selectOption("sffm");
  await ui.field("Modulation index").fill("3");
  await expect(ui.result).toHaveText("5 SFFM(0 1 10k 3 1k)");
  await ui.waveform.selectOption("exp");
  await ui.field("Pulsed level [V]").fill("-2");
  await expect(ui.result).toHaveText("5 EXP(0 -2 0 100u 0.5m 100u)");
  await expect(ui.editor.getByRole("img", { name: "Signal preview in V" })).toBeVisible();
  await ui.accept.click();
  await expect(ui.rawValue).toHaveValue("5 EXP(0 -2 0 100u 0.5m 100u)");
  await expect(ui.signal).toHaveText("Exponential…");
  await ui.properties.getByRole("button", { name: "OK", exact: true }).click();
  expect(await applies(page)).toEqual([{ command: "apply_component_properties",
    args: { session: "draft-session", label: "V1", value: "5 EXP(0 -2 0 100u 0.5m 100u)" } }]);
});

test("draft current source defaults optional sine fields, shows native errors and ignores late previews", async ({ page }) =>
{
  await start(page, "current", "SINE(0 1 1k)");
  const ui = locate(page, "I");
  await ui.open.click();
  await ui.signal.click();
  const advanced = ui.editor.getByRole("checkbox", { name: "Advanced parameters" });
  await expect(advanced).not.toBeChecked();
  await advanced.check();
  await expect(ui.field("Delay [s]")).toHaveValue("0");
  await ui.field("Delay [s]").fill("");
  await expect(advanced).toBeDisabled();
  await expect(ui.alert).toHaveText("Enter Delay [s].");
  await expect(ui.accept).toBeDisabled();
  await ui.field("Delay [s]").fill("0");
  await ui.field("Damping [1/s]").fill("0");
  await ui.field("Phase [°]").fill("0");
  await expect(advanced).toBeEnabled();
  const plot = ui.editor.getByRole("img", { name: "Signal preview in A" });
  await expect(plot).toContainText("3 A");
  await expect(ui.result).toHaveText("SIN(0 1 1k 0 0 0)");

  await ui.field("Amplitude [A]").fill("bad");
  await expect(ui.alert).toContainText("Invalid number 'bad' in SIN amplitude.");
  await expect(ui.accept).toBeDisabled();
  await ui.field("Amplitude [A]").fill("late");
  await expect.poll(async () => (await previews(page)).some(({ args }) => args.value === "SIN(0 late 1k 0 0 0)")).toBe(true);
  await ui.field("Amplitude [A]").fill("4m");
  await expect(plot).toBeVisible();
  await page.evaluate(() => (window as unknown as { __releaseDraftPreview: () => void }).__releaseDraftPreview());
  await expect(ui.alert).toHaveCount(0);
  await expect(ui.accept).toBeEnabled();
  await expect(ui.result).toHaveText("SIN(0 4m 1k 0 0 0)");

  await page.keyboard.press("Escape");
  await expect(ui.editor).toHaveCount(0);
  await expect(ui.rawValue).toHaveValue("SINE(0 1 1k)");
  await ui.properties.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(ui.properties).toHaveCount(0);
  expect(await applies(page)).toEqual([]);
});

test("unsupported draft text is never dropped without choosing Replace", async ({ page }) =>
{
  await start(page, "voltage", "DC 1 PWL(0 0 1m 1)");
  const ui = locate(page, "V");
  await ui.open.click();
  await expect(ui.signal).toHaveText("Custom text…");
  await ui.signal.click();
  await expect(ui.editor.getByText("PWL(…) is not a Pulse, Sine, EXP, SFAM or SFFM function", { exact: false })).toBeVisible();
  await expect(ui.field("Low level [V]")).toBeDisabled();
  await expect(ui.accept).toBeDisabled();
  await expect(ui.editor.getByText("Choose Replace to preview a new signal")).toBeVisible();
  // Longer than the 100 ms preview debounce: nothing may be sampled before Replace is chosen.
  await page.waitForTimeout(300);
  expect(await previews(page)).toEqual([]);

  await ui.editor.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(ui.rawValue).toHaveValue("DC 1 PWL(0 0 1m 1)");
  await ui.signal.click();
  await ui.editor.getByRole("checkbox", { name: "Replace the entire value with this signal" }).check();
  await expect(ui.field("Low level [V]")).toBeEnabled();
  await expect(ui.result).toHaveText("PULSE(0 1 0 1u 1u 0.5m 1m)");
  await expect(ui.editor.getByRole("img", { name: "Signal preview in V" })).toBeVisible();
  await ui.accept.click();
  await expect(ui.rawValue).toHaveValue("PULSE(0 1 0 1u 1u 0.5m 1m)");
  await ui.properties.getByRole("button", { name: "OK", exact: true }).click();
  expect(await applies(page)).toEqual([{ command: "apply_component_properties",
    args: { session: "draft-session", label: "V1", value: "PULSE(0 1 0 1u 1u 0.5m 1m)" } }]);
});

test("native .TSC generators keep the structured Signal Editor even if a draft unit is reported", async ({ page }) =>
{
  await start(page, "native-generator", "0");
  const ui = locate(page, "VG");
  await ui.open.click();
  await expect(ui.signal).toHaveCount(1);
  await expect(ui.signal).toHaveText("Sine…");
  await ui.signal.click();
  await expect(ui.field("Phase [°]")).toHaveValue("-90");
  await expect(ui.field("Preview time [s]")).toHaveCount(0);
  await expect(ui.editor.getByRole("img", { name: "Waveform preview in V" })).toBeVisible();
  expect(await previews(page)).toEqual([]);
});
