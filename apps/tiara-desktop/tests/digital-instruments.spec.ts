import { expect, test, type Page } from "@playwright/test";
import { parallelEvents, type ParallelConfig } from "../src/instruments/parallelDecode";
import { bench } from "./fixtures/bench";
import { draftSymbols } from "../src/draftSymbols";
import type { Part } from "../src/types";
import type { Pattern, PatternSettings, Analyzer, LogicSettings, Transition } from "../src/instruments/digitalTypes";

const pattern: PatternSettings = {
  clockHz: 1e6, length: 4, repeats: 1,
  lanes: Array.from({ length: 16 }, (_, i) => ({ enabled: i < 2, kind: "data", bits: ["0101", "0011"][i] ?? "0000" })),
};
const analyzer: LogicSettings = {
  channels: Array.from({ length: 16 }, (_, i) => ({ enabled: true, label: "D" + i, group: 0, thresholdVolts: 1.4 })),
  secondsPerDiv: 1e-6, positionDiv: 0, trigger: { kind: "auto", source: 0, pattern: "----------------" },
  cursors: { enabled: false, timeDiv: [-1, 1] },
};

async function open(page: Page)
{
  let source: Pattern;
  let logic: Analyzer;
  const { calls, launch, saved } = await bench<"pattern" | "analyzer">(page, { pattern, analyzer }, (action, status) =>
  {
    expect(["digital", "waveform"]).toContain(status.mode?.type);
    status.editableInputs = [{ net: 1, name: "Input A", terminal: { type: "pin", value: { part: 1, name: "1" } } }];
    switch (action.type)
    {
      case "addPattern":
        source = { settings: action.settings as PatternSettings, running: false };
        status.devices.push({ instance: "1", channels: [], pattern: source });
        return "1";
      case "addAnalyzer":
        logic = { settings: action.settings as LogicSettings, mode: "stop", capture: null };
        status.devices.push({ instance: "2", analyzer: logic,
          channels: action.channels.map(c => ({ number: c.number, kind: c.port.type, frequencyHz: null, units: [] })) });
        return "2";
      case "update":
        status.devices.find(d => d.instance === action.instance)!.channels =
          action.channels.map(c => ({ number: c.number, kind: c.port.type, frequencyHz: null, units: [] }));
        break;
      case "pattern":
        if (typeof action.control === "object" && "settings" in action.control) { source.settings = action.control.settings as PatternSettings; }
        else if (typeof action.control === "object" && "trigger" in action.control)
        {
          if (!source.running) { throw new Error("Not armed"); }
          source.events = [...(source.events ?? []), action.control.trigger.seconds];
        }
        else { source.running = action.control === "run"; source.events = []; }
        break;
      case "analyzer":
        if (typeof action.control === "object" && "settings" in action.control)
        {
          const next = action.control.settings as LogicSettings;
          if (next.trigger.kind === "pattern" && /^-+$/.test(next.trigger.pattern)) { throw new Error("Missing pattern"); }
          const prior = { ...logic.settings, cursors: next.cursors };
          if (JSON.stringify(prior) !== JSON.stringify(next)) { logic.capture = null; }
          logic.settings = next;
        }
        else if (action.control === "reset") { logic.capture = null; logic.mode = "stop"; }
        else if (action.control === "run" || action.control === "single" || action.control === "stop") { logic.mode = action.control; }
        break;
      case "acquire":
      {
        const { clockHz, lanes } = source.settings;
        const period = 1e12 / clockHz;
        const bits = source.running ? lanes[0].bits : "Z";
        const levels: Record<string, Transition["level"]> = { "0": "low", "1": "high", X: "dontCare", Z: "highImpedance" };
        const transitions = Array.from({ length: 10 }, (_, i) => ({ atPs: i * period, level: levels[bits[i % bits.length]] }));
        const words = transitions.map(({ atPs }, i) => ({ atPs, bits: bits[i % bits.length] }));
        logic.capture = { startPs: 0, endPs: period * 10, triggerPs: period * 5,
          channels: Array.from({ length: 16 }, (_, i) => i === 0 ? transitions : []),
          buses: logic.settings.channels[0].group ? [{ group: logic.settings.channels[0].group, words }] : [] };
        if (logic.mode === "single") { logic.mode = "stop"; }
        break;
      }
      default: throw new Error("Unexpected action " + action.type);
    }
    return null;
  });
  const start = () => launch("DigitalSignalGenerator", "mnDSGVirtual");
  await start();
  const generator = page.getByRole("region", { name: "Simulated digital signal generator" });
  const output = generator.getByRole("combobox", { name: "D0 output" });
  await output.selectOption({ label: "Input A" });
  return { calls, launch, saved, generator, start };
}

