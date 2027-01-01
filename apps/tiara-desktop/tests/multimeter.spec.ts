import { expect, test, type Page } from "@playwright/test";
import type { SweepRequest } from "../src/instruments/characteristics";
import { emptySnapshot } from "../src/types";
import { emptyAnalysis } from "../src/analysis";
import type { Action, BenchMeter, Channel, Status } from "../src/instruments/types";
import type { MultimeterSettings, PreferenceAction } from "../src/instruments/preferenceTypes";
import { mockTauri } from "./fixtures/tauri";

function read(settings: MultimeterSettings, channels: Channel[], volts: number, ohms: number): BenchMeter["reading"]
{
  const port = channels[0]?.port;
  if (!port) { return { type: "open" }; }
  if (port.type === "current")
  {
    return { type: "value", value: settings.mode === "dcAmperes" ? -0.02 : 0.0012, unit: "A" };
  }
  if (port.type !== "voltage") { throw new Error("Missing tester leads"); }
  if (settings.mode === "diode") { return port.leads[0].type === "ground" ? { type: "open" } : { type: "value", value: 0.6548, unit: "V" }; }
  if (settings.mode === "capacitance") { return { type: "value", value: 47e-9, unit: "F" }; }
  if (settings.mode === "frequency") { return { type: "value", value: 2500, unit: "Hz" }; }
  if (settings.mode === "period") { return { type: "value", value: 1 / 2500, unit: "s" }; }
  if (settings.mode === "kelvin")
  {
    expect(channels).toHaveLength(2);
    return { type: "value", value: 1, unit: "Ω" };
  }
  if (settings.mode === "resistance" || settings.mode === "continuity")
  {
    if (!Number.isFinite(ohms)) { return { type: "open" }; }
    return { type: "value", value: ohms, unit: "Ω" };
  }
  if (settings.mode === "acVolts") { return { type: "value", value: 0.5 / Math.SQRT2, unit: "V" }; }
  return { type: "value", value: port.leads[0].type === "ground" ? -volts : volts, unit: "V" };
}

