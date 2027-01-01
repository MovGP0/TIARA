import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import { emptySnapshot } from "../src/types";
import { emptyAnalysis } from "../src/analysis";
import type { Action, Channel } from "../src/instruments/types";
import type { PreferenceAction, PreferenceRecord } from "../src/instruments/preferenceTypes";

type Sample = { type: "open" | "short" | "finite"; sample: number; settled: boolean;
  impedance?: { magnitude?: number; phase?: number; real?: number } } | "failed" | "missing";
type Feed = { sample?: Sample; reads: number };

async function feed(page: Page, sample: Sample)
{
  await page.evaluate(value =>
  {
    (window as Window & { feed?: Feed }).feed = { sample: value, reads: 0 };
  }, sample);
}

async function waitForRead(page: Page)
{
  await expect.poll(() => page.evaluate(() => (window as Window & { feed?: Feed }).feed?.reads)).toBeGreaterThan(0);
}

async function open(page: Page, connected = true)
{
  await mockTauri(page, ({ empty, analysis, connected }) =>
  {
    const parts = [120, 1000].map((frequency, index) => ({
      id: index + 1, hidden: false, locked: false, mirrored: false, rotation: "None", kind: "ImpedanceMeter",
      label: index === 0 ? "ZM1" : "ZM2", value: String(frequency), at: { x: 8 + index * 24, y: 12 }, pins: [],
    }));
    const meters = parts.map(({ id, value }) => ({ id, supportsDc: id === 1, connected,
      settings: { mode: "impedance", frequencyHz: Number(value) } }));
    const documents = ["Source", "Other"].map(name => ({ name, id: name, modified: false }));
    const snapshot = { ...empty, documentId: "Source", interactiveOwner: "Source:[]", format: "tsc", parts,
      selected: [1], impedanceMeters: meters, documents };
    let session: string | null = null;
    let revision = 0;
    let next = 0;
    const devices = new Map<string, Channel[]>();
    const records = new Map<number, PreferenceRecord<"impedance">>();
    const saved = (action: PreferenceAction<"impedance">) =>
    {
      const slot = action.key.slot;
      const defaults: PreferenceRecord<"impedance"> = { version: 1, slot, revision: 0,
        profile: { device: "impedance", settings: { mode: "impedance", frequencyHz: 1000 } } };
      const record = records.get(slot) ?? defaults;
      if (action.type === "read") { return record; }
      if (record.revision !== action.revision) { throw new Error("Stale settings"); }
      const updated = { ...record, revision: record.revision + 1,
        profile: action.type === "save" ? action.profile : defaults.profile };
      records.set(slot, updated);
      return updated;
    };
    const instrument = (action: Action) =>
    {
      let added: string | null = null;
      if ("target" in action && (session !== action.target.session || String(revision) !== action.target.revision))
      {
        throw new Error("Stale instrument target");
      }
      switch (action.type)
      {
        case "status": break;
        case "start": session = "Source/" + ++next; revision++; break;
        case "stop": session = null; devices.clear(); revision++; break;
        case "add": added = String(++next); devices.set(added, action.channels); revision++; break;
        case "remove": devices.delete(action.instance); revision++; break;
        case "update": devices.set(action.instance, action.channels); revision++; break;
        case "measure": return { type: "measurements", target: action.target, readings:
          [...devices].flatMap(([instance, channels]) => channels.flatMap(({ number, port }) =>
          {
            if (port.type !== "schematicImpedance" || !port.settings) { throw new Error("Expected existing schematic drive"); }
            const result = { instance, channel: number, sample: 2, settled: true };
            const feed = (window as Window & { feed?: Feed }).feed;
            if (port.meter === 1 && feed?.sample)
            {
              feed.reads++;
              if (feed.sample === "failed") { throw new Error("Interference at ZM1"); }
              if (feed.sample === "missing") { return []; }
              return { ...result, ...feed.sample };
            }
            if (port.settings.mode === "resistance") { return { ...result, type: "open" }; }
            const frequency = port.settings.frequencyHz;
            if (frequency === 500) { return { ...result, type: "short" }; }
            if (frequency === 600) { throw new Error("Test signal interference"); }
            const x = 2 * Math.PI * frequency * 0.01;
            return { ...result, type: "finite", impedance: { real: 0, imaginary: x, magnitude: x, phase: 90 } };
          })) };
        default: throw new Error("Unexpected sampling mode");
      }
      return { type: "status", added, status: { owner: "Source:[]", revision: String(revision), session,
        ready: !!session, mode: session ? { type: "impedance" } : null,
        ports: ["impedance", "schematicImpedance"], devices: [...devices].map(([instance, channels]) => ({ instance, channels })) } };
    };
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      switch (command)
      {
        case "instrument_preferences": return structuredClone(saved(args.action as PreferenceAction<"impedance">));
        case "instrument_action": return structuredClone(instrument(args.action as Action));
        case "analysis_status": return analysis;
        case "library_snapshot": return { installed: true, totalModels: 0, categories: [], groups: [] };
        case "interactive_status": return { owner: snapshot.interactiveOwner, epoch: "1", mode: "ac", running: false, busy: false, analysis };
        case "edit": snapshot.selected = [(args.edit as { id: number }).id]; break;
        case "activate_document": snapshot.documentId = String(args.id); snapshot.interactiveOwner = args.id + ":[]"; break;
      }
      return structuredClone(snapshot);
    } } });
  }, { empty: emptySnapshot, analysis: emptyAnalysis, connected });
  await page.goto("/");
  const launch = page.getByRole("button", { name: "Open impedance meter" });
  await launch.click();
  const panel = page.getByRole("region", { name: "Impedance meter ZM1" });
  return { panel, launch, field: panel.getByLabel("Test frequency"), output: panel.locator("output") };
}

