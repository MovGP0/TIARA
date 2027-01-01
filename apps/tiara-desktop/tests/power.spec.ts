import { expect, test, type Page } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import { emptyAnalysis } from "../src/analysis";
import type { Action, Status } from "../src/instruments/types";
import type { PowerDevice, PowerReading, PowerSettings } from "../src/instruments/powerTypes";
import type { Controls, PreferenceAction } from "../src/instruments/preferenceTypes";
import { mockTauri } from "./fixtures/tauri";

const initial: Pick<Controls, "supply" | "load" | "multimeter"> = {
  supply: { channels: Array.from({ length: 3 }, () => ({ volts: 5, currentLimit: 1, ovpVolts: null, ocpAmperes: null })) },
  load: { mode: "cc", amperes: 1, volts: 5, watts: 5, ohms: 10, dynamic: false,
    ovpVolts: null, ocpAmperes: null, oppWatts: null, highAmperes: 2, lowSeconds: 0.001, highSeconds: 0.001,
    slewAmperesPerSecond: 2500000 },
  multimeter: { mode: "dcVolts" },
};

// The browser exercises display and IPC routing. Use a 10 Ω resistor for
// each supply output and an independent 5 V fixture for the load.
function display(settings: PowerSettings, i: number, on: boolean): PowerReading
{
  if (!on) { return { state: "off", trip: null, volts: 0, amperes: 0, watts: 0, ohms: null }; }
  if ("channels" in settings)
  {
    const { volts: set, currentLimit, ovpVolts } = settings.channels[i];
    const volts = Math.min(set, currentLimit * 10);
    const amperes = volts / 10;
    const trip = ovpVolts && volts > ovpVolts ? "ovp" : null;
    return { volts, amperes, watts: volts * amperes, ohms: 10, state: trip ? "tripped" : volts < set ? "cc" : "cv", trip };
  }
  const volts = settings.mode === "cv" ? settings.volts : 5;
  const amperes = settings.mode === "cp" ? settings.watts / volts :
    settings.mode === "cr" ? volts / settings.ohms : settings.amperes;
  return { volts, amperes, ohms: volts / amperes, watts: volts * amperes, state: settings.mode, trip: null };
}