async function open(page: Page)
{
  const saved = new Map<number, { revision: number; settings: MultimeterSettings }>();
  const calls: Action[] = [];
  const bindings = new Map<string, Channel[]>();
  const samples = new Map<string, number>();
  let volts = 0.75;
  let ohms = 3000;
  let next = 0;
  const status: Status = { owner: "RC:[]", devices: [], session: null, revision: "0", lastPs: null,
    ready: false, mode: null, ports: ["voltage", "current"], maxFrames: 2000, maxReadings: 8000 };
  await page.exposeFunction("preferences", (action: PreferenceAction<"multimeter">) =>
  {
    const { slot, device } = action.key;
    expect(device).toBe("multimeter");
    const entry = saved.get(slot) ?? { revision: 0, settings: { mode: "dcVolts" as const } };
    if (action.type === "save")
    {
      expect(action.revision).toBe(entry.revision++);
      entry.settings = action.profile.settings;
      saved.set(slot, entry);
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
        status.ports = action.mode.type === "impedance" ? ["impedance", "schematicImpedance", "schematicLcr"] : ["voltage", "current", "drive"];
        status.session = "RC/" + status.revision;
        break;
      case "addMeter": case "meter":
      {
        const instance = action.type === "addMeter" ? (added = String(++next)) : action.instance;
        const impedance = ["resistance", "continuity", "kelvin", "capacitance", "diode"].includes(action.settings.mode);
        samples.set(instance, 0);
        expect(status.mode?.type).toBe(impedance ? "impedance" : "waveform");
        bindings.set(instance, action.channels);
        status.devices = [...status.devices.filter(item => item.instance !== instance), {
          instance, meter: { settings: action.settings, held: false,
            schedule: action.channels.length ? { armed: !action.settings.trigger?.count, completed: 0, lastReadingPs: null, nextPs: 0 } : null,
            statistics: { paused: false, count: 0, minimum: 0, average: 0, maximum: 0 }, reading: { type: action.channels.length ? "waiting" : "open" } },
          channels: action.channels.map(c => ({ number: c.number,
            kind: impedance ? "impedance" : c.port.type, frequencyHz: null, units: [] })),
        }];
        break;
      }
      case "meterTrigger":
      {
        const meter = status.devices.find(d => d.instance === action.instance)?.meter;
        if (!meter?.schedule || !meter.settings.trigger?.count) { throw new Error("Missing single trigger"); }
        meter.schedule.armed = action.arm;
        if (action.arm) { meter.schedule.completed = 0; }
        break;
      }
      case "meterStatistics":
      {
        const stats = status.devices.find(d => d.instance === action.instance)?.meter?.statistics;
        if (!stats) { throw new Error("Missing statistics"); }
        if (action.control === "clear") { stats.count = 0; }
        else { stats.paused = action.control === "pause"; }
        break;
      }
      case "hold":
      {
        const device = status.devices.find(d => d.instance === action.instance);
        if (!device?.meter || action.channel !== 1) { throw new Error("Unexpected Hold request"); }
        device.meter.held = action.hold;
        break;
      }
      case "acquire":
        for (const { instance, meter } of status.devices)
        {
          if (!meter || meter.held || !meter.schedule?.armed) { continue; }
          if (meter.settings.secondary)
          {
            meter.secondary = read({ ...meter.settings, mode: meter.settings.secondary }, bindings.get(instance)!.slice(-1), volts, ohms);
          }
          if (++meter.schedule.completed === meter.settings.trigger?.count) { meter.schedule.armed = false; }
          const reading = meter.reading = read(meter.settings, bindings.get(instance)!, volts, ohms);
          meter.continuity = meter.settings.mode === "continuity" && reading.type === "value"
            ? { connected: ohms <= (meter.settings.continuityOhms ?? 10), testVolts: ohms / 1000 } : undefined;
          if (meter.settings.readingHold && reading.type === "value")
          {
            const count = (samples.get(instance) ?? 0) + 1;
            samples.set(instance, count);
            meter.held = count >= 4;
          }
          const stats = meter.statistics;
          if (stats && !stats.paused && reading.type === "value")
          {
            stats.minimum = stats.count ? Math.min(stats.minimum, reading.value) : reading.value;
            stats.maximum = stats.count ? Math.max(stats.maximum, reading.value) : reading.value;
            stats.average += (reading.value - stats.average) / ++stats.count;
          }
        }
        break;
      case "remove": status.devices = status.devices.filter(d => d.instance !== action.instance); break;
      case "stop": status.ready = false; status.session = null; status.devices = []; break;
      default: throw new Error("Unexpected action " + action.type);
    }
    if (action.type !== "status" && action.type !== "acquire") { status.revision = String(Number(status.revision) + 1); }
    return { type: "status", status, added };
  });
  await mockTauri(page, ({ empty, analysis }) =>
  {
    const parts = [1, 2].map(id => ({
      id, hidden: false, locked: false, mirrored: false, rotation: "None", kind: id === 1 ? "R" : "Ammeter",
      label: id === 1 ? "R1" : "AM2", value: "1000", at: { x: 8 + (id - 1) * 12, y: 12 }, pins: [{ name: "1", offset: { x: 0, y: -2 } }],
    }));
    parts.push({ ...parts[0], id: 3, label: "DUT", pins: [
      { name: "1", offset: { x: 0, y: -2 } }, { name: "2", offset: { x: 0, y: 2 } }] },
      { ...parts[0], id: 4, kind: "C", label: "C1", value: "47n" },
      { ...parts[0], id: 5, kind: "D", label: "D1", value: "D", at: { x: 34, y: 14 },
        pins: [{ name: "A", offset: { x: -3, y: 0 } }, { name: "K", offset: { x: 3, y: 0 } }] });
    const documents = ["RC", "Other"].map(name => ({ name, id: name, modified: false }));
    const quickMeters = [{ id: 2, device: "ammeter", positive: null, reference: null, branch: "AM2", error: null }];
    const sheet = { ...empty, documentId: "RC", interactiveOwner: "RC:[]", parts, quickMeters, documents };
    const ports = window as unknown as { characteristics: (r: unknown) => unknown; instrument: (a: unknown) => unknown; preferences: (a: unknown) => unknown };
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: { invoke: (command: string, args: Record<string, unknown> = {}) =>
    {
      switch (command)
      {
        case "instrument_preferences": return ports.preferences(args.action);
        case "instrument_action": return ports.instrument(args.action);
        case "multimeter_characteristics": return ports.characteristics(args.request);
        case "analysis_status": return analysis;
        case "library_snapshot": return { installed: true, totalModels: 0, categories: [], groups: [] };
        case "interactive_status": return { owner: sheet.interactiveOwner, epoch: "1", mode: "dc", running: false, busy: false, analysis };
        case "activate_document": sheet.documentId = String(args.id); sheet.interactiveOwner = args.id + ":[]"; break;
      }
      return structuredClone(sheet);
    } } });
  }, { empty: emptySnapshot, analysis: emptyAnalysis });
  await page.goto("/");
  const launch = async () =>
  {
    for (const id of ["mnTM", "Voltmeter", "mnDMMVirtual"])
    {
      await page.locator('[data-command-id="' + id + '"]').press("Enter");
    }
  };
  await launch();
  const panel = (slot: number) => page.getByRole("region", { name: "Simulated multimeter " + slot });
  const button = (name: string, slot = 1) => panel(slot).getByRole("button", { name, exact: true });
  const connect = (slot = 1) => panel(slot).getByLabel("HI", { exact: true }).selectOption({ label: "R1 · 1" });
  const reading = (slot = 1) => panel(slot).locator("output");
  await expect(reading()).toHaveText("Open");
  return { resistance: (value: number) => { ohms = value; }, calls, panel, launch, button, connect, reading, update: (value: number) => { volts = value; } };
}

