import tauriConfig from "../src-tauri/tauri.conf.json" with { type: "json" };
import { moveSelectedTab } from "./fixtures/editorWindows";
import { expect, test, type Page } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import { emptyAnalysis } from "../src/analysis";
import type { Action, MeterReading, Port, QuickMeter, QuickStatistics } from "../src/instruments/types";
import type { PreferenceAction, PreferenceRecord } from "../src/instruments/preferenceTypes";
import { mockTauri } from "./fixtures/tauri";

type Binding = Extract<Port, { type: "schematicVoltmeter" | "schematicAmmeter" }>;
type Device = QuickMeter["device"];

// Supply native replies, including the held sample. The IPC
// tests exercise the solver and device models independently of the browser.
async function open(page: Page, disconnected = false, url = "/")
{
  const readings = new Map<number, MeterReading>([
    [1, { type: "value", volts: -0.375 }],
    [2, { type: "value", amperes: -0.25 }],
    [3, { type: "value", amperes: 8 }],
  ]);
  const profiles = new Map<string, PreferenceRecord<Device>>();
  const devices = new Map<string, { port: Binding; held?: MeterReading; statistics?: QuickStatistics }>();
  const calls: Action[] = [];
  let revision = 0;
  let session: string | null = null;
  let next = 0;
  let failure = "";
  let delay = false;
  let release: (() => void) | undefined;
  function invalidate()
  {
    session = null;
    revision++;
    devices.clear();
  }
  await page.exposeFunction("settingsPort", (action: PreferenceAction<Device>) =>
  {
    const { slot, device } = action.key;
    const key = device + "/" + slot;
    const record = profiles.get(key) ?? { version: 1, revision: 0, slot,
      profile: { device, settings: { mode: "dc" } } };
    if (action.type === "save")
    {
      if (action.revision !== record.revision) { throw new Error("Old preferences"); }
      profiles.set(key, { ...record, revision: record.revision + 1, profile: action.profile });
    }
    return profiles.get(key) ?? record;
  });
  await page.exposeFunction("instrumentsPort", async (action: Action) =>
  {
    calls.push(action);
    if ("target" in action && (action.target.session !== session || action.target.revision !== String(revision)))
    {
      throw new Error("Stale session");
    }
    let added: string | null = null;
    switch (action.type)
    {
      case "status": break;
      case "start":
        if (action.owner !== "Source:[]" || action.mode.type !== "waveform") { throw new Error("Unexpected session"); }
        session = "Source/" + ++next;
        break;
      case "stop": invalidate(); break;
      case "add": case "update":
      {
        const port = action.channels[0]?.port;
        if (port?.type !== "schematicVoltmeter" && port?.type !== "schematicAmmeter") { throw new Error("Wrong channel"); }
        const instance = action.type === "add" ? (added = String(++next)) : action.instance;
        devices.set(instance, { port });
        break;
      }
      case "remove": devices.delete(action.instance); break;
      case "quickStatistics":
      {
        const device = devices.get(action.instance);
        if (!device || action.channel !== 0) { throw new Error("Unknown meter"); }
        if (action.control === "clear") { device.statistics = undefined; }
        else
        {
          const stats = device.statistics;
          const next = { maximum: "minimum", minimum: "average", average: "present", present: "maximum" } as const;
          device.statistics = { selected: stats ? next[stats.selected] : "maximum",
            count: 4, minimum: -0.5, maximum: 1, average: device.port.meter === 1 ? 0.125 : 0.25 };
        }
        break;
      }
      case "hold":
      {
        const device = devices.get(action.instance);
        if (!device || action.channel !== 0) { throw new Error("Unknown meter"); }
        device.held = action.hold ? readings.get(device.port.meter) : undefined;
        break;
      }
      case "acquire":
      {
        if (failure) { throw new Error(failure); }
        if (delay)
        {
          delay = false;
          await new Promise<void>(resolve => { release = resolve; });
        }
        break;
      }
      default: throw new Error("Unexpected action " + action.type);
    }
    if (action.type !== "status" && action.type !== "acquire") { revision++; }
    return { type: "status", added, status: { owner: "Source:[]", revision: String(revision), session,
      ready: !!session, mode: session ? { type: "waveform" } : null,
      ports: ["schematicVoltmeter", "schematicAmmeter"], devices: [...devices].map(([instance, { port, held, statistics }]) =>
      {
        const reading = held ?? readings.get(port.meter);
        const quick = reading ? [{ instance, channel: 0, type: port.type === "schematicVoltmeter" ? "voltmeter" : "ammeter",
          held: !!held, reading, statistics }] : [];
        return { instance, quick, channels: [{ number: 0, kind: port.type, held: !!held }] };
      }) } };
  });
  await mockTauri(page, ({ empty, analysis, disconnected }) =>
  {
    const parts = [1, 2, 3].map(id => ({
      id, hidden: false, locked: false, mirrored: false, rotation: "None", kind: id === 1 ? "Voltmeter" : "Ammeter",
      label: id === 1 ? "VM1" : "AM" + id, value: "", at: { x: 8 + (id - 1) * 16, y: 12 }, pins: [],
    }));
    const quickMeters = parts.map(({ id, label }) => ({ id, device: id === 1 ? "voltmeter" : "ammeter",
      positive: "OUT" + id, reference: disconnected ? null : "REF", branch: id === 1 ? null : label,
      error: disconnected ? (id === 1 ? "Open probe" : "Connect in series") : null }));
    parts.push({ ...parts[0], id: 4, kind: "ImpedanceMeter", label: "ZM4", at: { x: 8, y: 25 } });
    const impedanceMeters = [{ id: 4, supportsDc: false, connected: true, settings: { mode: "impedance", frequencyHz: 1000 } }];
    const documents = ["Source", "Other"].map(name => ({ name, id: name, modified: false }));
    const sheet = { ...empty, documentId: "Source", interactiveOwner: "Source:[]", parts, selected: [1],
      quickMeters, impedanceMeters, documents };
    const ports = window as unknown as { settingsPort: (a: unknown) => unknown; instrumentsPort: (a: unknown) => unknown };
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      switch (command)
      {
        case "instrument_preferences":
          if ((args.action as PreferenceAction<"impedance">).key.device === "impedance")
          {
            return { version: 1, revision: 0, slot: 1, profile: { device: "impedance", settings: impedanceMeters[0].settings } };
          }
          return ports.settingsPort(args.action);
        case "instrument_action": return ports.instrumentsPort(args.action);
        case "analysis_status": return analysis;
        case "library_snapshot": return { installed: true, totalModels: 0, categories: [], groups: [] };
        case "interactive_status": return { owner: sheet.interactiveOwner, epoch: "1", mode: "dc", running: false, busy: false, analysis };
        case "edit": sheet.selected = [(args.edit as { id: number }).id]; break;
        case "activate_document": sheet.documentId = String(args.id); sheet.interactiveOwner = args.id + ":[]"; break;
      }
      return structuredClone(sheet);
    } } });
  }, { empty: emptySnapshot, analysis: emptyAnalysis, disconnected });
  await page.goto(url);
  const launch = page.getByRole("button", { name: "Open voltmeter" });
  await launch.press("Enter");
  return {
    calls, devices, readings, profiles, invalidate, launch,
    volts: page.locator('.vi-panel[aria-label="Voltmeter VM1"]'),
    amps: page.locator('.vi-panel[aria-label="Ammeter AM2"]'),
    other: page.locator('.vi-panel[aria-label="Ammeter AM3"]'),
    select: (id: number) => page.locator('[data-part-id="' + id + '"] .part-label').click(),
    fail: (message: string) => { failure = message; },
    waitForRead: async () => { delay = true; await expect.poll(() => !!release).toBe(true); },
    release: () => release?.(),
  };
}

