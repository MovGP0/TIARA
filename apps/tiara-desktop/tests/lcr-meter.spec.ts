import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import { emptySnapshot } from "../src/types";
import { emptyAnalysis } from "../src/analysis";
import type { Action, Channel } from "../src/instruments/types";
import type { LcrPanel, LcrControl } from "../src/instruments/lcrTypes";
import type { PreferenceAction, LcrProfile } from "../src/instruments/preferenceTypes";

const limits = Array.from({ length: 16 }, () => ({ low: 900, high: 1000 }));
const initial: LcrProfile = { settings: { function: "auto", frequency: "khz1", model: "series", secondary: "phase" },
  defaults: {
    impedance: { model: "series", secondary: "phase" }, inductance: { model: "series", secondary: "quality" },
    capacitance: { model: "series", secondary: "dissipation" }, resistance: { model: "series", secondary: "phase" },
  },
  representation: "component", angle: "deg", threshold: 10, limits };

function snapshot(profile: LcrProfile): LcrPanel
{
  return { profile, display: { function: "inductance", model: "series", primary: { type: "number", value: 0.01 },
    impedance: { real: 0, imaginary: 20 * Math.PI, magnitude: 20 * Math.PI, phase: 90 },
    secondary: ["phase", { type: "number", value: 90 }] }, resolution: 1e-6, hold: "live", recording: null,
    samples: 0, nullReference: null, comparison: null, verdict: null, factory: limits, prompt: null, calibrated: false };
}

const modes = ["impedance", "inductance", "capacitance", "resistance"] as const;
function manualDisplay(panel: LcrPanel)
{
  const { function: mode, secondary, model } = panel.profile.settings;
  if (mode === "auto" || mode === "dcr" || mode === "esr") { return; }
  const real = 25, imaginary = 50;
  const phase = Math.atan2(imaginary, real) * 180 / Math.PI;
  const magnitude = Math.hypot(real, imaginary);
  const value = { impedance: magnitude, inductance: imaginary / (2000 * Math.PI), capacitance: 1e-6,
    resistance: model === "series" ? real : magnitude ** 2 / real }[mode];
  const ratio = { phase, dissipation: real / imaginary, quality: imaginary / real }[secondary];
  panel.display = { function: mode, model, primary: { type: "number", value },
    secondary: [secondary, { type: "number", value: ratio }], impedance: { real, imaginary, magnitude, phase } };
}

// The native IPC suite exercises the actual solver and key behavior. Supply
// representative replies here to test the workbench, timers and key routing.
function press(panel: LcrPanel, key: LcrControl)
{
  const { profile } = panel;
  const { settings } = profile;
  switch (key.type)
  {
    case "angle": profile.angle = key.value; break;
    case "representation": profile.representation = key.value; break;
    case "frequency": settings.frequency = "khz10"; panel.pending = false; panel.hold = "live"; panel.recording = null; break;
    case "function":
    {
      const current = modes.findIndex(mode => mode === settings.function);
      settings.function = modes[(current + 1) % modes.length];
      Object.assign(settings, profile.defaults?.[settings.function]);
      manualDisplay(panel);
      break;
    }
    case "model": case "secondary":
    {
      const mode = modes.find(mode => mode === settings.function);
      if (!mode || !profile.defaults) { throw new Error("Missing manual function"); }
      if (key.type === "model") { settings.model = settings.model === "series" ? "parallel" : "series"; }
      else { settings.secondary = ({ phase: "dissipation", dissipation: "quality", quality: "phase" } as const)[settings.secondary]; }
      profile.defaults[mode] = { model: settings.model, secondary: settings.secondary };
      manualDisplay(panel);
      break;
    }
    case "threshold": profile.threshold = key.degrees; break;
    case "hold": panel.pending = panel.hold !== "live"; panel.hold = panel.pending ? "waiting" : "frozen"; break;
    case "release": panel.hold = "live"; panel.pending = false; break;
    case "record": panel.recording = "maximum"; panel.samples = 4; break;
    case "stopRecord": panel.recording = null; panel.pending = false; break;
    case "calibrate": panel.prompt = "open"; break;
    case "capture": panel.calibrated = panel.prompt === "short"; panel.prompt = panel.calibrated ? null : "short"; break;
    case "factory": case "user":
      profile.preferredLimit = { type: key.type, value: key.number };
      if (key.type === "user") { profile.limits = profile.limits.map((x, i) => i + 1 === key.number ? key.limits : x); }
      panel.comparison = { type: "limits", value: { type: key.type, value: key.number } }; panel.verdict = "go"; break;
    case "stopComparison": panel.comparison = null; panel.verdict = null; break;
    case "dcr": throw new Error("Displays must use the same test frequency and mode");
    default: throw new Error("Unexpected key " + key.type);
  }
}