test("edit four-state patterns and restore settings without outputs", async ({ page }) =>
{
  const { generator, saved, start } = await open(page);
  const data = generator.getByRole("textbox", { name: "Lane data" });
  await data.fill("QXYZ");
  await expect(generator.getByRole("alert")).toBeVisible();
  await data.fill("01xz");
  await data.press("Enter");
  await expect.poll(() => saved.get("pattern")?.settings).toMatchObject({ lanes: expect.arrayContaining([expect.objectContaining({ bits: "01XZ" })]) });
  await generator.getByLabel("Length").fill("8");
  await generator.getByLabel("Length").press("Enter");
  await expect(data).toHaveValue("01XZ0000");
  await generator.getByLabel("Repeats").fill("0");
  await generator.getByLabel("Repeats").press("Tab");
  await generator.getByRole("button", { name: "Run", exact: true }).press("Space");
  await expect(generator).toContainText("live");
  await generator.getByRole("button", { name: "Stop" }).click();
  await expect(generator).toContainText("stopped");
  await generator.getByRole("button", { name: "Close digital signal generator" }).click();
  await start();
  await expect(data).toHaveValue("01XZ0000");
  await expect(generator.getByRole("button", { name: "Run", exact: true })).toBeDisabled();
});

test("pod controls link voltage banks only on waveform inputs and enforce RS232 polarity", async ({ page }) =>
{
  const { generator, saved, calls } = await open(page);
  const pod = () => (saved.get("pattern")?.settings as PatternSettings | undefined)?.pod;
  const entry = async (label: string, value: string) =>
  {
    const input = generator.getByLabel(label, { exact: true });
    await input.fill(value);
    await input.press("Enter");
  };
  const bank = generator.getByLabel("Pod bank");
  const path = generator.getByLabel("Output path");
  const digital = generator.getByLabel("Digital level");
  const output = generator.getByLabel("D0 output");
  const run = generator.getByRole("button", { name: "Run", exact: true });
  await expect(bank).toBeDisabled();
  await path.selectOption("voltage");
  await expect(bank).toBeEnabled();
  await expect(output).toHaveValue("");
  await output.selectOption({ label: "R1 · 1" });
  await expect.poll(() => calls.some(a => a.type === "update" && a.channels[0]?.port.type === "voltage" &&
    a.channels[0].port.leads[1].type === "ground")).toBe(true);
  await digital.selectOption("2.5");
  await expect.poll(pod).toMatchObject({ digitalV: 2.5, analogV: 2.5 });
  await digital.selectOption("user");
  await entry("Digital high (V)", "4.2");
  await expect.poll(pod).toMatchObject({ digitalV: 4.2, analogV: 4.2 });
  await entry("Analog high (V)", "4.8");
  await expect.poll(pod).toMatchObject({ digitalV: 4.8 * 3 / 8, analogV: 4.8 });
  await digital.selectOption("off");
  await expect(run).toBeDisabled();
  await bank.selectOption("analog");
  await expect(run).toBeEnabled();
  await generator.getByLabel("Output mode").selectOption("rs232");
  await expect(bank).toBeDisabled();
  await expect(digital).toBeDisabled();
  await expect(generator).toContainText("Idle and 1 are negative");
  await entry("RS232 magnitude (V)", "4.5");
  await expect.poll(pod).toMatchObject({ rs232V: 4.5 });
  await generator.getByLabel("Analog output").uncheck();
  await expect(run).toBeDisabled();
  await path.selectOption("digital");
  await expect(bank).toBeDisabled();
  await expect(output.locator("option:checked")).toHaveText("Input A");
  await expect(run).toBeEnabled();
});