test("quick AC counters retain the voltage input model and the ammeter has separate total RMS", async ({ page }, info) =>
{
  const { volts, amps, readings, devices, select } = await open(page);
  const key = (panel: typeof volts, name: string) => panel.getByRole("button", { name, exact: true });
  await expect(key(volts, "Hz")).toBeDisabled();
  await expect(key(volts, "Total RMS")).toHaveCount(0);
  await key(volts, "AC").click();
  await key(volts, "Hz").click();
  readings.set(1, { type: "frequency", hertz: 1000 });
  await expect(volts.locator("output")).toHaveText("1 kHz");
  await expect(volts.getByLabel("Input model").locator("option:checked")).toContainText("5 MΩ");
  await expect.poll(() => [...devices.values()][0].port.settings.mode).toBe("frequency");
  await key(volts, "Hold").click();
  await expect(key(volts, "Hold")).toHaveAttribute("aria-pressed", "true");
  readings.set(1, { type: "frequency", hertz: 2000 });
  await volts.screenshot({ path: info.outputPath("voltmeter-frequency.png") });
  await select(2);
  await expect(key(amps, "Hz")).toBeDisabled();
  await key(amps, "Total RMS").click();
  readings.set(2, { type: "value", amperes: 5 });
  await expect(amps.locator("output")).toHaveText("5 A");
  await expect.poll(() => [...devices.values()].find(d => d.port.meter === 2)?.port.settings.mode).toBe("totalRms");
  await amps.screenshot({ path: info.outputPath("ammeter-total-rms.png") });
  readings.set(2, { type: "waiting" });
  await key(amps, "AC").click();
  await key(amps, "Hz").click();
  await expect(amps).toContainText("Waiting for sampled zero crossings");
  await expect(key(amps, "Hold")).toBeDisabled();
  readings.set(2, { type: "frequency", hertz: 50 });
  await expect(amps.locator("output")).toHaveText("50 Hz");
  await expect(volts.locator("output")).toHaveText("1 kHz");
  await amps.screenshot({ path: info.outputPath("ammeter-frequency.png") });
  await key(amps, "Hz").click();
  readings.set(2, { type: "value", amperes: 4 });
  await expect(amps.locator("output")).toHaveText("4 A");
  await expect(amps).toContainText("AC RMS");
  await page.getByRole("tab", { name: /VM1/ }).click();
  await key(volts, "Hz").click();
  readings.set(1, { type: "value", volts: 0.25 });
  await expect(volts.locator("output")).toHaveText("250 mV");
  await expect(key(volts, "Hold")).toHaveAttribute("aria-pressed", "false");
});