async function open(page: Page, connected = true, sample?: Partial<LcrPanel>)
{
  let next = 0;
  let revision = 0;
  let session: string | null = null;
  const slots = new Map<number, { saved: LcrProfile; version: number }>();
  const devices = new Map<string, LcrPanel>();
  const bind = (channels: Channel[]) =>
  {
    const port = channels[0]?.port;
    if (port?.type !== "schematicLcr") { throw new Error("Unexpected LCR binding"); }
    const meter = snapshot(port.profile);
    if (port.meter === 2 && meter.display)
    {
      meter.display = { function: "capacitance", model: "series", primary: { type: "number", value: 1e-6 },
        secondary: ["phase", { type: "number", value: -90 }],
        impedance: { real: 0, imaginary: -1e3 / (2 * Math.PI), magnitude: 1e3 / (2 * Math.PI), phase: -90 } };
      meter.resolution = 1e-10;
    }
    manualDisplay(meter);
    return { ...meter, ...structuredClone(sample) };
  };
  await page.exposeFunction("settingsPort", (action: PreferenceAction<"lcr">) =>
  {
    let { saved, version } = slots.get(action.key.slot) ?? { saved: initial, version: 0 };
    if (action.type !== "read")
    {
      if (action.revision !== version) { throw new Error("Stale save"); }
      version++;
      saved = action.type === "reset" ? initial : action.profile.settings;
      slots.set(action.key.slot, { saved, version });
    }
    return { version: 1, slot: action.key.slot, revision: version, profile: { device: "lcr", settings: saved } };
  });
  await page.exposeFunction("instrumentsPort", (action: Action) =>
  {
    let added: string | null = null;
    if ("target" in action && (session !== action.target.session || String(revision) !== action.target.revision))
    {
      throw new Error("Stale session");
    }
    switch (action.type)
    {
      case "status": break;
      case "start": session = "Source/" + ++next; break;
      case "stop": session = null; devices.clear(); break;
      case "add": added = String(++next); devices.set(added, bind(action.channels)); break;
      case "remove": devices.delete(action.instance); break;
      case "lcr":
      {
        const panel = devices.get(action.instance);
        if (!panel || action.channel !== 0) { throw new Error("Wrong meter"); }
        press(panel, action.control);
        break;
      }
      case "measure": return { type: "measurements", target: action.target,
        readings: [...devices].map(([instance, panel]) => ({ instance, channel: 0, type: "lcr", panel })) };
      default: throw new Error("Unexpected action " + action.type);
    }
    if (action.type !== "status") { revision++; }
    return { type: "status", added, status: { owner: "Source:[]", revision: String(revision), session,
      ready: !!session, mode: session ? { type: "impedance" } : null,
      ports: ["schematicLcr"], devices: [...devices].map(([instance, lcr]) => ({ instance, channels: [{ number: 0, lcr }] })) } };
  });
  await mockTauri(page, ({ empty, analysis, connected }) =>
  {
    const parts = [1, 2].map(id => ({
      id, hidden: false, locked: false, mirrored: false, rotation: "None", kind: "ImpedanceMeter",
      label: "ZM" + id, value: "1000", at: { x: 8 + (id - 1) * 24, y: 12 }, pins: [],
    }));
    const meters = parts.map(({ id }) => ({ id, supportsDc: id === 1, connected,
      settings: { mode: "impedance", frequencyHz: 1000 } }));
    const documents = ["Source", "Other"].map(name => ({ name, id: name, modified: false }));
    const sheet = { ...empty, documentId: "Source", interactiveOwner: "Source:[]", format: "tsc", parts,
      selected: [1], impedanceMeters: meters, documents };
    const ports = window as unknown as { settingsPort: (a: unknown) => unknown; instrumentsPort: (a: unknown) => unknown };
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      switch (command)
      {
        case "instrument_preferences": return ports.settingsPort(args.action);
        case "instrument_action": return ports.instrumentsPort(args.action);
        case "analysis_status": return analysis;
        case "library_snapshot": return { installed: true, totalModels: 0, categories: [], groups: [] };
        case "interactive_status": return { owner: sheet.interactiveOwner, epoch: "1", mode: "ac", running: false, busy: false, analysis };
        case "edit": sheet.selected = [(args.edit as { id: number }).id]; break;
        case "activate_document": sheet.documentId = String(args.id); sheet.interactiveOwner = args.id + ":[]"; break;
      }
      return structuredClone(sheet);
    } } });
  }, { empty: emptySnapshot, analysis: emptyAnalysis, connected });
  await page.goto("/");
  const launch = page.getByRole("button", { name: "Open LCR meter" });
  await launch.click();
  const panel = page.getByRole("region", { name: "LCR meter ZM1" });
  const button = (name: string) => panel.getByRole("button", { name, exact: true });
  return { panel, launch, button, output: panel.locator("output"), slots, devices };
}