test("pattern memory retains addressed hex words and protocol controls independently of raw lanes", async ({ page }) =>
{
  const { generator, saved } = await open(page);
  const settings = () => saved.get("pattern")?.settings;
  const field = (name: string) => generator.getByRole("combobox", { name, exact: true });
  const select = field("Output mode");
  await field("Pattern").selectOption("prbs32");
  await expect.poll(settings).toMatchObject({ lanes: expect.arrayContaining([expect.objectContaining({ kind: "prbs32" })]) });
  const enter = async (label: string, value: string) =>
  {
    const field = generator.getByLabel(label, { exact: true });
    await field.fill(value);
    await field.press("Enter");
  };
  await select.selectOption("rs232");
  await enter("Word address", "131071");
  await enter("Data at 3FFFE", "abcd");
  await enter("Output bytes", "1");
  await enter("Byte offset", "262143");
  await enter("Data bits", "7");
  await field("Check bit").selectOption("odd");
  await field("Stop bits").selectOption("3");
  await expect.poll(settings).toMatchObject({
    protocol: { kind:"rs232", dataBits:7, parity:"odd", stopHalves:3 },
    memory: { words: { 131071:0xabcd }, count:1, offset:262143 },
  });
  await enter("Byte offset", "1");
  await enter("Output bytes", "5");
  await select.selectOption("spi");
  await enter("Bytes per frame", "3");
  await expect(field("CS lane").locator('option[value="0"]')).toHaveJSProperty("disabled", true);
  await generator.getByLabel("CPHA 1").check();
  await generator.getByLabel("Active-high CS").check();
  await expect.poll(settings).toMatchObject({ protocol: { kind:"spi", frameBytes:3, cpha:true, csHigh:true } });
  await select.selectOption("i2c");
  await expect(field("Operation")).toBeDisabled();
  await generator.getByLabel("Send address").check();
  await enter("7-bit address", "75");
  await field("Operation").selectOption("read");
  await expect.poll(settings).toMatchObject({ protocol: { kind:"i2c", read:true, address:75 } });
  await expect(generator).toContainText("No slave response");
  await select.selectOption("parallel");
  await field("Clock output").selectOption("1");
  await expect(field("C1 output")).toBeVisible();
  await field("Phase").selectOption("270");
  await field("Mask lane").selectOption("3");
  await generator.getByLabel("Tri-state D0").check();
  await expect.poll(settings).toMatchObject({ protocol: { kind:"parallel", clock:1,phase:270,mask:3,triState:1 } });
  await select.selectOption("lanes");
  await expect(field("Pattern")).toHaveValue("prbs32");
});

test("burst arm gates simulated events and leaves auto timing controls out of burst mode", async ({ page }) =>
{
  const { generator, calls } = await open(page);
  await generator.getByRole("combobox", { name:"Trigger", exact:true }).selectOption("burst");
  await expect(generator.getByLabel("Repeats")).toHaveCount(0);
  await expect(generator.getByLabel("Interval (s)")).toHaveCount(0);
  await generator.getByLabel("Trigger source").selectOption("external");
  const fire = generator.getByRole("button", { name: "External edge" });
  await expect(fire).toBeDisabled();
  await generator.getByRole("button", { name: "Arm" }).click();
  await generator.getByLabel("Event time (s)").fill("0.000002");
  await fire.click();
  await expect(generator).toContainText("1 event.");
  expect(calls).toContainEqual(expect.objectContaining({ type:"pattern", control:{ trigger:{ source:"external",seconds:2e-6 } } }));
  await generator.getByRole("button", { name:"Stop" }).click();
  await expect(fire).toBeDisabled();
  await expect(generator).toContainText("0 events");
});