test("independent leads, automatic SI prefixes and Hold on two bench meters", async ({ page }, info) =>
{
  const { calls, panel, button, connect, reading, update } = await open(page);
  await connect();
  await expect(reading()).toHaveText("750 mV");
  await button("Hold").press("Space");
  await expect(panel(1)).toContainText("held");
  await button("+ Meter").press("Enter");
  await panel(2).getByLabel("LO", { exact: true }).selectOption({ label: "R1 · 1" });
  await panel(2).getByLabel("HI", { exact: true }).selectOption({ label: "Ground" });
  await expect(reading(2)).toHaveText("-750 mV");
  update(1200);
  await expect(reading(2)).toHaveText("-1.2 kV");
  await page.getByRole("tab", { name: "Multimeter 1" }).click();
  await expect(reading()).toHaveText("750 mV");
  await expect(panel(1).getByLabel("Range")).toHaveCount(0);
  await page.locator(".dmm-bench:visible").screenshot({ path: info.outputPath("meters.png") });
  await button("Minimize multimeter 1").press("Space");
  await page.getByRole("tab", { name: "Multimeter 2" }).click();
  await button("Minimize multimeter 2", 2).press("Enter");
  update(9.25);
  await page.getByRole("tab", { name: "Multimeter 1" }).click();
  await expect(reading()).toHaveText("750 mV");
  await page.getByRole("tab", { name: "Multimeter 2" }).click();
  await expect(reading(2)).toHaveText("-9.25 V");
  await expect(panel(2).getByLabel("HI", { exact: true })).not.toBeVisible();
  await page.getByRole("tab", { name: "Multimeter 1" }).click();
  await button("Restore multimeter 1").press("Enter");
  await page.getByRole("tab", { name: "Multimeter 2" }).click();
  await button("Restore multimeter 2", 2).press("Space");
  update(1200);
  await page.getByRole("tab", { name: "Multimeter 1" }).click();
  await button("Hold").press("Space");
  await expect(reading()).toHaveText("1.2 kV");
  await page.getByRole("tab", { name: "Multimeter 2" }).click();
  await button("Close multimeter 2", 2).click();
  await expect.poll(() => calls.some(a => a.type === "remove")).toBe(true);
  await button("Stop").click();
  await expect(reading()).toHaveText("—");
  await expect.poll(() => calls.at(-1)?.type).toBe("stop");
  await button("Run").click();
  await expect(reading()).toHaveText("1.2 kV");
});

test("bench voltage loading is independent per meter and only offered in voltage modes", async ({ page }) =>
{
  const { calls, panel, button, connect } = await open(page);
  await connect();
  const first = panel(1).getByRole("combobox", { name: "Input model" });
  await first.selectOption("ideal");
  await button("ACV").click();
  await expect.poll(() => calls.some(a => a.type === "meter" && a.settings.mode === "acVolts" && a.settings.ideal)).toBe(true);
  await button("+ Meter").click();
  await expect(panel(2).getByLabel("Input model")).toHaveValue("realistic");
  await page.getByRole("tab", { name: "Multimeter 1" }).click();
  await button("DCI").click();
  await expect(first).toHaveCount(0);
  await button("DCV").click();
  await expect(first).toHaveValue("ideal");
});

test("DC high impedance follows manual bands, Hold and restored per-meter preferences", async ({ page }, info) =>
{
  const { calls, panel, button, connect, reading, launch, update } = await open(page);
  const model = panel(1).getByLabel("Input model");
  const range = panel(1).getByLabel("DC range");
  await connect();
  await model.selectOption("high");
  await expect(range).toHaveValue("2V");
  await expect(panel(1)).toContainText("20 GΩ simulated load");
  await expect(reading()).toHaveText("750 mV");
  await panel(1).screenshot({ path: info.outputPath("high-impedance.png") });
  await button("Hold").click();
  await expect(range).toBeDisabled();
  await expect(model).toBeDisabled();
  await button("Hold").click();
  await range.selectOption("200mV");
  await expect(panel(1)).toContainText("Above selected range");
  await expect(reading()).toHaveText("750 mV");
  await range.selectOption("20V");
  await expect(panel(1)).toContainText("10 MΩ on this range");
  await expect.poll(() => calls.some(a => a.type === "meter" && a.settings.dcHighRange === "20V")).toBe(true);
  await button("ACV").click();
  await expect(range).toHaveCount(0);
  await button("DCV").click();
  await expect(range).toHaveValue("20V");
  await button("Close multimeter 1").click();
  await launch();
  await expect(range).toHaveValue("20V");
  await expect(reading()).toHaveText("Open");
  await range.selectOption("2V");
  update(-2.4);
  await connect();
  await expect(reading()).toHaveText("-2.4 V");
  await expect(panel(1)).not.toContainText("Above selected range");
  update(-2.401);
  await expect(panel(1)).toContainText("Above selected range");
  await model.selectOption("realistic");
  await expect(range).toHaveCount(0);
  await expect(panel(1)).not.toContainText("Above selected range");
});

test("series current, AC and resistance bindings, restored mode and owner change", async ({ page }) =>
{
  const { calls, panel, button, connect, reading, launch } = await open(page);
  await connect();
  await button("ACV").click();
  await expect(reading()).toHaveText("353.553 mV");
  await button("DCI").click();
  await expect(reading()).toHaveText("Open");
  await panel(1).getByLabel("Series ammeter").selectOption({ label: "AM2" });
  await expect(reading()).toHaveText("-20 mA");
  await button("ACI").press("Enter");
  await expect(reading()).toHaveText("1.2 mA");
  await button("Ω").click();
  await expect(reading()).toHaveText("3 kΩ");
  expect(calls.find(action => action.type === "addMeter" && action.settings.mode === "resistance"))
    .toMatchObject({ channels: [{ number: 1, port: { type: "voltage", leads: expect.any(Array) } }] });
  await panel(1).getByLabel("HI", { exact: true }).selectOption("");
  await expect(reading()).toHaveText("Open");
  await button("Close multimeter 1").click();
  await launch();
  await expect(button("Ω")).toHaveAttribute("aria-pressed", "true");
  await expect(reading()).toHaveText("Open");
  await page.getByRole("tab", { name: "Other" }).press("Enter");
  await expect(panel(1)).toHaveCount(0);
  await expect.poll(() => calls.at(-1)?.type).toBe("stop");
});