test("handheld and compact meters share the case, live display style and keyboard access", async ({ page }, info) =>
{
  const { panel, button, output, launch } = await open(page);
  await expect(output).toHaveText("10 mH");
  await expect(panel).toContainText("θ 90°");
  await expect(panel.locator(".vi-leads span")).toHaveCount(2);
  await panel.screenshot({ path: info.outputPath("meter.png") });
  for (const width of [1280, 1440, 1920])
  {
    await page.setViewportSize({ width, height: 900 });
    expect(await panel.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
  }
  await button("Hold").press("Space");
  await expect(panel).toContainText("held");
  await button("Release Hold").press("Enter");
  await button("Rec").click();
  await expect(panel).toContainText("maximum · 4 samples");
  await button("Stop recording").click();
  await button("DCR").click();
  await expect(panel.getByRole("alert")).toContainText("same test frequency");
  await expect(output).toHaveText("10 mH");
  await button("Freq").click();
  await expect(panel).toContainText("10 kHz");
  await button("ZLCR").click();
  await expect(button("S/P")).toBeEnabled();
  await button("ZLCR").click({ delay: 1100 });
  await expect(panel).toContainText("parallel");
  await panel.getByText("Ai threshold", { exact: false }).click();
  await panel.getByLabel("Degrees").fill("25");
  await button("Apply").click();
  await expect(panel).toContainText("25°");
  await button("Stop").click();
  await expect(output).toHaveCount(0);
  await button("Run").click();
  await expect(panel).toContainText("10 kHz");
  await button("Close LCR meter ZM1").click();
  await launch.click();
  await expect(panel).toContainText("25°");
  await button("Reset").click();
  await button("Run").click();
  await expect(panel).toContainText("10°");
});

test("held impedance switches between signed rectangular and polar coordinates with per-slot angles", async ({ page }, info) =>
{
  const { panel, launch, output, button } = await open(page);
  const readout = panel.getByLabel("Readout");
  const angle = panel.getByLabel("Angle");
  await button("Hold").click();
  await readout.selectOption("rectangular");
  await expect(output).toContainText("+ j62.8319 Ω");
  await expect(panel).toContainText("L 10 mH");
  await readout.selectOption("polar");
  await expect(output).toContainText("∠ 90°");
  await angle.selectOption("rad");
  await expect(output).toContainText("∠ 1.570796 rad");
  await expect(panel).toContainText("held");
  await panel.screenshot({path: info.outputPath("polar.png")});
  await angle.selectOption("gon");
  await expect(output).toContainText("∠ 100 gon");
  await panel.getByText("Ai threshold", { exact: false }).click();
  await panel.getByLabel("Gon", { exact: true }).fill("30");
  await button("Apply").click();
  await expect(panel).toContainText("30 gon");
  await expect(button("Close LCR meter ZM1")).toBeVisible();
  await button("Close LCR meter ZM1").click();
  await launch.click();
  await expect(output).toContainText("∠ 100 gon");
  await expect(panel).toContainText("live");
  await angle.selectOption("deg");
  await expect(panel).toContainText("27°");
  await readout.selectOption("component");
  await expect(output).toHaveText("10 mH");
});

test("held capacitance and both impedance coordinates scale independently", async ({ page }) =>
{
  const { panel, button, output } = await open(page, true, {
    resolution: null,
    display: { function: "capacitance", model: "series", primary: { type: "number", value: 4.7e-12 },
      secondary: ["dissipation", { type: "number", value: 1e-8 }],
      impedance: { real: 3.4e-3, imaginary: -33.86275e6, magnitude: 33.86275e6, phase: -90 } },
  });
  await expect(output).toHaveText("4.7 pF");
  await expect(panel).toContainText("D 1e-8");
  await button("Hold").click();
  await panel.getByLabel("Readout").selectOption("rectangular");
  await expect(output).toContainText("3.4 mΩ");
  await expect(output).toContainText("− j33.8628 MΩ");
  await expect(panel).toContainText("C 4.7 pF");
  await panel.getByLabel("Readout").selectOption("polar");
  await expect(output).toContainText("33.8628 MΩ");
  await expect(output).toContainText("∠ -90°");
  await expect(panel).toContainText("held");
});

test("sorting waits for inactivity or confirmation and calibration shows each simulated standard", async ({ page }) =>
{
  const { panel, button } = await open(page);
  await button("Limit").click();
  await panel.getByLabel("Limit set").selectOption("18");
  await panel.getByLabel("Low").fill("1050");
  await expect(button("Hold")).toBeDisabled();
  await panel.getByLabel("High").fill("1200");
  await expect(panel).not.toContainText("GO");
  await expect(panel).toContainText("U2 · 1050–1200 counts", { timeout: 5000 });
  await button("Stop comparison").click();
  await button("Limit").click();
  await expect(panel.getByLabel("Limit set")).toHaveValue("18");
  await panel.getByLabel("Limit set").selectOption("1");
  await button("Hold").press("Enter");
  await expect(panel).toContainText("F1", { timeout: 1500 });
  await button("Stop comparison").click();
  await expect(button("Range")).toHaveCount(0);
  await expect(button("Auto R")).toHaveCount(0);
  await button("Cal").click();
  await button("Apply open").click();
  await button("Apply short").click();
  await expect(panel.locator(".vi-screen")).toContainText("· Cal");
  await expect(panel.locator(".vi-screen")).not.toContainText("Fixed");
});

test("sorting recalls only a confirmed bank and slot and never starts on reopen", async ({ page }) =>
{
  const { panel, launch, button } = await open(page);
  const choice = panel.getByLabel("Limit set");
  await button("Limit").click();
  await expect(choice).toHaveValue("1");
  await choice.selectOption("32");
  await panel.getByLabel("High").fill("1120");
  await button("Hold").click();
  await expect(panel).toContainText("U16 · 900–1120 counts");
  await button("Stop comparison").click();
  await button("Limit").click();
  await choice.selectOption("5");
  await button("Cancel").click();
  await button("Close LCR meter ZM1").click();
  await launch.click();
  await expect(button("Limit")).toBeVisible();
  await expect(button("Stop comparison")).toHaveCount(0);
  await button("Limit").click();
  await expect(choice).toHaveValue("32");
  await expect(panel.getByLabel("High")).toHaveValue("1120");
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await panel.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/lcr-limit-recall.png" });
  }
  await button("Cancel").click();
  await button("Reset").click();
  await button("Run").click();
  await button("Limit").click();
  await expect(choice).toHaveValue("1");
});

