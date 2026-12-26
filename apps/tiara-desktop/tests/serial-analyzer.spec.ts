import { expect, test, type Page } from "@playwright/test";
import { bench } from "./fixtures/bench";
import type { Analyzer, LogicSettings, Transition } from "../src/instruments/digitalTypes";
import { details, type SerialEvent } from "../src/instruments/serialTypes";

const analyzer: LogicSettings = {
  channels: Array.from({ length: 16 }, (_, i) => ({ enabled: true, label: "D" + i, group: 0, thresholdVolts: 1.4 })),
  secondsPerDiv: 2e-6, positionDiv: 0, trigger: { kind: "auto", source: 0, pattern: "----------------" },
  cursors: { enabled: false, timeDiv: [-1, 1] },
};
const rx: SerialEvent = {
  startPs: 1000000, endPs: 11500000, kind: "RX", id: null, value: 97, bytes: [], ack: null,
  checksum: null, cycle: null, error: null,
};

async function open(page: Page)
{
  let logic: Analyzer;
  const { launch, saved, calls } = await bench<"analyzer">(page, { analyzer }, (action, status) =>
  {
    switch (action.type)
    {
      case "addAnalyzer":
        logic = { settings: action.settings as LogicSettings, mode: "stop", capture: null };
        status.devices.push({ instance: "1", analyzer: logic, channels: [] });
        return "1";
      case "update":
        status.devices[0].channels = action.channels.map(c => ({ number: c.number, kind: c.port.type, frequencyHz: null, units: [] }));
        break;
      case "analyzer":
        if (typeof action.control === "object" && "settings" in action.control)
        {
          const next = action.control.settings as LogicSettings;
          if (JSON.stringify(next.serial) !== JSON.stringify(logic.settings.serial)) { logic.capture = null; }
          logic.settings = next;
        }
        else if (action.control === "single") { logic.mode = "single"; }
        break;
      case "acquire":
      {
        const transitions: Transition[] = [..."101000011011"].map((bit, i) =>
          ({ atPs: i * 1000000, level: bit === "1" ? "high" : "low" }));
        logic.capture = { startPs: 0, endPs: 20000000, triggerPs: rx.endPs, buses: [], events: [rx],
          channels: Array.from({ length: 16 }, (_, i) => i === 0 ? transitions : []) };
        logic.mode = "stop";
        break;
      }
      default: throw new Error("Unexpected action " + action.type);
    }
    return null;
  });
  await launch("LogicAnalyzer", "mnLAVirtual");
  const panel = page.getByRole("region", { name: "Simulated logic analyzer" });
  await panel.getByLabel("D0 probe").selectOption({ label: "R1 · 1" });
  await panel.getByText("Serial decoder", { exact: false }).click();
  const inputs = panel.locator("details").filter({ hasText: "Serial decoder" });
  const select = (name: string, value: string) => inputs.getByRole("combobox", { name, exact: true }).selectOption(value);
  async function set(name: string, value: number)
  {
    const field = inputs.getByRole("spinbutton", { name, exact: true });
    await field.fill(String(value));
    await field.press("Enter");
  }
  return { calls, panel, select, set, settings: () => saved.get("analyzer")?.settings };
}

test("arm on a received character, then inspect it without acquiring another trace", async ({ page }) =>
{
  const { panel, select, set, settings, calls } = await open(page);
  await select("Protocol", "uart");
  await select("Parity", "even");
  await set("Baud", 1000000);
  await select("Arm on", "rx");
  await set("Value (dec)", 97);
  await expect.poll(settings).toMatchObject({ serial: { bus: { protocol: "uart", baud: 1000000, rx: 0, tx: null, parity: "even" },
    on: "rx", value: 97 } });
  await expect(panel).toContainText("Serial trigger · RS232");
  await panel.getByRole("button", { name: "Single", exact: true }).click();
  const table = panel.getByRole("table", { name: "Serial events" });
  await expect(table).toContainText("0x61 · ‘a’");
  await table.getByRole("button", { name: String(rx.endPs) }).click();
  await expect.poll(settings).toMatchObject({ cursors: { enabled: true, timeDiv: [0.75, 1] } });
  expect(calls.filter(a => a.type === "acquire")).toHaveLength(1);
  await select("Arm on", "observe");
  await expect(panel.getByRole("combobox", { name: "Trigger", exact: true })).toBeVisible();
  await select("Protocol", "");
  await expect.poll(() => settings()?.serial).toBeUndefined();
});

test("configure each bus and persist only the applicable match controls", async ({ page }) =>
{
  const { panel, select, set, settings } = await open(page);
  await select("Protocol", "i2c");
  await select("SDA", "15");
  await select("Arm on", "address");
  await set("Value (dec)", 80);
  await expect(panel).toContainText("Connect and enable D15");
  await expect.poll(settings).toMatchObject({ serial: { bus: { clock: 0, data: 15 }, on: "address", value: 80 } });
  await select("Protocol", "spi");
  await select("Chip select", "");
  await select("MISO", "3");
  await select("Sampling edge", "true");
  await select("Arm on", "miso");
  await set("Timeout (ps)", 500000);
  await expect.poll(settings).toMatchObject({ serial: { bus: { select: null, miso: 3, falling: true, timeoutPs: 500000 }, on: "miso" } });
  await select("Protocol", "can");
  await set("Sample (%)", 80);
  await select("Arm on", "identifier");
  await expect.poll(settings).toMatchObject({ serial: { bus: { samplePercent: 80 }, on: "identifier" } });
  await select("Protocol", "lin");
  await select("Checksum", "false");
  await select("Arm on", "sync");
  await expect.poll(settings).toMatchObject({ serial: { bus: { enhanced: false }, on: "sync" } });
  await select("Protocol", "flexRay");
  await select("Channel", "true");
  await select("Rate", "5000000");
  await select("Arm on", "symbol");
  await expect.poll(settings).toMatchObject({ serial: { bus: { channelB: true, baud: 5000000 }, on: "symbol" } });
  await select("Protocol", "i2s");
  await select("Alignment", "right");
  await select("Arm on", "left");
  await select("Compare", "less");
  await set("Value (dec)", -32768);
  await expect.poll(settings).toMatchObject({ serial: { bus: { alignment: "right" }, on: "left", compare: "less", value: -32768 } });
  await page.setViewportSize({ width: 360, height: 640 });
  expect(await panel.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
});

test("show bus fields, sign and acknowledgements", () =>
{
  expect(details({ ...rx, kind: "Read", value: null, id: 80, ack: false })).toBe("ID 0x50 · NACK");
  expect(details({ ...rx, kind: "LIN", value: null, id: 18, bytes: [0, 255], checksum: 22 })).toBe("ID 0x12 · 00 FF · Checksum 0x16");
  expect(details({ ...rx, kind: "Left", value: -32768 })).toBe("-32768");
});