test("trace diode and transistor families with signed port bias, temperature overlays and a cursor", async ({ page }) =>
{
  const requests: SweepRequest[] = [];
  await page.exposeFunction("characteristics", (r: SweepRequest) =>
  {
    requests.push(r);
    return r.temperaturesC.flatMap(temperatureC => (r.biases.length ? r.biases : [null]).map(bias => ({
      temperatureC, bias, samples: Array.from({ length: r.points }, (_, index) =>
      {
        const voltage = r.startV + (r.stopV - r.startV) * index / (r.points - 1);
        return [voltage, (bias ?? voltage * 0.001) * (1 + temperatureC / 100)];
      }),
    })));
  });
  const { panel, button } = await open(page);
  const meter = panel(1);
  await button("Device characteristics").click();
  await button("Trace curves").click();
  const plot = meter.getByRole("region", { name: "Measured characteristic curves" });
  await expect(plot.getByRole("row")).toHaveCount(4);
  expect(requests[0]).toMatchObject({ device: "diode", mode: "diode", temperaturesC: [0, 27, 60], biases: [], saturationA: 1e-14 });
  const cursor = plot.getByRole("slider");
  const before = await cursor.getAttribute("aria-valuetext");
  await cursor.press("ArrowRight");
  await expect(cursor).not.toHaveAttribute("aria-valuetext", before!);
  await plot.getByRole("img").hover({ position: { x: 1, y: 1 } });
  await expect(cursor).toHaveValue("0");
  await plot.getByLabel("Log |I|").check();
  await button("NPN").click();
  await expect(plot).toHaveCount(0);
  await meter.locator("summary").filter({hasText:"Model and resolution"}).click();
  await meter.getByLabel("Gain exponent XTB").fill("1.5");
  await meter.getByLabel("Early VAF (V)").fill("100");
  await button("Trace curves").click();
  await expect(plot).toBeVisible();
  expect(requests[1]).toMatchObject({ device: "npn", mode: "output", biases: [1e-5, 2e-5, 3e-5], earlyV: 100, betaExponent: 1.5 });
  await button("IB 20 µA").click();
  await expect(button("IB 20 µA")).toHaveAttribute("aria-pressed", "true");
  const download = page.waitForEvent("download");
  await button("Export curves CSV").click();
  expect((await download).suggestedFilename()).toBe("npn-output.csv");
  await button("PNP").click();
  await button("Trace curves").click();
  await expect(plot).toBeVisible();
  expect(requests[2]).toMatchObject({ device: "pnp", mode: "output", stopV: -5, biases: [-1e-5,-2e-5,-3e-5] });
  await meter.getByLabel("Characteristic", { exact: true }).selectOption("input");
  await button("Trace curves").click();
  await expect(plot).toBeVisible();
  expect(requests[3]).toMatchObject({ mode: "input", biases: [-5], stopV: -0.78 });
  await meter.getByLabel("Characteristic", { exact: true }).selectOption("transfer");
  await meter.getByLabel("Junction temperatures").fill("27, 200");
  await button("Trace curves").click();
  await expect(meter.getByRole("alert")).toContainText("150");
  expect(requests).toHaveLength(4);
  await meter.getByLabel("Junction temperatures").fill("27, 50");
  await button("Trace curves").click();
  await expect(plot).toBeVisible();
  await button("← Meter").click();
  await button("+ Meter").click();
  await button("Device characteristics", 2).click();
  await expect(panel(2).getByRole("region", { name: "Measured characteristic curves" })).toHaveCount(0);
  await page.getByRole("tab", { name: "Multimeter 1" }).click();
  await button("Device characteristics").click();
  await expect(plot).toBeVisible();
  await page.setViewportSize({ width: 390, height: 760 });
  expect(await meter.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
});

test("REL captures two-wire lead loss, keeps signed differences and clears on mode changes", async ({ page }, info) =>
{
  const { button, connect, panel, reading, resistance } = await open(page);
  const math = panel(1).getByRole("combobox", { name: "Math", exact: true });
  const result = panel(1).getByLabel("Math reading");
  await button("Ω").click();
  await math.selectOption("relative");
  await expect(button("Capture")).toBeDisabled();
  await expect(result).toHaveText("REL —");
  resistance(0.25);
  await connect();
  await expect(reading()).toHaveText("250 mΩ");
  await button("Capture").click();
  await expect(result).toHaveText("REL 0 Ω");
  resistance(100.25);
  await expect(result).toHaveText("REL 100 Ω");
  await expect(reading()).toHaveText("100.25 Ω");
  await panel(1).screenshot({ path: info.outputPath("relative.png") });
  await button("Hold").click();
  await expect(button("Clear")).toBeDisabled();
  resistance(0.125);
  await expect(result).toHaveText("REL 100 Ω");
  await button("Hold").click();
  await expect(result).toHaveText("REL -125 mΩ");
  await panel(1).getByLabel("Reference (Ω)").fill("0.5");
  await expect(result).toHaveText("REL -375 mΩ");
  await panel(1).getByLabel("HI", { exact: true }).selectOption("");
  await expect(result).toHaveText("REL —");
  await button("Clear").click();
  await expect(math).toHaveValue("off");
  await math.selectOption("relative");
  await expect(panel(1).getByLabel("Reference (Ω)")).toHaveValue("");
  await button("DCV").click();
  await expect(math).toHaveValue("off");
  await connect();
  await math.selectOption("relative");
  await button("Capture").click();
  await button("+ Meter").click();
  await expect(panel(2).getByRole("combobox", { name: "Math", exact: true })).toHaveValue("off");
  await page.getByRole("tab", { name: "Multimeter 1" }).click();
  await expect(result).toHaveText("REL 0 V");
});

test("dBm and dB use measured voltage without sending references to the circuit", async ({ page }, info) =>
{
  const { button, connect, panel, reading, update, calls } = await open(page);
  const math = panel(1).getByRole("combobox", { name: "Math", exact: true });
  const result = panel(1).getByLabel("Math reading");
  const impedance = panel(1).getByLabel("Reference (Ω)");
  const reference = panel(1).getByLabel("Reference (dBm)");
  update(1);
  await connect();
  await expect(reading()).toHaveText("1 V");
  const start = calls.length;
  await math.selectOption("dBm");
  await expect(result).toHaveText("0 dBm");
  update(-2);
  await expect(result).toHaveText("6.0206 dBm");
  await panel(1).screenshot({ path: info.outputPath("dbm.png") });
  await math.selectOption("dB");
  await reference.fill("3");
  await expect(result).toHaveText("3.0206 dB");
  await panel(1).screenshot({ path: info.outputPath("db.png") });
  await impedance.fill("1.99");
  await expect(panel(1).getByRole("alert")).toContainText("2–8000");
  await impedance.fill("8001");
  await expect(result).toHaveText("—");
  await impedance.fill("8000");
  await reference.fill("-121");
  await expect(panel(1).getByRole("alert")).toContainText("120");
  await reference.fill("120");
  await expect(result).toHaveText("-123.0103 dB");
  await impedance.fill("2");
  await reference.fill("-120");
  await expect(result).toHaveText("153.0103 dB");
  update(0);
  await expect(result).toHaveText("−∞ dB");
  expect(calls.slice(start).filter(a => ["addMeter", "meter", "remove"].includes(a.type))).toEqual([]);
  await button("ACV").click();
  await expect(math).toHaveValue("off");
  await math.selectOption("dBm");
  await expect(result).toHaveText("-9.0309 dBm");
  await button("DCI").click();
  await expect(math.locator("option")).toHaveCount(5);
});

test("meter statistics pause independently and pass/fail includes both endpoints", async ({ page }, info) =>
{
  const { button, connect, panel, reading, update } = await open(page);
  const math = panel(1).getByRole("combobox", { name: "Math", exact: true });
  const result = panel(1).getByLabel("Limit result");
  const count = panel(1).getByLabel("Sample count");
  await connect();
  await expect(reading()).toHaveText("750 mV");
  await math.selectOption("statistics");
  await expect(panel(1).locator("dd")).toHaveText(["750 mV", "750 mV", "750 mV"]);
  await button("Pause").click();
  await expect(button("Resume")).toBeVisible();
  const previous = await count.textContent();
  update(-1);
  await expect(reading()).toHaveText("-1 V");
  expect(await count.textContent()).toBe(previous);
  await button("Clear").click();
  await expect(count).toHaveText("0 samples");
  await expect(panel(1).locator("dd")).toHaveText(["—", "—", "—"]);
  await button("Resume").click();
  await expect(panel(1).locator("dd")).toHaveText(["-1 V", "-1 V", "-1 V"]);
  update(2);
  await expect(panel(1).locator("dd").last()).toHaveText("2 V");
  await panel(1).screenshot({ path: info.outputPath("statistics.png") });
  await math.selectOption("limits");
  const low = panel(1).getByLabel("Lower (V)");
  const high = panel(1).getByLabel("Upper (V)");
  await low.fill("3");
  await high.fill("2");
  await expect(result).toHaveText("Invalid");
  await low.fill("-1");
  await expect(result).toHaveText("Pass");
  await panel(1).screenshot({ path: info.outputPath("limits.png") });
  update(-1);
  await expect(reading()).toHaveText("-1 V");
  await expect(result).toHaveText("Pass");
  update(-1.001);
  await expect(result).toHaveText("Below");
  update(2.001);
  await expect(result).toHaveText("Above");
  await panel(1).getByLabel("HI", { exact: true }).selectOption("");
  await expect(result).toHaveText("—");
});

test("saved sensor segments follow live values and stay local to the selected meter", async ({ page }, info) =>
{
  const { button, connect, panel, reading, update, launch } = await open(page);
  const math = (slot = 1) => panel(slot).getByRole("combobox", { name: "Math", exact: true });
  const result = panel(1).getByLabel("Sensor reading");
  const sensors = (slot = 1) => panel(slot).getByRole("combobox", { name: "Saved sensor" });
  await connect();
  await math().selectOption("sensor");
  await panel(1).getByLabel("Sensor name").fill("Probe A");
  await panel(1).getByLabel("Output unit").fill("°C");
  const pair = async (i: number, x: number, y: number) =>
  {
    await panel(1).getByLabel("Measured " + i).fill(String(x));
    await panel(1).getByLabel("Quantity " + i).fill(String(y));
  };
  await pair(1, 0, -10);
  await pair(2, 0, 30);
  await expect(button("Save")).toBeDisabled();
  await expect(panel(1).getByRole("alert")).toContainText("duplicates");
  await pair(2, 1, 30);
  await button("Add pair").click();
  await pair(3, 2, 40);
  await expect(reading()).toHaveText("750 mV");
  await expect(result).toHaveText("20 °C");
  await panel(1).screenshot({ path: info.outputPath("sensor.png") });
  await button("Save").click();
  await expect(sensors()).toHaveValue("Probe A");
  for (const [raw, text] of [[0, "-10 °C"], [1, "30 °C"], [1.5, "35 °C"], [2, "40 °C"],
    [2.01, "Outside curve"], [-0.1, "Outside curve"]] as const)
  {
    update(raw);
    await expect(result).toHaveText(text);
  }
  await button("Edit sensor").click();
  await pair(1, 0, -20);
  await button("Save").click();
  await button("+ Meter").click();
  await math(2).selectOption("sensor");
  await expect(sensors(2).locator("option")).toHaveCount(1);
  await button("Close multimeter 2", 2).click();
  await button("Close multimeter 1").click();
  await launch();
  await math().selectOption("sensor");
  await sensors().selectOption("Probe A");
  await expect(result).toHaveText("—");
  update(0);
  await connect();
  await expect(result).toHaveText("-20 °C");
  await button("ACV").click();
  await expect(math().locator('[value=sensor]')).toHaveJSProperty("disabled", true);
  await button("Ω").click();
  await math().selectOption("sensor");
  await expect(sensors().locator("option")).toHaveCount(1);
  await panel(1).getByLabel("Sensor name").fill("Thermistor");
  await panel(1).getByLabel("Output unit").fill("°C");
  await pair(1, 2000, 40);
  await pair(2, 4000, 20);
  await expect(result).toHaveText("30 °C");
  await button("DCI").click();
  await panel(1).getByLabel("Series ammeter").selectOption({ label: "AM2" });
  await math().selectOption("sensor");
  await panel(1).getByLabel("Sensor name").fill("Loop");
  await panel(1).getByLabel("Output unit").fill("%");
  await pair(1, -0.02, 100);
  await pair(2, -0.004, 0);
  await expect(result).toHaveText("100 %");
});

test("continuity is inclusive, per meter and retained when reopened", async ({ page }, info) =>
{
  const { button, connect, panel, resistance, launch } = await open(page);
  await button("Cont").click();
  const threshold = panel(1).getByLabel("Threshold (Ω)");
  await expect(threshold).toHaveValue("10");
  const result = (slot = 1) => panel(slot).locator(".vi-screen small");
  await expect(result()).toHaveText("Disconnected leads");
  resistance(Infinity);
  await connect();
  await expect(result()).toHaveText("Open circuit");
  for (const ohms of [9, 10, 11])
  {
    resistance(ohms);
    await expect(result()).toHaveText((ohms <= 10 ? "Continuity" : "No continuity") + " · " + ohms + " mV at 1 mA");
  }
  await threshold.fill("2001");
  await threshold.press("Enter");
  await expect(threshold).toHaveValue("10");
  await threshold.fill("11");
  await threshold.press("Enter");
  await expect(result()).toHaveText("Continuity · 11 mV at 1 mA");
  await panel(1).screenshot({ path: info.outputPath("continuity.png") });
  await button("+ Meter").click();
  await button("Cont", 2).click();
  await connect(2);
  await expect(result(2)).toHaveText("No continuity · 11 mV at 1 mA");
  await page.getByRole("tab", { name: "Multimeter 1" }).click();
  await expect(result()).toHaveText("Continuity · 11 mV at 1 mA");
  await page.getByRole("tab", { name: "Multimeter 2" }).click();
  await button("Close multimeter 2", 2).click();
  await button("Close multimeter 1").click();
  await launch();
  await expect(threshold).toHaveValue("11");
  await expect(result()).toHaveText("Disconnected leads");
});

test("Reading Hold captures independently and release restores the DC input", async ({ page }, info) =>
{
  const { button, connect, panel, reading, update, calls } = await open(page);
  const input = panel(1).getByLabel("Input model");
  await input.selectOption("ideal");
  await connect();
  const tolerance = panel(1).getByLabel("Stability");
  await expect(tolerance).toHaveValue("0.1%");
  await expect(tolerance.locator("option")).toHaveText(["0.01%", "0.1%", "1%", "10%"]);
  await tolerance.selectOption("1%");
  await button("Reading Hold").click();
  await expect(button("Hold")).toHaveAttribute("aria-pressed", "true");
  await expect(panel(1)).toContainText("Reading Hold · 10 MΩ");
  await expect(tolerance).toBeDisabled();
  expect(calls.some(a => (a.type === "meter" || a.type === "addMeter") && a.settings.readingHold === "1%")).toBeTruthy();
  await panel(1).screenshot({ path: info.outputPath("reading-hold.png") });
  await button("+ Meter").click();
  await connect(2);
  update(0.5);
  await expect(reading(2)).toHaveText("500 mV");
  await page.getByRole("tab", { name: "Multimeter 1" }).click();
  await expect(reading()).toHaveText("750 mV");
  await button("Hold").click();
  await expect(button("Reading Hold")).toHaveAttribute("aria-pressed", "false");
  await expect(input).toHaveValue("ideal");
  await expect(reading()).toHaveText("500 mV");
});

test("four-wire resistance requires both pairs and reuses only the force pair for two wires", async ({ page }, info) =>
{
  const { button, connect, panel, reading, calls, resistance } = await open(page);
  resistance(1.2);
  await button("Ω").click();
  await connect();
  await expect(reading()).toHaveText("1.2 Ω");
  await button("4W Ω").click();
  const meter = panel(1);
  await expect(meter).toContainText("Connect both force and sense pairs.");
  await meter.getByLabel("CH2 sense hi").selectOption({ label: "DUT · 1" });
  await expect(reading()).toHaveText("Open");
  await meter.getByLabel("CH2 sense lo").selectOption({ label: "DUT · 2" });
  await expect(reading()).toHaveText("1 Ω");
  const bound = calls.filter(a => a.type === "meter" || a.type === "addMeter");
  expect(bound.at(-1)?.channels).toMatchObject([
    { number: 1, port: { leads: [{ value: { part: 1, name: "1" } }, { type: "ground" }] } },
    { number: 2, port: { leads: [{ value: { part: 3, name: "1" } }, { value: { part: 3, name: "2" } }] } },
  ]);
  await meter.screenshot({path: info.outputPath("kelvin.png")});
  await button("Hold").click();
  await expect(meter.getByLabel("CH2 sense lo")).toBeDisabled();
  await button("Hold").click();
  await button("Ω").click();
  await expect(reading()).toHaveText("1.2 Ω");
  await expect(meter.getByLabel("CH2 sense lo")).toHaveCount(0);
  expect(calls.filter(a => a.type === "meter" || a.type === "addMeter").at(-1)?.channels).toHaveLength(1);
});

test("capacitance shows SI units, holds locally and releases the active test", async ({ page }, info) =>
{
  const { button, panel, reading, calls, connect } = await open(page);
  await button("CAP").click();
  await expect(reading()).toHaveText("Open");
  await panel(1).getByLabel("HI", { exact: true }).selectOption({ label: "C1 · 1" });
  await expect(reading()).toHaveText("47 nF");
  await panel(1).screenshot({path: info.outputPath("capacitance.png")});
  await button("Hold").click();
  await expect(button("DCV")).toBeDisabled();
  await button("+ Meter").click();
  await button("Ω", 2).click();
  await connect(2);
  await expect(reading(2)).toHaveText("3 kΩ");
  await page.getByRole("tab", { name: "Multimeter 1" }).click();
  await expect(reading()).toHaveText("47 nF");
  await page.getByRole("tab", { name: "Multimeter 2" }).click();
  await button("Close multimeter 2", 2).click();
  await button("Hold").click();
  await button("DCV").click();
  await expect(reading()).toHaveText("750 mV");
  expect(calls.filter(a => a.type === "start").at(-1)?.mode.type).toBe("waveform");
});

test("reciprocal readouts use the same leads with Hold and SI prefixes", async ({ page }, info) =>
{
  const { button, panel, reading, connect, calls } = await open(page);
  await button("Hz").click();
  await expect(reading()).toHaveText("Open");
  await connect();
  await expect(reading()).toHaveText("2.5 kHz");
  await button("Hold").click();
  await expect(button("Period")).toBeDisabled();
  await panel(1).screenshot({ path: info.outputPath("frequency.png") });
  await button("Hold").click();
  await button("Period").click();
  await expect(reading()).toHaveText("400 µs");
  await panel(1).screenshot({ path: info.outputPath("period.png") });
  const commands = calls.filter(a => a.type === "meter" || a.type === "addMeter");
  expect(commands.at(-1)?.settings.mode).toBe("period");
  expect(commands.at(-1)?.channels).toEqual(commands.find(a =>
    a.settings.mode === "frequency" && a.channels.length)?.channels);
});

test("secondary mode uses the existing pair and DC filtering is local to each meter", async ({page},info) =>
{
  const { connect, button, panel, reading, calls } = await open(page);
  await connect();
  const first = panel(1);
  const secondary = first.getByLabel("Second display");
  await expect(secondary.locator("option")).toHaveText(["Off","DCV · raw","DCI","ACV","ACI"]);
  await secondary.selectOption("acVolts");
  await expect(first.getByLabel("Secondary reading")).toContainText("ACV · 353.553");
  await expect(reading()).toContainText("750 mV");
  await expect(first.getByRole("combobox", { name: "Math", exact: true }).locator('option[value="limits"]')).toHaveJSProperty("disabled", true);
  await button("AC filter").click();
  await expect(first.getByText(/Simulated DC filter/)).toBeVisible();
  await expect.poll(() => calls.some(action => action.type === "meter" && action.channels.length === 1 &&
    action.settings.acFilter && action.settings.secondary === "acVolts")).toBe(true);
  await expect(first.getByLabel("Secondary reading")).toContainText("ACV · 353.553");
  await first.screenshot({path: info.outputPath("filter.png")});
  await button("Hold").click();
  await expect(secondary).toBeDisabled();
  await button("Hold").click();
  await secondary.selectOption("dcVolts");
  await first.getByRole("combobox", { name: "Math", exact: true }).selectOption("relative");
  await button("Capture").click();
  await expect(first.getByLabel("Math reading")).toHaveText("REL 0 V");
  await expect(reading()).toHaveText("REL 0 V");
  await expect(first.getByLabel("Secondary reading")).toContainText("DCV · 750 mV");
  await first.screenshot({path: info.outputPath("secondary.png")});
  await secondary.selectOption("");
  await expect(first.getByLabel("Secondary reading")).toHaveCount(0);
  await expect(reading()).toContainText("750 mV");
  await button("+ Meter").click();
  await expect(button("AC filter",2)).toHaveAttribute("aria-pressed","false");
  await page.getByRole("tab", { name: "Multimeter 1" }).click();
  await button("DCI").click();
  await expect(secondary.locator("option")).toHaveText(["Off","DCV","DCI · raw","ACV","ACI"]);
  await secondary.selectOption("acVolts");
  await first.getByLabel("Series ammeter").selectOption("2");
  await expect(first.getByLabel("Secondary reading")).toContainText("ACV · 353.553");
  await expect.poll(() => calls.some(action => action.type === "meter" && action.channels.length === 2 &&
    action.channels[0].port.type === "current" && action.channels[1].port.type === "voltage" &&
    action.channels[1].number === 2)).toBe(true);
  await button("Hz").click();
  await expect(secondary.locator("option")).toHaveText(["Off","ACV","Hz · raw","Period"]);
  await button("Cont").click();
  await expect(secondary).toHaveCount(0);
});

test("trigger uses configured intervals, exact burst counts, cancel and rearm", async ({page},info) =>
{
  const { connect, button, panel, calls } = await open(page);
  await connect();
  const first = panel(1);
  await first.getByText("Trigger · Auto · slow · 400 ms").click();
  const interval = first.getByLabel("Interval (ms)");
  await first.getByLabel("Speed").selectOption("middle");
  await expect(interval).toHaveValue("50");
  await interval.fill("49");
  await interval.press("Enter");
  await expect(interval).toHaveValue("50");
  await first.getByLabel("Speed").selectOption("fast");
  await expect(interval).toHaveValue("8");
  await interval.fill("25");
  await interval.press("Enter");
  await first.getByLabel("Trigger mode").selectOption("single");
  const count = first.getByLabel("Readings", {exact:true});
  await count.fill("2001");
  await count.press("Enter");
  await expect(count).toHaveValue("1");
  await count.fill("3");
  await count.press("Enter");
  await button("Trigger").click();
  await expect(first.getByText("Complete · 3 of 3")).toBeVisible();
  await expect.poll(() => calls.some(action => action.type === "meter" &&
    action.settings.trigger?.count === 3 && action.settings.trigger.intervalMs === 25)).toBe(true);
  await first.screenshot({path: info.outputPath("burst.png")});
  await count.fill("2000");
  await count.press("Enter");
  await button("Trigger").click();
  await button("Cancel burst").click();
  await expect(button("Rearm")).toBeEnabled();
  await button("Rearm").click();
  await expect(button("Cancel burst")).toBeEnabled();
  await button("Cancel burst").click();
  await first.getByLabel("Trigger mode").selectOption("auto");
  await expect(first.getByText("Trigger · Auto · fast · 25 ms")).toBeVisible();
});

test("diode test is an isolated drive and releases it on Stop or disconnect", async ({page},info) =>
{
  const { button, panel, reading, calls } = await open(page);
  await button("Diode").click();
  await panel(1).getByLabel("HI", {exact:true}).selectOption({label:"D1 · A"});
  await panel(1).getByLabel("LO", {exact:true}).selectOption({label:"D1 · K"});
  await expect(reading()).toHaveText("654.8 mV");
  await expect(panel(1).getByText("Forward drop at 1 mA")).toBeVisible();
  await expect(panel(1).getByLabel("Input model")).toHaveCount(0);
  await panel(1).screenshot({path: info.outputPath("diode-test.png")});
  await button("Stop").click();
  await expect.poll(() => calls.at(-1)?.type).toBe("stop");
  await button("Run").click();
  await expect(reading()).toHaveText("654.8 mV");
  await panel(1).getByLabel("HI", {exact:true}).selectOption("");
  await expect(reading()).toHaveText("Open");
  await expect.poll(() => calls.some(action => action.type === "meter" && action.channels.length === 0)).toBe(true);
});
