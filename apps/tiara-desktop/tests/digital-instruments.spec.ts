import { expect, test, type Page } from "@playwright/test";
import { bench } from "./fixtures/bench";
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
    expect(status.mode?.type).toBe("digital");
    status.editableInputs = [{ net: 1, name: "Input A", terminal: { type: "pin", value: { part: 1, name: "1" } } }];
    switch (action.type)
    {
      case "addPattern":
        source = { settings: action.settings as PatternSettings, running: false };
        status.devices.push({ instance: "1", channels: [], pattern: source });
        return "1";
      case "addAnalyzer":
        logic = { settings: action.settings as LogicSettings, mode: "stop", capture: null };
        status.devices.push({ instance: "2", channels: [], analyzer: logic });
        return "2";
      case "update":
        status.devices.find(d => d.instance === action.instance)!.channels =
          action.channels.map(c => ({ number: c.number, kind: c.port.type, frequencyHz: null, units: [] }));
        break;
      case "pattern":
        if (typeof action.control === "object" && "settings" in action.control) { source.settings = action.control.settings as PatternSettings; }
        else { source.running = action.control === "run"; }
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