test("two placed generators keep separate schedules and pin wiring while logging", async ({ page }) =>
{
  const parts: Part[] = [1, 2].map(id => ({
    id, kind: "PatternGenerator", label: "PAT" + id, value: "", at: { x: 16 * id, y: 13 },
    rotation: "None", mirrored: false, hidden: false, locked: false,
    pins: draftSymbols.PatternGenerator.pins.map(({ name, x, y }) => ({ name, offset: { x, y } })),
  }));
  const devices = new Map<string, Pattern>();
  const { calls } = await bench(page, { pattern }, (action, status) =>
  {
    if (action.type === "addPattern" && "lanes" in action.settings)
    {
      const instance = String(devices.size + 1);
      const panel: Pattern = { settings: action.settings, running: false, events: [] };
      devices.set(instance, panel);
      status.devices.push({ instance, pattern: panel,
        channels: action.channels.map(c => ({ number: c.number, kind: c.port.type, frequencyHz: null, units: [] })) });
      return instance;
    }
    if (action.type === "pattern")
    {
      const panel = devices.get(action.instance)!;
      if (typeof action.control === "object")
      {
        if ("settings" in action.control && "lanes" in action.control.settings) { panel.settings = action.control.settings; }
        else if ("trigger" in action.control) { panel.events!.push(action.control.trigger.seconds); }
        else { throw new Error("Unexpected pattern control"); }
      }
      else { panel.running = action.control === "run"; }
      return null;
    }
    throw new Error("Unexpected action " + action.type);
  }, { parts, selected: [1], instrumentTerminals: { 1: [true, false], 2: [false, true] } });
  for (const id of [1, 2])
  {
    if (id === 2) { await page.locator('[data-part-id="2"] .part-hit').click(); }
    await page.getByRole("button", { name: "Open PAT" + id + " · Digital signal generator" }).click();
    const panel = page.getByRole("region", { name: "PAT" + id + " · Simulated digital signal generator" });
    if (id === 2)
    {
      await panel.getByRole("combobox", { name: "Trigger", exact: true }).selectOption("burst");
      await panel.getByLabel("Trigger source").selectOption("manual");
    }
    await panel.getByRole("button", { name: id === 1 ? "Run" : "Arm", exact: true }).click();
    if (id === 2) { await panel.getByRole("button", { name: "Trigger once" }).click(); }
    await panel.getByRole("button", { name: "Log data" }).click();
    await expect(panel.locator(".vi-record span")).not.toHaveText("0");
    await panel.getByRole("button", { name: "Close digital signal generator" }).click();
    await expect(panel).toHaveCount(0);
  }
  expect(calls.flatMap(action => action.type === "addPattern" ? [action.channels] : [])).toMatchObject([
    [{ number: 1, port: { terminal: { value: { part: 1, name: "D0" } } } }],
    [{ number: 2, port: { terminal: { value: { part: 2, name: "D1" } } } }],
  ]);
  expect(calls.some(action => action.type === "remove")).toBe(false);
  expect(devices.get("1")).toMatchObject({ running: true, events: [] });
  expect(devices.get("1")?.settings.schedule?.kind ?? "auto").toBe("auto");
  expect(devices.get("2")).toMatchObject({ running: true, events: [0], settings: { schedule: { kind: "burst", source: "manual" } } });
});