test("a schematic meter shows phase, holds, stops, resets and restores its own settings", async ({ page }, info) =>
{
  const { panel, field, output, launch } = await open(page);
  await expect(output).toHaveText("7.53982 Ω");
  await expect(panel).toContainText("Phase 90°");
  await field.fill("2 kHz");
  await field.press("Enter");
  await expect(output).toHaveText("125.664 Ω");
  await panel.screenshot({ path: info.outputPath("meter.png") });
  const button = (name: string) => panel.getByRole("button", { name, exact: true });
  await button("Hold").press("Space");
  await expect(panel).toContainText("held");
  await expect(field).toBeDisabled();
  await expect(output).toHaveText("125.664 Ω");
  await button("Release").press("Enter");
  await expect(panel).toContainText("live");
  await button("Stop").click();
  await expect(output).toHaveText("—");
  await button("Run").click();
  await expect(output).toHaveText("125.664 Ω");
  await button("Close meter ZM1").click();
  await launch.click();
  await expect(field).toHaveValue("2 kHz");
  await button("Use schematic (120 Hz)").click();
  await expect(output).toHaveText("7.53982 Ω");
  await button("DC Ω").click();
  await expect(output).toHaveText("Open");
  await button("Reset").click();
  await expect(field).toHaveValue("1 kHz");
  await expect(output).toHaveText("62.8319 Ω");
});

test("impedance units follow the measurement and remain stable on Hold", async ({ page }) =>
{
  const { field, panel, output } = await open(page);
  await field.fill("1 mHz");
  await field.press("Enter");
  await expect(output).toHaveText("62.8319 µΩ");
  await panel.getByRole("button", { name: "Hold" }).click();
  await expect(output).toHaveText("62.8319 µΩ");
  await panel.getByRole("button", { name: "Release" }).click();
  await field.fill("100 kHz");
  await field.press("Enter");
  await expect(output).toHaveText("6.28319 kΩ");
});

test("bad input, shorts and excitation errors never appear as numeric impedance", async ({ page }) =>
{
  const { panel, output, field } = await open(page);
  await field.fill("0");
  await field.press("Enter");
  await expect(panel.getByRole("alert")).toBeVisible();
  await field.press("Escape");
  await expect(field).toHaveValue("120 Hz");
  await field.fill("500");
  await field.press("Enter");
  await expect(output).toHaveText("Short");
  await field.fill("600");
  await field.press("Enter");
  await expect(panel).toContainText("Test signal interference");
  await expect(output).toHaveCount(0);
  await panel.getByRole("button", { name: "Freq", exact: true }).click();
  await expect(output).toHaveText("62.8319 Ω");
});

test("two meter panels keep separate controls and close when a different circuit becomes active", async ({ page }) =>
{
  const { panel, output } = await open(page);
  await expect(output).toHaveText("7.53982 Ω");
  await page.locator('[data-part-id="2"] .part-value').click();
  const other = page.getByRole("region", { name: "Impedance meter ZM2" });
  await expect(other).toBeFocused();
  await expect(other.locator("output")).toHaveText("62.8319 Ω");
  await expect(other.getByRole("button", { name: "DC Ω" })).toHaveCount(0);
  await page.getByRole("tab", { name: "Impedance meter · ZM1", exact: true }).click();
  await panel.getByRole("button", { name: "Hold" }).click();
  await page.locator('[data-part-id="1"] .part-value').click();
  await expect(panel).toBeFocused();
  await expect(panel).toContainText("held");
  await expect(page.locator(".vi-panel")).toHaveCount(2);
  await page.getByRole("tab", { name: "Impedance meter · ZM2", exact: true }).click();
  await other.getByRole("button", { name: "Freq", exact: true }).click();
  await expect(other.locator("output")).toHaveText("628.319 Ω");
  await page.getByRole("tab", { name: "Impedance meter · ZM1", exact: true }).click();
  await expect(output).toHaveText("7.53982 Ω");
  await page.getByRole("tab", { name: "Other" }).click();
  await expect(panel).toHaveCount(0);
  await expect(other).toHaveCount(0);
});