test("quick recording starts on MAX, cycles through readings and pauses independently", async ({ page }, info) =>
{
  const { volts, amps, select } = await open(page);
  const key = (panel: typeof volts, name: string) => panel.getByRole("button", { name, exact: true });
  await select(2);
  for (const [panel, unit] of [[volts, "V"], [amps, "A"]] as const)
  {
    await page.getByRole("tab", { name: unit === "V" ? /VM1/ : /AM2/ }).click();
    const cycle = key(panel, "MIN MAX");
    await cycle.click();
    await expect(panel).toContainText("MAX · 4 readings");
    await expect(panel.locator("output")).toHaveText("1 " + unit);
    await cycle.click();
    await expect(panel.locator("output")).toHaveText("-500 m" + unit);
    await cycle.click();
    await expect(panel.locator("output")).toHaveText(unit === "V" ? "125 mV" : "250 mA");
    await key(panel, "Hold").click();
    await expect(panel).toContainText("AVG · 4 readings · Paused");
    await panel.screenshot({ path: info.outputPath(unit === "V" ? "voltmeter-recording.png" : "ammeter-recording.png") });
    await expect.poll(() => panel.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
    await cycle.click();
    await expect(panel.locator("output")).toHaveText(unit === "V" ? "-375 mV" : "-250 mA");
  }
  await page.getByRole("tab", { name: /VM1/ }).click();
  await key(volts, "Hold").click();
  await key(volts, "Clear").click();
  await expect(volts).not.toContainText("readings");
  await page.getByRole("tab", { name: /AM2/ }).click();
  await expect(amps).toContainText("Present · 4 readings · Paused");
  await key(amps, "AC").click();
  await expect(amps).not.toContainText("readings");
  await expect(key(amps, "Hold")).toHaveAttribute("aria-pressed", "false");
});

test("the voltage input model persists across function changes without changing the ammeter", async ({ page }) =>
{
  const { volts, amps, select, devices, launch } = await open(page);
  const model = volts.getByRole("combobox", { name: "Input model" });
  await expect(model).toHaveValue("realistic");
  await model.selectOption("ideal");
  await volts.getByRole("button", { name: "AC", exact: true }).click();
  await expect.poll(() => [...devices.values()][0]?.port.settings).toEqual({ mode: "acRms", ideal: true });
  await volts.getByRole("button", { name: "Close meter VM1" }).click();
  await launch.click();
  await expect(model).toHaveValue("ideal");
  await model.selectOption("realistic");
  await expect(model.locator("option:checked")).toContainText("5 MΩ");
  await select(2);
  await expect(amps).toBeVisible();
  await expect(amps.getByLabel("Input model")).toHaveCount(0);
});

test("keyboard controls show polarity and restore the mode without Hold", async ({ page }, info) =>
{
  const { volts, readings, devices, launch } = await open(page);
  const button = (name: string) => volts.getByRole("button", { name, exact: true });
  const output = volts.locator("output");
  await expect(output).toHaveText("-375 mV");
  await expect(volts.locator(".vi-screen")).not.toContainText("Auto");
  await expect(volts).toContainText("V+ OUT1");
  await expect(volts).toContainText("COM REF");
  await button("AC").press("Space");
  await expect(volts).toContainText("AC RMS");
  await expect(volts.getByLabel("Range")).toHaveCount(0);
  await expect.poll(() => [...devices.values()][0]?.port.settings).toEqual({ mode: "acRms" });
  readings.set(1, { type: "value", volts: 1.25 });
  await expect(output).toHaveText("1.25 V");
  await expect(volts.locator(".vi-screen")).not.toContainText("Fixed");
  await button("Hold").press("Enter");
  await expect(volts).toContainText("held");
  await volts.screenshot({ path: info.outputPath("voltmeter.png") });
  readings.set(1, { type: "value", volts: 0 });
  await button("Close meter VM1").press("Space");
  await launch.press("Enter");
  await expect(output).toHaveText("0 V");
  await expect(volts).toContainText("live");
  await expect(volts).toContainText("AC RMS");
  await button("Hold").press("Space");
  await expect(volts).toContainText("held");
  readings.set(1, { type: "value", volts: 0.1 });
  await button("Hold").press("Enter");
  await expect(output).toHaveText("100 mV");
});

test("quick selection keeps two branches and a voltage probe independent across edits", async ({ page }, info) =>
{
  const { volts, amps, other, select, readings, calls, profiles, invalidate, waitForRead, release } = await open(page);
  await expect(volts.locator("output")).toHaveText("-375 mV");
  await waitForRead();
  await select(2);
  await select(3);
  release();
  await expect(amps.locator("output")).toHaveText("-250 mA");
  await expect(amps).toContainText("Branch AM2 · A → COM");
  await expect(other.locator("output")).toHaveText("8 A");
  await page.getByRole("tab", { name: /AM2/ }).click();
  await amps.getByRole("button", { name: "Hold" }).press("Space");
  await expect(amps).toContainText("held");
  await page.getByRole("tab", { name: /AM3/ }).click();
  await other.getByRole("button", { name: "AC", exact: true }).press("Enter");
  await expect.poll(() => profiles.get("ammeter/2")?.profile.settings).toEqual({ mode: "acRms" });
  await expect(amps.getByLabel("Range")).toHaveCount(0);
  await expect(volts.getByLabel("Range")).toHaveCount(0);
  readings.set(2, { type: "value", amperes: 0 });
  readings.set(3, { type: "value", amperes: 7.5 });
  await expect(other.locator("output")).toHaveText("7.5 A");
  await expect(amps.locator("output")).toHaveText("-250 mA");
  await page.getByRole("tab", { name: /AM2/ }).click();
  await amps.screenshot({ path: info.outputPath("ammeter.png") });
  for (const panel of [volts, amps, other])
  {
    await page.getByRole("tab", { name: panel === volts ? /VM1/ : panel === amps ? /AM2/ : /AM3/ }).click();
    expect(await panel.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
  }
  expect(calls.filter(action => action.type === "start")).toHaveLength(1);
  invalidate();
  await expect(amps.locator("output")).toHaveText("0 A");
  await expect(amps).toContainText("live");
  await expect(other).toContainText("AC RMS");
  expect(calls.filter(action => action.type === "start")).toHaveLength(2);
  await page.getByRole("tab", { name: "Other" }).click();
  for (const panel of [volts, amps, other]) { await expect(panel).toBeHidden(); }
  await expect.poll(() => calls.at(-1)?.type).toBe("stop");
});

test("invalid connections never start acquisition", async ({ page }) =>
{
  const { volts, amps, select, calls } = await open(page, true);
  await expect(volts).toContainText("disconnected");
  await expect(volts).toContainText("Open probe");
  await select(2);
  await expect(amps).toContainText("Connect in series");
  await expect(amps.locator("output")).toHaveCount(0);
  expect(calls).toHaveLength(0);
});

test("a conflicting impedance test leaves the voltage probe connected", async ({ page }) =>
{
  const { volts, select, calls, readings } = await open(page);
  await expect(volts.locator("output")).toHaveText("-375 mV");
  await select(4);
  await expect(page.getByRole("region", { name: "Impedance meter ZM4" })).toContainText("Close the voltage");
  readings.set(1, { type: "value", volts: 1 });
  await expect(volts.locator("output")).toHaveText("1 V");
  expect(calls.filter(action => action.type === "add")).toHaveLength(1);
});

test("missing readings and solver errors clear the value until a successful retry", async ({ page }) =>
{
  const { volts, readings, fail } = await open(page);
  await expect(volts.locator("output")).toHaveText("-375 mV");
  readings.delete(1);
  await expect(volts).toContainText("Missing voltmeter reading");
  fail("The circuit is singular");
  await expect(volts).toContainText("singular");
  await expect(volts.locator("output")).toHaveCount(0);
  fail("");
  readings.set(1, { type: "value", volts: 6 });
  await volts.getByRole("button", { name: "Retry" }).click();
  await expect(volts.locator("output")).toHaveText("6 V");
});

test("automatic voltage and current scale with the signed sample and retain the held prefix", async ({ page }) =>
{
  const { volts, amps, readings, select } = await open(page);
  await select(2);
  readings.set(1, { type: "value", volts: -0.0000023 });
  readings.set(2, { type: "value", amperes: -9.5e-9 });
  await expect(volts.locator("output")).toHaveText("-2.3 µV");
  await expect(amps.locator("output")).toHaveText("-9.5 nA");
  await expect(amps.locator(".vi-screen")).not.toContainText("6 A");
  const hold = amps.getByRole("button", { name: "Hold" });
  await hold.click();
  await expect(amps).toContainText("held");
  readings.set(1, { type: "value", volts: 999.9999 });
  readings.set(2, { type: "value", amperes: 1200 });
  await expect(volts.locator("output")).toHaveText("1 kV");
  await expect(amps.locator("output")).toHaveText("-9.5 nA");
  await hold.click();
  await expect(amps.locator("output")).toHaveText("1.2 kA");
});

test("detached meter controls and readings share the tab session and redock without restarting", async ({ page }) =>
{
  const { calls, volts, readings, select } = await open(page);
  await expect(volts.locator("output")).toHaveText("-375 mV");
  const child = await page.context().newPage();
  const deliver = (target: Page, payload: unknown) => target.evaluate(data => {
    const tauri = (window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<void> } }).__TAURI_INTERNALS__;
    return tauri.invoke("plugin:event|emit", { event: "tiara:instrument", payload: data });
  }, payload);
  const second = await page.context().newPage();
  const windows = new Map<string, Page>();
  for (const target of [child, second]) {
    await target.exposeFunction("toHost", (payload: unknown) => deliver(page, payload));
    await mockTauri(target, () => {
      Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: { invoke: async (cmd: string, args: { id: string; message: unknown }) => {
        if (cmd === "instrument_message") {
          await (window as unknown as { toHost: (data: unknown) => Promise<void> }).toHost([args.id, args.message]);
        }
      } } });
    });
  }
  let closed = false;
  await page.exposeFunction("windowPort", async (command: string, id: string, message: unknown) => {
    if (command === "dock_open") {
      const target = windows.size ? second : child;
      windows.set(id, target);
      await target.goto("/?detached=" + id);
    }
    if (command === "instrument_message") { await deliver(windows.get(id)!, [id, message]); }
    if (command === "dock_done") { closed = true; }
  });
  await page.evaluate(() => {
    type Invoke = (command: string, args: Record<string, unknown>) => Promise<unknown>;
    const host = window as unknown as { __TAURI_INTERNALS__: { invoke: Invoke }; windowPort: (...args: unknown[]) => Promise<void> };
    const previous = host.__TAURI_INTERNALS__.invoke;
    host.__TAURI_INTERNALS__.invoke = (command, args) =>
      ["dock_open", "dock_done", "instrument_message"].includes(command)
        ? host.windowPort(command, args.id, args.message) : previous(command, args);
  });
  await page.getByRole("button", { name: "Detach", exact: true }).click();
  const meter = child.getByRole("region", { name: "Voltmeter VM1" });
  await expect(meter.locator("output")).toHaveText("-375 mV");
  await meter.getByRole("button", { name: "Hold" }).click();
  await expect(meter).toContainText("held");
  readings.set(1, { type: "value", volts: 10 });
  await select(2);
  await expect(page.getByRole("tab", { name: /AM2/ })).toHaveAttribute("aria-selected", "true");
  await expect(meter.locator("output")).toHaveText("-375 mV");
  await page.getByRole("button", { name: "Detach", exact: true }).click();
  await expect(second.getByRole("region", { name: "Ammeter AM2" })).toContainText("-250 mA");
  await moveSelectedTab(child, "Window 2");
  await expect(second.getByRole("tab")).toHaveCount(2);
  await expect(second.getByRole("region", { name: "Voltmeter VM1" })).toContainText("held");
  await second.getByRole("tab", { name: /AM2/ }).click();
  await expect(second.getByRole("region", { name: "Ammeter AM2" })).toContainText("-250 mA");
  await second.getByRole("tab", { name: /VM1/ }).click();
  await expect(second.getByRole("region", { name: "Voltmeter VM1" })).toContainText("held");
  await moveSelectedTab(second);
  await expect.poll(() => closed).toBe(true);
  await page.getByRole("tab", { name: /VM1/ }).click();
  await expect(volts).toContainText("held");
  await volts.getByRole("button", { name: "Hold" }).click();
  await expect(volts.locator("output")).toHaveText("10 V");
  expect(calls.filter(action => action.type === "start")).toHaveLength(1);
  await page.getByRole("button", { name: "Move Properties", exact: true }).click();
  await page.getByRole("menuitem", { name: "Move to Window 1", exact: true }).click();
  await expect(second.getByRole("tab", { name: "Properties" })).toHaveAttribute("aria-selected", "true");
  await moveSelectedTab(second);
  await expect(page.getByRole("tab", { name: "Properties", exact: true })).toBeVisible();
});