test("logic captures keep X and Z distinct and show the bus word at both cursors", async ({ page }, testInfo) =>
{
  await page.setViewportSize({ width: 1366, height: 768 });
  const { generator, launch, saved, calls } = await open(page);
  const data = generator.getByRole("textbox", { name: "Lane data" });
  await data.fill("01XZ");
  await data.press("Enter");
  await generator.getByRole("button", { name: "Run", exact: true }).click();
  await launch("LogicAnalyzer", "mnLAVirtual");
  const panel = page.getByRole("region", { name: "Simulated logic analyzer" });
  await panel.getByLabel("D0 probe").selectOption({ label: "R1 · 1" });
  await panel.getByLabel("Group").selectOption("1");
  await panel.getByRole("button", { name: "Run", exact: true }).press("Space");
  await expect(panel.locator(".logic-bus")).toHaveText("Bus 1 · 1");
  await panel.getByRole("button", { name: "Cursors" }).click();
  await expect(panel.locator(".logic-bus")).toHaveText("Bus 1 · 0 / X");
  const b = panel.getByRole("slider", { name: "Cursor B" });
  for (let n = 0; n < 6; n++) { await b.press("ArrowRight"); }
  await expect(panel.locator(".logic-bus")).toHaveText("Bus 1 · 0 / Z");
  await panel.getByRole("button", { name: "Single" }).click();
  await expect(panel).toContainText("stopped");
  const acquisitions = () => calls.filter(a => a.type === "acquire").length;
  const stopped = acquisitions();
  await b.press("ArrowLeft");
  await b.press("ArrowLeft");
  await expect(panel.locator(".logic-bus")).toHaveText("Bus 1 · 0 / X");
  expect(acquisitions()).toBe(stopped);
  await page.screenshot({ path: testInfo.outputPath("logic.png") });
  await panel.getByRole("combobox", { name: "Trigger" }).selectOption("pattern");
  const pattern = panel.getByRole("textbox", { name: /D0 to D15/ });
  await expect(pattern).toHaveValue("1---------------");
  await pattern.fill("----------------");
  await expect(panel.getByRole("alert")).toContainText("at least one lane");
  await pattern.fill("X---------------");
  await pattern.press("Enter");
  await expect.poll(() => saved.get("analyzer")?.settings).toMatchObject({ trigger: { pattern: "X---------------" } });
  await page.setViewportSize({ width: 360, height: 640 });
  await expect(panel).toBeVisible();
  expect(await panel.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
  await panel.getByRole("button", { name: "Clear" }).click();
  await expect(panel.locator(".logic-bus")).toHaveCount(0);
});

test("voltage mode connects referenced probes and applies presets only to the selected bank", async ({ page }) =>
{
  const { generator, launch, saved, calls } = await open(page);
  await generator.getByRole("button", { name: "Close digital signal generator" }).click();
  await launch("LogicAnalyzer", "mnLAVirtual");
  const panel = page.getByRole("region", { name: "Simulated logic analyzer" });
  await expect(panel.getByText("Thresholds do not apply to digital events.")).toBeVisible();
  await panel.getByLabel("D0 probe").selectOption({ label: "R1 · 1" });
  await panel.getByLabel("Input signals").selectOption("voltage");
  const settings = () => saved.get("analyzer")?.settings as LogicSettings | undefined;
  await expect.poll(() => calls.some(a => a.type === "addAnalyzer" && a.channels[0]?.port.type === "voltage" &&
    a.channels[0].port.leads[1].type === "ground")).toBe(true);
  await panel.getByRole("button", { name: "CMOS 1.65 V" }).click();
  await expect.poll(() => settings()?.channels.map(c => c.thresholdVolts)).toEqual(
    Array.from({ length: 16 }, (_, i) => i < 8 ? 1.65 : 1.4));
  await panel.getByRole("slider", { name: "Threshold" }).press("ArrowUp");
  await expect.poll(() => settings()?.channels[0].thresholdVolts).toBeCloseTo(1.75);
  await expect.poll(() => settings()?.channels[1].thresholdVolts).toBe(1.65);
  await panel.getByRole("combobox", { name: "Lane", exact: true }).selectOption("8");
  await panel.getByRole("button", { name: "CMOS 1.65 V" }).click();
  await expect.poll(() => settings()?.channels[15].thresholdVolts).toBe(1.65);
  await panel.getByRole("button", { name: "TTL 1.4 V" }).click();
  await expect.poll(() => settings()?.channels[15].thresholdVolts).toBe(1.4);
  expect(settings()?.channels[0].thresholdVolts).toBeCloseTo(1.75);
  await panel.getByRole("button", { name: "Single", exact: true }).click();
  await expect(panel.locator(".timing-traces svg")).toHaveCount(1);
});

test("groups intersect banks without moving labels or probes", async ({ page }) =>
{
  const { launch, saved } = await open(page);
  await launch("LogicAnalyzer", "mnLAVirtual");
  const panel = page.getByRole("region", { name: "Simulated logic analyzer" });
  const button = (name: string) => panel.getByRole("button", { name, exact: true });
  const lanes = panel.locator(".timing-traces button");
  const selection = panel.getByLabel("Lane selection");
  await selection.selectOption("1");
  await expect(button("Hide")).toBeDisabled();
  await panel.getByLabel("D0 probe").selectOption({ label: "R1 · 1" });
  await panel.getByRole("combobox", { name: "Group", exact: true }).selectOption("1");
  await panel.getByLabel("Label", { exact: true }).fill("CLK");
  await panel.getByLabel("Label", { exact: true }).press("Enter");
  await panel.getByRole("combobox", { name: "Lane", exact: true }).selectOption("9");
  await panel.getByRole("combobox", { name: "Group", exact: true }).selectOption("1");
  await button("Hide").click();
  await expect(lanes).toHaveCount(14);
  await selection.selectOption("lower");
  await button("Show").click();
  await expect(lanes).toHaveCount(15);
  await selection.selectOption("all");
  await button("Hide").click();
  await expect(lanes).toHaveCount(0);
  await selection.selectOption("1");
  await button("Show").click();
  await expect(lanes).toHaveCount(2);
  await button("Ungroup").click();
  await expect(button("Show")).toBeDisabled();
  await expect(lanes.first()).toContainText("CLK");
  await lanes.first().click();
  await expect(panel.getByLabel("D0 probe").locator("option:checked")).toHaveText("R1 · 1");
  await expect.poll(() => (saved.get("analyzer")?.settings as LogicSettings)?.channels[9].group).toBe(0);
});

test("timing controls preserve clock and data identities and use picosecond limits", async ({ page }) =>
{
  const { launch, saved } = await open(page);
  await launch("LogicAnalyzer", "mnLAVirtual");
  const panel = page.getByRole("region", { name: "Simulated logic analyzer" });
  const select = (name: string) => panel.getByRole("combobox", { name, exact: true });
  const trigger = () => (saved.get("analyzer")?.settings as LogicSettings)?.trigger;
  await select("Trigger").selectOption("delay");
  await select("Source B").selectOption("12");
  await select("Edge B").selectOption("falling");
  await select("Condition").selectOption("inside");
  await expect.poll(trigger).toMatchObject({ kind: "delay", timing: { second: 12, secondFalling: true,
    comparison: "inside", lowerPs: 100000, upperPs: 500000 } });
  await select("Trigger").selectOption("setupHold");
  await expect(select("Data")).toHaveValue("12");
  await expect(select("Clock")).toHaveValue("0");
  await select("Trigger").selectOption("nthEdge");
  await panel.getByLabel("Edge count").fill("5");
  await panel.getByLabel("Edge count").press("Enter");
  await expect.poll(trigger).toMatchObject({ kind: "nthEdge", timing: { count: 5 } });
  await select("Trigger").selectOption("duration");
  await expect(panel.getByRole("textbox", { name: /D0 to D15/ })).toHaveValue("1---------------");
});

test("parallel decoder samples simultaneous edges and retains unknown bits", () =>
{
  const trace = (levels: string) => [...levels].map((c, i) => ({ atPs: i * 10,
    level: (["low", "high", "highImpedance", "dontCare"] as const)["01ZX".indexOf(c)] }));
  const capture = { startPs: 0, endPs: 50, triggerPs: null, buses: [],
    channels: [trace("0110X0"), trace("1010Z1"), trace("010010")] };
  const config: ParallelConfig = { clock: 2, falling: false, inverted: false, msbFirst: false, radix: 16, lanes: [0, 1] };
  expect(parallelEvents(capture, config)).toEqual([
    { atPs: 10, bits: "01", value: "1" }, { atPs: 40, bits: "ZX", value: "ZX" },
  ]);
  expect(parallelEvents(capture, { ...config, msbFirst: true }).map(e => e.value)).toEqual(["2", "XZ"]);
  expect(parallelEvents(capture, { ...config, lanes: [1, 0], inverted: true }).map(e => e.value)).toEqual(["1", "XZ"]);
  expect(parallelEvents(capture, { ...config, falling: true }).map(e => e.value)).toEqual(["3", "2"]);
  expect(parallelEvents(capture, { ...config, clock: null, radix: 2 }).map(e => e.value))
    .toEqual(["10", "01", "11", "00", "ZX", "10"]);
});

test("decode a stopped record, locate a word and export its event table", async ({ page }) =>
{
  const { generator, launch, saved } = await open(page);
  await generator.getByRole("button", { name: "Run", exact: true }).click();
  await launch("LogicAnalyzer", "mnLAVirtual");
  const panel = page.getByRole("region", { name: "Simulated logic analyzer" });
  await panel.getByLabel("D0 probe").selectOption({ label: "R1 · 1" });
  await panel.getByRole("button", { name: "Single", exact: true }).click();
  await panel.getByText("Parallel decoder", { exact: false }).click();
  await panel.getByRole("combobox", { name: "Width", exact: true }).selectOption("1");
  const rows = panel.getByRole("table", { name: "Parallel events" }).locator("tbody tr");
  await expect(rows).toHaveCount(10);
  await rows.nth(3).getByRole("button").click();
  await expect.poll(() => (saved.get("analyzer")?.settings as LogicSettings)?.cursors).toMatchObject({
    enabled: true, timeDiv: [-2, 1],
  });
  const download = page.waitForEvent("download");
  await panel.getByRole("button", { name: "Export events" }).click();
  const file = await download;
  expect(file.suggestedFilename()).toBe("parallel.csv");
  const contents = await (await import("node:fs/promises")).readFile(await file.path(), "utf8");
  expect(contents.trim().split("\n")).toHaveLength(11);
  expect(contents).toContain("time_ps,bits,value_base_16");
});

async function fourStateCapture(page: Page)
{
  await page.setViewportSize({ width: 1440, height: 1100 });
  const { generator, launch, saved } = await open(page);
  const data = generator.getByRole("textbox", { name: "Lane data" });
  await data.fill("01XZ");
  await data.press("Enter");
  await generator.getByRole("button", { name: "Run", exact: true }).click();
  await launch("LogicAnalyzer", "mnLAVirtual");
  const panel = page.getByRole("region", { name: "Simulated logic analyzer" });
  await panel.getByLabel("D0 probe").selectOption({ label: "R1 · 1" });
  await panel.getByLabel("Group").selectOption("1");
  const single = panel.getByRole("button", { name: "Single", exact: true });
  await single.click();
  await expect(panel.locator(".logic-bus")).toHaveText("Bus 1 · 1");
  return { panel, data, single, saved };
}

test("all sixteen display rows can move and resize without rewiring a bus", async ({ page }) =>
{
  const { panel, saved } = await fourStateCapture(page);
  const lanes = panel.locator(".timing-traces button");
  await expect(lanes).toHaveCount(16);
  await panel.getByText("Trace layout", { exact: false }).click();
  await panel.getByText("Descending", { exact: true }).click();
  await expect(lanes.first()).toContainText("D15");
  await panel.getByText("Move up", { exact: true }).click();
  await expect(lanes.nth(14)).toContainText("D0");
  await panel.getByLabel("Trace height").selectOption("44");
  await expect(lanes.nth(14)).toHaveCSS("height", "44px");
  await expect(lanes.last()).toHaveCSS("height", "26px");
  for (const [i, level] of ["high", "low", "edge"].entries())
  {
    const color = "#f3a00" + i;
    await panel.locator(".logic-display").getByLabel(level, { exact: true }).fill(color);
    await expect(lanes.nth(14).locator("path").nth(i)).toHaveAttribute("stroke", color);
    await expect(lanes.nth(14).locator("path").nth(i)).toHaveAttribute("d", /M/);
  }
  await panel.getByText("Ascending", { exact: true }).click();
  await expect(lanes.first()).toContainText("D0");
  await expect(panel.locator(".logic-bus")).toHaveText("Bus 1 · 1");
  await expect.poll(() => (saved.get("analyzer")?.settings as LogicSettings)?.channels.map(c => c.group))
    .toEqual([1, ...Array(15).fill(0)]);
  await page.setViewportSize({ width: 490, height: 700 });
  expect(await panel.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
});

test("two aligned reference traces keep X and Z through label edits and rearming", async ({ page }) =>
{
  const { panel, data, single } = await fourStateCapture(page);
  await panel.getByText("Reference traces", { exact: false }).click();
  const first = panel.getByRole("group", { name: "Reference 1" });
  const second = panel.getByRole("group", { name: "Reference 2" });
  const lanes = panel.locator(".timing-traces button");
  const paths = lanes.first().locator("svg g");
  const snapshot = (i: number) => paths.nth(i).locator("path").evaluateAll(items => items.map(p => p.getAttribute("d")));
  const original = await snapshot(0);
  expect(original.slice(3).every(d => d?.includes("M"))).toBeTruthy();
  await first.getByText("Save D0").click();
  await second.getByText("Save D0").click();
  await expect(paths).toHaveCount(3);
  await panel.getByLabel("Signal preset").selectOption("CLK");
  await expect(lanes.first()).toContainText("CLK");
  await expect(first).toContainText("R1 · D0");
  await page.getByRole("tab", { name: "Digital generator", exact: true }).click();
  await data.fill("1111");
  await data.press("Enter");
  await page.getByRole("tab", { name: "Logic analyzer", exact: true }).click();
  await single.click();
  await expect(paths).toHaveCount(3);
  expect(await snapshot(0)).not.toEqual(original);
  expect(await snapshot(1)).toEqual(original);
  expect(await snapshot(2)).toEqual(original);
  await first.getByLabel("Shift (ns)").fill("1000");
  await first.getByLabel("Shift (ns)").press("Enter");
  expect((await snapshot(1))[1]).toMatch(/^M100 /);
  await first.getByLabel("Overlay on").selectOption("1");
  await expect(lanes.nth(1).locator("svg")).toHaveCount(1);
  await first.getByLabel("Show").uncheck();
  await expect(lanes.nth(1).locator("svg")).toHaveCount(0);
  await first.getByLabel("Show").check();
  await first.getByText("Remove").click();
  await expect(lanes.nth(1).locator("svg")).toHaveCount(0);
  expect(await snapshot(1)).toEqual(original);
  await lanes.nth(1).click();
  await expect(first.getByText("Save D1")).toBeDisabled();
  await second.getByText("Remove").click();
  await expect(paths).toHaveCount(1);
});