test("multiple LCR panels have independent memory and close when the owner changes", async ({ page }) =>
{
  const { panel, launch, button } = await open(page);
  await button("Hold").click();
  await page.locator('[data-part-id="2"] .part-value').click();
  await launch.click();
  const other = page.getByRole("region", { name: "LCR meter ZM2" });
  await expect(other).toContainText("live");
  await other.getByLabel("Readout").selectOption("rectangular");
  await expect(other.locator("output")).toContainText("− j159.155 Ω");
  await other.getByLabel("Readout").selectOption("polar");
  await other.getByLabel("Angle").selectOption("rad");
  await expect(other.locator("output")).toContainText("∠ -1.570796 rad");

  await expect(other.getByRole("button", { name: "DCR" })).toBeDisabled();
  await page.getByRole("tab", { name: /LCR meter.*ZM1/ }).click();
  await expect(panel.getByLabel("Angle")).toHaveValue("deg");
  await expect(panel).toContainText("held");
  await page.getByRole("tab", { name: "Other" }).click();
  await expect(panel).toHaveCount(0);
  await expect(other).toHaveCount(0);
});

test("the handheld clears its reading for disconnected leads", async ({ page }) =>
{
  const { panel, output } = await open(page, false);
  await expect(panel).toContainText("disconnected");
  await expect(output).toHaveCount(0);
});