async function open(page: Page, device: PowerDevice)
{
  const saved = new Map<string, { revision: number; settings: Controls[keyof typeof initial] }>();
  const calls: Action[] = [];
  const status: Status = { owner: "RC:[]", devices: [], session: null, revision: "0", lastPs: null,
    ready: false, mode: null, ports: ["voltage", "current"], maxFrames: 2000, maxReadings: 8000 };
  await page.exposeFunction("preferences", (action: PreferenceAction<keyof typeof initial>) =>
  {
    const { slot, device } = action.key;
    const entry = saved.get(device) ?? { revision: 0, settings: initial[device] };
    if (action.type === "save")
    {
      expect(action.revision).toBe(entry.revision++);
      entry.settings = action.profile.settings;
      saved.set(device, entry);
    }
    return { version: 1, slot, revision: entry.revision, profile: { device, settings: entry.settings } };
  });
  await page.exposeFunction("instrument", (action: Action) =>
  {
    calls.push(action);
    if ("target" in action) { expect(action.target).toEqual({ session: status.session, revision: status.revision }); }
    let added = null;
    switch (action.type)
    {
      case "status": break;
      case "start":
        status.ready = true;
        status.mode = action.mode;
        status.session = "RC/" + status.revision;
        break;
      case "addMeter": case "meter":
      {
        const instance = action.type === "addMeter" ? (added = "meter") : action.instance;
        status.devices = [...status.devices.filter(item => item.instance !== instance), {
          instance, meter: { settings: action.settings, held: false, reading: { type: action.channels.length ? "waiting" : "open" } },
          channels: action.channels.map(c => ({ number: c.number, kind: c.port.type, frequencyHz: null, units: [] })),
        }];
        break;
      }
      case "addSupply": case "addLoad":
      {
        expect(status.mode?.type).toBe("dc");
        const type = action.type === "addSupply" ? "supply" : "load";
        const enabled = type === "supply" ? [false, false, false] : [false];
        added = type;
        status.devices.push({ instance: type, [type]: { enabled, settings: action.settings,
          readings: enabled.map((on, i) => display(action.settings, i, on)) },
          channels: action.channels.map(c => ({ number: c.number, kind: c.port.type, frequencyHz: null, units: [] })) });
        break;
      }
      case "update":
      {
        const device = status.devices.find(d => d.instance === action.instance)!;
        device.channels = action.channels.map(c => ({ number: c.number, kind: c.port.type, frequencyHz: null, units: [] }));
        const panel = device.supply ?? device.load!;
        panel.enabled = panel.enabled.map((on, i) => on && action.channels.some(c => c.number === i + 1));
        break;
      }
      case "supply": case "load":
      {
        const device = status.devices.find(d => d.instance === action.instance)!;
        const panel = device[action.type]!;
        const control = action.control;
        if (control === "reset") { panel.enabled.fill(false); }
        else if ("settings" in control) { panel.settings = control.settings; }
        else if ("output" in control) { panel.enabled[control.output.channel - 1] = control.output.enabled; }
        else if ("all" in control) { panel.enabled = panel.enabled.map((_, i) => control.all && device.channels.some(c => c.number === i + 1)); }
        else { throw new Error("Unexpected timer command"); }
        break;
      }
      case "acquire": break;
      case "remove": status.devices = status.devices.filter(d => d.instance !== action.instance); break;
      case "stop": status.ready = false; status.session = null; status.devices = []; break;
      default: throw new Error("Unexpected action " + action.type);
    }
    for (const device of status.devices)
    {
      const panel = device.supply ?? device.load;
      if (panel) { panel.readings = panel.enabled.map((on, i) => display(panel.settings, i, on)); }
      if (device.meter && device.channels.length)
      {
        const volts = status.devices.find(d => d.supply)?.supply?.readings[0].volts ?? 0;
        device.meter.reading = { type: "value", value: volts, unit: "V" };
      }
    }
    if (action.type !== "status" && action.type !== "acquire") { status.revision = String(Number(status.revision) + 1); }
    return { type: "status", status, added };
  });
  await mockTauri(page, ({ empty, analysis }) =>
  {
    const parts = [1, 2, 3].map(id => ({
      id, hidden: false, locked: false, mirrored: false, rotation: "None", kind: "R",
      label: "R" + id, value: "10", at: { x: 8 + (id - 1) * 12, y: 12 }, pins: [{ name: "1", offset: { x: 0, y: -2 } }],
    }));
    const documents = ["RC", "Other"].map(name => ({ name, id: name, modified: false }));
    const sheet = { ...empty, documentId: "RC", interactiveOwner: "RC:[]", parts, documents };
    const ports = window as unknown as { instrument: (a: unknown) => unknown; preferences: (a: unknown) => unknown };
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: { invoke: (command: string, args: Record<string, unknown> = {}) =>
    {
      switch (command)
      {
        case "instrument_preferences": return ports.preferences(args.action);
        case "instrument_action": return ports.instrument(args.action);
        case "analysis_status": return analysis;
        case "library_snapshot": return { installed: true, totalModels: 0, categories: [], groups: [] };
        case "interactive_status": return { owner: sheet.interactiveOwner, epoch: "1", mode: "dc", running: false, busy: false, analysis };
        case "activate_document": sheet.documentId = String(args.id); sheet.interactiveOwner = args.id + ":[]"; break;
      }
      return structuredClone(sheet);
    } } });
  }, { empty: emptySnapshot, analysis: emptyAnalysis });
  await page.goto("/");
  const launch = async (target: PowerDevice | "meter" = device) =>
  {
    // Keep the pointer off the menu so hover cannot replace the keyboard selection.
    await page.mouse.move(0, 0);
    for (const id of target === "meter" ? ["mnTM", "Voltmeter", "mnDMMVirtual"] : ["mnTM", "draft-" + target])
    {
      await page.locator('[data-command-id="' + id + '"]').press("Enter");
    }
  };
  await launch();
  const panel = page.getByRole("region", { name: device === "supply" ? "Simulated DC power supply" : "Simulated Electronic load" });
  const button = (name: string) => panel.getByRole("button", { name, exact: true });
  const edit = async (name: string, value: string) =>
  {
    const input = panel.getByRole("textbox", { name, exact: true });
    await input.fill(value);
    await input.press("Enter");
  };
  const connect = (index = 1) => panel.getByLabel(device === "supply" ? "CH" + index + " positive" : "Positive", { exact: true })
    .selectOption({ label: "R" + index + " · 1" });
  return { calls, panel, launch, button, connect, edit, monitor: panel.locator(".power-monitor") };
}