test("packaged CSP permits the RSX meter, including long press to clear", async ({ page }) => {
  const url = "http://127.0.0.1:1422/";
  await page.route(url, async route => {
    const response = await route.fetch();
    await route.fulfill({ response, headers: { ...response.headers(), "content-security-policy": tauriConfig.app.security.csp } });
  });
  const { volts } = await open(page, false, url);
  await expect(volts.locator("output")).toHaveText("-375 mV");
  const cycle = volts.getByRole("button", { name: "MIN MAX", exact: true });
  await cycle.click();
  await expect(volts).toContainText("MAX · 4 readings");
  await cycle.click({ delay: 1100 });
  await expect(cycle).toHaveAttribute("aria-pressed", "false");
  await expect(volts).not.toContainText("readings");
});

test("a missing WASM module leaves the workbench and meter close action usable", async ({ page }) => {
  await page.route(/tiara_rsx_bg.*\.wasm/, route => route.abort());
  const { volts, devices } = await open(page);
  await expect(volts.getByRole("alert")).toContainText("Could not load the instrument display");
  await volts.getByRole("button", { name: "Close meter VM1" }).click();
  await expect.poll(() => devices.size).toBe(0);
  await expect(page.getByRole("button", { name: "Open voltmeter" })).toBeEnabled();
});