test("a missing lead gives a disconnected state and clears the display", async ({ page }) =>
{
  const { panel, output } = await open(page, false);
  await expect(panel).toContainText("disconnected");
  await expect(output).toHaveCount(0);
  await expect(panel.getByRole("button", { name: "Next" })).toHaveCount(0);
});

test("Next ignores cached and unsettled readings and holds one fresh AC pair independently", async ({ page }) =>
{
  const { panel, output, field } = await open(page);
  const button = (name: string) => panel.getByRole("button", { name, exact: true });
  await expect(output).toHaveText("7.53982 Ω");
  await button("Hold").click();
  await feed(page, { type: "finite", sample: 2, settled: true, impedance: { magnitude: 11, phase: 40 } });
  await button("Next").press("Space");
  await waitForRead(page);
  await expect(button("Next")).toBeDisabled();
  await feed(page, { type: "finite", sample: 1, settled: false, impedance: { magnitude: 15, phase: -15 } });
  await waitForRead(page);
  await expect(panel).toContainText("Waiting for a stable reading");
  await expect(field).toBeDisabled();
  await expect(output).toHaveText("7.53982 Ω");
  await expect(panel).toContainText("Phase 90°");
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await panel.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/compact-next.png" });
  }
  await page.locator('[data-part-id="2"] .part-value').click();
  const other = page.getByRole("region", { name: "Impedance meter ZM2" });
  await expect(other.locator("output")).toHaveText("62.8319 Ω");
  await other.getByRole("button", { name: "Freq", exact: true }).click();
  await expect(other.locator("output")).toHaveText("628.319 Ω");
  await page.getByRole("tab", { name: "Impedance meter · ZM1", exact: true }).click();
  await expect(output).toHaveText("7.53982 Ω");
  await feed(page, { type: "finite", sample: 2, settled: true, impedance: { magnitude: 15, phase: -15 } });
  await expect(output).toHaveText("15 Ω");
  await expect(panel).toContainText("Phase -15°");
  await expect(button("Next")).toBeEnabled();
  await expect(panel).toContainText("held");
  await page.getByRole("tab", { name: "Impedance meter · ZM2", exact: true }).click();
  await expect(other).toContainText("live");
  await feed(page, { type: "short", sample: 3, settled: true });
  await other.getByRole("button", { name: "Freq", exact: true }).click();
  await expect(other.locator("output")).toHaveText("6.28319 kΩ");
  await page.getByRole("tab", { name: "Impedance meter · ZM1", exact: true }).click();
  await expect(output).toHaveText("15 Ω");
  await button("Release").click();
  await expect(output).toHaveText("Short");
});

test("DC Next requires no phase and Stop or Release cancels the pending hold", async ({ page }) =>
{
  const { panel, output } = await open(page);
  const button = (name: string) => panel.getByRole("button", { name, exact: true });
  await button("DC Ω").click();
  await expect(output).toHaveText("Open");
  await button("Hold").click();
  await feed(page, { type: "finite", sample: 3, settled: true, impedance: { real: 470 } });
  await button("Next").click();
  await expect(output).toHaveText("470 Ω");
  await expect(panel).toContainText("DC resistance");
  await expect(panel).not.toContainText("Phase");
  await feed(page, { type: "open", sample: 4, settled: false });
  await button("Next").click();
  await waitForRead(page);
  await expect(output).toHaveText("470 Ω");
  await button("Release").click();
  await expect(output).toHaveText("Open");
  await expect(panel).toContainText("live");
  await button("Hold").click();
  await feed(page, { type: "short", sample: 5, settled: false });
  await button("Next").click();
  await waitForRead(page);
  await button("Stop").click();
  await expect(output).toHaveText("—");
  await expect(panel).not.toContainText("Waiting");
  await feed(page, { type: "short", sample: 6, settled: true });
  await button("Run").click();
  await expect(output).toHaveText("Short");
  await expect(panel).toContainText("live");
});

test("invalid AC pairs, missing readings and solve errors leave the last held pair intact", async ({ page }) =>
{
  const { panel, output } = await open(page);
  const next = panel.getByRole("button", { name: "Next", exact: true });
  await panel.getByRole("button", { name: "Hold" }).click();
  const invalid: Sample[] = [{ type: "finite", sample: 3, settled: true, impedance: { magnitude: 11 } },
    { type: "open", sample: 0, settled: false }, "missing", "failed"];
  for (const sample of invalid)
  {
    await feed(page, sample);
    await next.click();
    await waitForRead(page);
    await expect(panel.getByRole("alert")).toContainText(sample === "failed" ? "Interference" : "No valid");
    await expect(output).toHaveText("7.53982 Ω");
    await expect(panel).toContainText("Phase 90°");
    await expect(next).toBeEnabled();
  }
  await feed(page, { type: "open", sample: 4, settled: true });
  await next.click();
  await expect(output).toHaveText("Open");
  await expect(panel.getByRole("alert")).toHaveCount(0);
  await feed(page, { type: "short", sample: 5, settled: true });
  await next.click();
  await expect(output).toHaveText("Short");
  await expect(panel).toContainText("held");
});