test("CV and CC, output switches, protection, keyboard and settings restore", async ({ page }, info) =>
{
  const { calls, panel, launch, button, connect, edit, monitor } = await open(page, "supply");
  await expect(button("Out 1")).toBeDisabled();
  await connect();
  await button("Out 1").press("Space");
  await expect(monitor).toContainText("CV5 V500 mA2.5 W");
  await edit("Current limit", "200 mA");
  await expect(monitor).toContainText("CC2 V200 mA400 mW");
  await monitor.getByRole("button").nth(2).press("Enter");
  await connect(3);
  await button("All on").click();
  await expect(button("Out 3")).toHaveAttribute("aria-pressed", "true");
  await button("OVP").click();
  await edit("OVP limit", "3 V");
  await expect(monitor).toContainText("OVP trip");
  await panel.screenshot({ path: info.outputPath("supply.png") });
  await button("Reset trips").click();
  await expect(monitor).not.toContainText("OVP trip");
  await expect(button("Out 3")).toHaveAttribute("aria-pressed", "false");
  await button("Close DC power supply").click();
  await expect.poll(() => calls.at(-1)?.type).toBe("stop");
  await launch();
  await expect(panel.getByRole("textbox", { name: "Current limit" })).toHaveValue("200 mA");
  await expect(button("Out 1")).toBeDisabled();
});

test("CC, CV, CR, CP, dynamic controls, disconnect and owner switching", async ({ page }, info) =>
{
  const { calls, panel, button, connect, edit, monitor } = await open(page, "load");
  await connect();
  await button("Input").press("Space");
  await expect(monitor).toContainText("CC5 V1 A5 W5 Ω");
  await button("CV").click();
  await expect(button("Dynamic")).toBeDisabled();
  await button("CR").click();
  await expect(monitor).toContainText("CR5 V500 mA2.5 W10 Ω");
  await button("CP").click();
  await edit("Power", "10 W");
  await expect(monitor).toContainText("CP5 V2 A10 W2.5 Ω");
  await button("CC").click();
  await expect(button("Dynamic")).toBeDisabled();
  await button("Input").click();
  await expect(button("Dynamic")).toBeEnabled();
  await button("Dynamic").press("Enter");
  await edit("High current", "4 A");
  await edit("High time", "2 ms");
  await edit("Slew rate", "5 kA/s");
  await button("OPP").click();
  await expect(panel.getByRole("textbox", { name: "Slew rate" })).toHaveValue("5 kA/s");
  await button("Input").click();
  await expect(button("Input")).toHaveAttribute("aria-pressed", "true");
  await panel.screenshot({ path: info.outputPath("load.png") });
  await panel.getByLabel("Negative", { exact: true }).selectOption("");
  await expect(button("Input")).toBeDisabled();
  await expect(monitor).toContainText("OFF");
  await page.getByRole("tab", { name: "Other" }).press("Enter");
  await expect(panel).toHaveCount(0);
  await expect.poll(() => calls.at(-1)?.type).toBe("stop");
});

test("standalone load requires two sense selectors for remote measurement", async ({ page }) =>
{
  const { panel, connect, button, calls } = await open(page, "load");
  await connect();
  await panel.getByLabel("Voltage sense").selectOption("remote");
  await expect(button("Input")).toBeDisabled();
  await panel.getByLabel("Sense positive").selectOption({ label: "R2 · 1" });
  await expect(button("Input")).toBeDisabled();
  await panel.getByLabel("Sense negative").selectOption({ label: "Ground" });
  await button("Input").click();
  await expect(panel.getByLabel("Sense positive")).toBeDisabled();
  expect(calls.some(c => c.type === "update" && c.channels.length === 2 && c.channels[1].number === 2)).toBe(true);
});

test("DC meter follows a subsequently added supply and returns to a waveform session", async ({ page }) =>
{
  const { calls, launch, button, connect } = await open(page, "supply");
  await button("Close DC power supply").click();
  await launch("meter");
  const meter = page.getByRole("region", { name: "Simulated multimeter 1" });
  await meter.getByLabel("HI", { exact: true }).selectOption({ label: "R1 · 1" });
  await expect(meter.locator("output")).toHaveText("0 V");
  await launch();
  await connect();
  await button("Out 1").click();
  await page.getByRole("tab", { name: "Multimeter 1", exact: true }).click();
  await expect(meter.locator("output")).toHaveText("5 V");
  await page.getByRole("tab", { name: "Power supply", exact: true }).click();
  await button("Close DC power supply").click();
  await expect(meter.locator("output")).toHaveText("0 V");
  expect(calls.filter(a => a.type === "start").map(a => a.mode.type)).toEqual(["dc", "waveform", "dc", "waveform"]);
});