test("manual L, C and R recall separate S/P and D/Q/θ choices across reopen and reset", async ({ page }) =>
{
  const { panel, launch, button, output, slots } = await open(page);
  const secondary = button("D/Q/θ");
  const screen = panel.locator(".lcr-screen");
  await expect(secondary).toBeDisabled();
  for (const [mode, value] of [["Z series", "θ 63.435°"], ["L series", "Q 2"], ["C series", "D 0.5"], ["R series", "θ 63.435°"]])
  {
    await button("ZLCR").click();
    await expect(screen).toContainText(mode);
    await expect(screen).toContainText(value);
  }
  await expect(output).toHaveText("25 Ω");
  await secondary.click();
  await expect(screen).toContainText("D 0.5");
  await secondary.click();
  await expect(screen).toContainText("Q 2");
  await panel.getByText("Function memory").click();
  await expect(panel.locator(".lcr-memory > div")).toHaveText(["Zseriesθ", "LseriesQ", "CseriesD", "RseriesQ"]);
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await panel.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/lcr-resistance-q.png" });
  }
  await button("S/P").click();
  await expect(screen).toContainText("R parallel");
  await expect(output).toHaveText("125 Ω");
  await expect.poll(() => slots.get(1)?.saved.defaults?.resistance).toEqual({ model: "parallel", secondary: "quality" });
  await button("Close LCR meter ZM1").click();
  await launch.click();
  await expect(screen).toContainText("R parallel");
  await expect(screen).toContainText("Q 2");
  for (const mode of ["Z series", "L series", "C series", "R parallel"])
  {
    await button("ZLCR").click();
    await expect(screen).toContainText(mode);
  }
  await expect(screen).toContainText("Q 2");
  await button("Reset").click();
  await button("Run").click();
  await expect(screen).toContainText("Ai");
  await panel.getByText("Function memory").click();
  await expect(panel.locator(".lcr-memory > div").last()).toHaveText("Rseriesθ");
});

test("DCR does not expose a secondary AC reading or model key", async ({ page }) =>
{
  const profile: LcrProfile = { ...initial, settings: { ...initial.settings, function: "dcr" } };
  const { panel, button } = await open(page, true, { profile, display: { function: "dcr", model: "series",
    primary: { type: "number", value: 25 }, impedance: null, secondary: null } });
  await expect(panel.locator(".lcr-screen")).toContainText("DCR");
  await expect(button("D/Q/θ")).toBeDisabled();
  await expect(button("S/P")).toBeDisabled();
  await expect(button("Freq")).toBeDisabled();
});

test("pending Next keeps the held reading until a stable sample arrives and Rec reports pending separately", async ({ page }) =>
{
  const { panel, button, output, devices } = await open(page);
  await button("Hold").click();
  await button("Next").click();
  const pending = panel.locator(".lcr-pending");
  await expect(pending).toContainText("Next pending");
  await expect(output).toHaveText("10 mH");
  await expect(button("Next")).toBeDisabled();
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await panel.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/lcr-next.png" });
  }
  const meter = [...devices.values()][0];
  if (!meter.display) { throw new Error("Missing bound meter"); }
  meter.display.primary = { type: "number", value: 0.012 };
  meter.hold = "frozen";
  meter.pending = false;
  await expect(pending).toHaveCount(0);
  await expect(button("Next")).toBeEnabled();
  await expect(output).toHaveText("12 mH");
  await button("Release Hold").click();
  await button("Rec").click();
  await expect(panel).toContainText("maximum · 4 samples");
  meter.pending = true;
  await expect(pending).toContainText("REC pending");
  await expect(panel).toContainText("maximum · 4 samples");
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await panel.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/lcr-pending.png" });
  }
  meter.pending = false;
  meter.samples++;
  await expect(pending).toHaveCount(0);
  await expect(panel).toContainText("maximum · 5 samples");
  meter.pending = true;
  await expect(pending).toBeVisible();
  await button("Freq").click();
  await expect(pending).toHaveCount(0);
  await expect(panel).toContainText("10 kHz");
});

test("a second LCR meter has its own function memory and acquisition status", async ({ page }) =>
{
  const { panel, launch, button } = await open(page);
  await button("ZLCR").click();
  await button("ZLCR").click();
  await button("S/P").click();
  await button("D/Q/θ").click();
  await expect(panel.locator(".lcr-screen")).toContainText("L parallel");
  await button("Hold").click();
  await button("Next").click();
  await expect(panel.locator(".lcr-pending")).toBeVisible();
  await page.locator('[data-part-id="2"] .part-value').click();
  await launch.click();
  const second = page.getByRole("region", { name: "LCR meter ZM2" });
  await expect(second.locator(".lcr-screen")).toContainText("Ai");
  await expect(second.locator(".lcr-pending")).toHaveCount(0);
  await second.getByText("Function memory").click();
  await expect(second.locator(".lcr-memory > div").nth(1)).toHaveText("LseriesQ");
  await page.getByRole("tab", { name: /LCR meter.*ZM1/ }).click();
  await expect(panel.locator(".lcr-screen")).toContainText("L parallel");
  await expect(panel.locator(".lcr-pending")).toBeVisible();
});
