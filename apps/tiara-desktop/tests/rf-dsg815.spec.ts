import { expect, test, type Page } from "@playwright/test";
import { bench } from "./fixtures/bench";
import { draftSymbols } from "../src/draftSymbols";
import type { Part } from "../src/types";
import type { RFSettings, RFSource } from "../src/instruments/rfTypes";
import { readRFList } from "../src/instruments/rfList";

const rf: RFSettings = {
  frequencyHz: 1e6, levelDbm: -10, modulation: "am", modulationEnabled: false, modulationHz: 10000,
  depthPercent: 50, deviationHz: 5000, phaseDegrees: 90, sweep: false, stopHz: 2e6, sweepSeconds: 0.01,
  pulse: { external: false, periodSeconds: 100e-6, widthSeconds: 50e-6, output: false, inverse: false, trigger: "auto", delaySeconds: 10e-9 },
  program: null, analog: { waveform: "sine", external: null },
};

async function placed(page: Page)
{
  await page.setViewportSize({ width: 1440, height: 1280 });
  const parts: Part[] = [1, 2].map(id => ({
    id, kind: "RFGenerator", label: "RF" + id, value: "", at: { x: 16 * id, y: 13 },
    rotation: "None", mirrored: false, hidden: false, locked: false,
    pins: draftSymbols.RFGenerator.pins.map(({ name, x, y }) => ({ name, offset: { x, y } })),
  }));
  const devices = new Map<string, RFSource>();
  const { calls } = await bench(page, { rf }, (action, status) =>
  {
    if (action.type === "addRf")
    {
      const instance = String(devices.size + 1);
      const source: RFSource = { settings: action.settings as RFSettings, enabled: false, frequencyHz: rf.frequencyHz,
        pulse: { triggerIn: false, pulseIn: false, gate: false, output: null } };
      devices.set(instance, source);
      status.devices.push({ instance, rf: source,
        channels: action.channels.map(c => ({ number: c.number, kind: c.port.type, frequencyHz: null, units: [] })) });
      return instance;
    }
    if (action.type !== "rf") { throw new Error("Unexpected action " + action.type); }
    const source = devices.get(action.instance)!;
    const pulse = source.pulse!;
    const control = action.control;
    if (typeof control === "object")
    {
      if ("settings" in control)
      {
        const next = control.settings as RFSettings;
        if (next.pulse?.trigger !== source.settings.pulse?.trigger || next.pulse?.external !== source.settings.pulse?.external)
        { pulse.triggerIn = false; pulse.pulseIn = false; }
        source.settings = next;
      }
      else if ("output" in control) { source.enabled = control.output; }
      else if ("event" in control && typeof control.event === "object") { Object.assign(pulse, control.event); }
    }
    const s = source.settings;
    const p = s.pulse!;
    pulse.gate = s.modulationEnabled && s.modulation === "pulse" && (p.external ? pulse.pulseIn :
      p.trigger === "auto" || (p.trigger === "gate" && pulse.triggerIn !== p.inverse));
    pulse.output = p.output && !p.external ? pulse.gate : null;
    const plan = s.sweep ? s.program : null;
    const rows = plan?.sequence.type === "list" ? plan.sequence.rows : null;
    source.point = plan ? 1 : null;
    source.frequencyHz = rows?.[0].frequencyHz ?? s.frequencyHz;
    source.levelDbm = rows?.[0].levelDbm ?? s.levelDbm;
    return null;
  }, { parts, selected: [1], instrumentTerminals: { 1: [true, true], 2: [true, true] } });
  const open = async (id: number) =>
  {
    if (id !== 1) { await page.locator('[data-part-id="' + id + '"] .part-hit').click(); }
    await page.getByRole("button", { name: "Open RF" + id + " · RF signal generator" }).click();
    const panel = page.getByRole("region", { name: "RF" + id + " · Simulated RF signal generator", exact: true });
    const button = (name: string) => panel.getByRole("button", { name, exact: true });
    const select = (name: string) => panel.getByRole("combobox", { name, exact: true });
    const dial = async (name: string, value: string) =>
    {
      const input = panel.getByRole("textbox", { name, exact: true });
      await input.fill(value);
      await input.press("Enter");
    };
    await expect(button("RF output")).toBeEnabled();
    return { panel, button, select, dial };
  };
  return { calls, devices, open, ...await open(1) };
}

