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
  representation: "component", angle: "deg", threshold: 10, limits };

function snapshot(profile: LcrProfile): LcrPanel
{
  return { profile, display: { function: "inductance", model: "series", primary: { type: "number", value: 0.01 },
    impedance: { real: 0, imaginary: 20 * Math.PI, magnitude: 20 * Math.PI, phase: 90 },
    secondary: ["phase", { type: "number", value: 90 }] }, resolution: 1e-6, hold: "live", recording: null,
    samples: 0, nullReference: null, comparison: null, verdict: null, factory: limits, prompt: null, calibrated: false };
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
    case "frequency": settings.frequency = "khz10"; break;
    case "function": settings.function = "impedance"; break;
    case "model": settings.model = "parallel"; if (panel.display) { panel.display.model = "parallel"; } break;
    case "threshold": profile.threshold = key.degrees; break;
    case "hold": panel.hold = "frozen"; break;
    case "release": panel.hold = "live"; break;
    case "record": panel.recording = "maximum"; panel.samples = 4; break;
    case "stopRecord": panel.recording = null; break;
    case "calibrate": panel.prompt = "open"; break;
    case "capture": panel.calibrated = panel.prompt === "short"; panel.prompt = panel.calibrated ? null : "short"; break;
    case "factory": case "user":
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
  let saved = initial;
  let version = 0;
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
    return { ...meter, ...sample };
  };
  await page.exposeFunction("settingsPort", (action: PreferenceAction<"lcr">) =>
  {
    if (action.type !== "read")
    {
      if (action.revision !== version) { throw new Error("Stale save"); }
      version++;
      saved = action.type === "reset" ? initial : action.profile.settings;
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
  return { panel, launch, button, output: panel.locator("output") };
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
  await expect(panel.getByLabel("Angle")).toHaveValue("deg");
  await expect(other.getByRole("button", { name: "DCR" })).toBeDisabled();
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