test("placed DSG815 loads a checked sweep list and switches the two axes independently", async ({ page }, testInfo) =>
{
  const { panel, button, select, dial, devices } = await placed(page);
  await button("Sweep").click();
  await select("Sweep type").selectOption("step");
  await select("Sweep manner").selectOption("level");
  await expect(select("Spacing")).toBeDisabled();
  await select("Sweep manner").selectOption("both");
  await select("Spacing").selectOption("log");
  await select("Shape").selectOption("triangle");
  await dial("Points", "5");
  await dial("Stop frequency", "16 MHz");
  await dial("Dwell time", "50 ms");
  await button("RF output").click();
  await expect(panel).toContainText("Point 1");
  await expect.poll(() => devices.get("1")?.settings).toMatchObject({ sweep: true, stopHz: 16e6,
    program: { manner: "both", triangle: true, sequence: { points: 5, dwellSeconds: 0.05, logarithmic: true } } });
  await panel.screenshot({ path: testInfo.outputPath("step.png") });
  await select("Direction").selectOption("down");
  await expect.poll(() => devices.get("1")?.settings.program?.down).toBe(true);
  await select("Direction").selectOption("forward");
  await select("Sweep type").selectOption("list");
  const file = (text: string) => panel.getByLabel("Load list").setInputFiles({ name: "scan.csv", mimeType: "text/csv", buffer: Buffer.from(text) });
  await file("2 MHz,-40,300 ms");
  await expect(panel.getByRole("alert")).toContainText("units");
  await file("SN,Freq,Level,Time\n1,2 MHz,-20 dBm,50 ms\n2,5 MHz,-10 dBm,100 ms\n3,1 GHz,0 dBm,300 ms");
  await expect(panel.getByRole("table", { name: "Sweep list" })).toContainText("300 ms");
  await expect(panel.locator("output")).toHaveText("2 MHz");
  await expect(panel).toContainText("-20 dBm");
  await panel.screenshot({ path: testInfo.outputPath("list.png") });
  await file("1.51 GHz,0 dBm,50 ms");
  await expect(panel.getByRole("alert")).toContainText("1.5 GHz");
  await expect(panel.getByRole("table")).toContainText("300 ms");
});

test("placed RF inputs disable internal controls and the other generator keeps separate pins and settings", async ({ page }, testInfo) =>
{
  const { calls, panel, open, button, select, devices, dial } = await placed(page);
  await button("Modulation").click();
  await select("Internal wave").selectOption("square");
  await dial("Modulation rate", "20 kHz");
  await button("RF output").click();
  await expect.poll(() => devices.get("1")?.settings.modulationHz).toBe(20000);
  await panel.screenshot({ path: testInfo.outputPath("internal.png") });
  await select("Modulation source").selectOption("external");
  await expect(select("Internal wave")).toBeDisabled();
  await expect(panel.getByRole("textbox", { name: "Modulation rate" })).toBeDisabled();
  await select("Coupling").selectOption("dc");
  await dial("Input bias", "100 mV");
  await expect.poll(() => devices.get("1")?.settings.analog?.external).toMatchObject({ coupling: "dc", offsetVolts: 0.1 });
  await panel.screenshot({ path: testInfo.outputPath("external.png") });
  await button("Log data").click();
  await button("Close RF signal generator").click();
  const second = await open(2);
  await second.button("PM").click();
  await expect.poll(() => devices.get("2")?.settings.modulation).toBe("pm");
  expect(devices.get("1")).toMatchObject({ enabled: true, settings: { modulation: "am" } });
  expect(calls.flatMap(action => action.type === "addRf" ? [action.channels] : [])).toMatchObject([1, 2].map(part =>
    [{ number: 1, port: { leads: [{ value: { part, name: "+" } }, { value: { part, name: "-" } }] } }]));
});

test("placed pulse controls switch between delayed, manual and external gating", async ({ page }, testInfo) =>
{
  const { calls, panel, button, select, devices, dial } = await placed(page);
  await button("PULSE").click();
  await dial("Width", "25 us");
  await button("Pulse out").click();
  await button("Modulation").click();
  await expect(panel).toContainText("25% duty");
  await expect(panel).toContainText("Pulse out high");
  await expect(panel).toContainText("RF off");
  await select("Trigger mode").selectOption("external");
  await dial("Trigger delay", "100 ns");
  await button("Trigger in").click();
  await expect.poll(() => devices.get("1")?.pulse?.triggerIn).toBe(true);
  await panel.screenshot({ path: testInfo.outputPath("pulse.png") });
  for (const kind of ["key", "bus"])
  {
    await select("Trigger mode").selectOption(kind);
    await button(kind === "key" ? "Key trigger" : "Bus trigger").click();
    await expect.poll(() => calls.some(action => action.type === "rf" && typeof action.control === "object"
      && "event" in action.control && action.control.event === kind)).toBe(true);
  }
  await select("Trigger mode").selectOption("gate");
  await button("Trigger in").click();
  await expect(panel).toContainText("Gate high");
  await select("Pulse source").selectOption("external");
  await expect(select("Trigger mode")).toBeDisabled();
  await expect(button("Pulse out")).toBeDisabled();
  await expect(panel.getByRole("textbox", { name: "Period" })).toBeDisabled();
  await button("Pulse in").click();
  await expect(panel).toContainText("Gate high");
  await panel.screenshot({ path: testInfo.outputPath("pulse-input.png") });
  await page.setViewportSize({ width: 360, height: 640 });
  expect(await panel.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
});

test("unit-bearing sweep imports reject invalid rows without guessing bare values", () =>
{
  expect(readRFList("9000 Hz −110dBm 20ms\n1.5GHz 20dBm 100s")).toEqual([
    { frequencyHz: 9000, levelDbm: -110, dwellSeconds: 0.02 }, { frequencyHz: 1.5e9, levelDbm: 20, dwellSeconds: 100 },
  ]);
  for (const row of ["", "8 kHz 0dBm 1s", "10kHz -111dBm 1s", "1MHz,0 dBm,1", "1MHz,-10dBm,19ms", "3,1 MHz,0dBm,300ms"])
  { expect(() => readRFList(row)).toThrow(); }
});
