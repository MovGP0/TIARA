import { expect, test } from "@playwright/test";
import { bench } from "./fixtures/bench";
import type { LimitStatus, Limits } from "../src/instruments/NetworkLimits";
import type { Network, NetworkSettings, NetworkTrace } from "../src/instruments/networkTypes";

const settings: NetworkSettings = {
  startHz: 1e5, stopHz: 5e7, points: 201, logarithmic: true, referenceOhms: 50,
  parameter: "s21", format: "magnitude", markersHz: [1e6, 1e7],
};

function filter(): NetworkTrace
{
  // S21 of a series 50 ohm resistor and 1 nF shunt with two matched ports.
  const points = Array.from({ length: settings.points }, (_, i) =>
  {
    const frequencyHz = settings.startHz * (settings.stopHz / settings.startHz) ** (i / (settings.points - 1));
    const x = 2 * Math.PI * frequencyHz * 1e-7;
    const magnitude = 2 / Math.hypot(3, x);
    return { frequencyHz, real: 6 / (9 + x*x), imaginary: -2*x / (9 + x*x), magnitude,
      db: 20 * Math.log10(magnitude), phaseDegrees: -Math.atan(x / 3) * 180 / Math.PI };
  });
  const nearest = (hz: number) => points.reduce((a, b) => Math.abs(a.frequencyHz - hz) < Math.abs(b.frequencyHz - hz) ? a : b);
  return { calibrated: false, markers: [nearest(1e6), nearest(1e7)], points };
}

// This fixture has two disjoint, horizontal limits. The Rust tests cover
// sloping bounds, undefined values, gaps and coincident samples.
function reply(config: Limits, trace: NetworkTrace | null): LimitStatus
{
  const result: LimitStatus = { config, checked: 0, status: config.enabled ? "pending" : "off", violations: [] };
  if (!config.enabled || !trace) { return result; }
  trace.points.forEach(({ frequencyHz, db }, index) =>
  {
    const row = config.segments.find(s => s.kind !== "off" && s.startHz <= frequencyHz && s.stopHz >= frequencyHz);
    if (!row || db === null) { return; }
    result.checked++;
    if (row.kind === "upper" ? db > row.start : db < row.start) { result.violations.push({ axis: "magnitude", index }); }
  });
  result.status = result.violations.length ? "fail" : "pass";
  return result;
}

test("network limits mark stop-band failures independently of lines and exit on plane displays", async ({ page }, info) =>
{
  const analyzer: Network = { settings, trace: null };
  const { launch, calls } = await bench<"network">(page, { network: settings }, (action, status) =>
  {
    switch (action.type)
    {
      case "addNetwork":
        status.devices.push({ instance: "1", channels: [], network: analyzer });
        return "1";
      case "update":
        status.devices[0].channels = action.channels.map(c => ({ number: c.number, kind: c.port.type, frequencyHz: null, units: [] }));
        break;
      case "acquire": analyzer.trace = filter(); break;
      case "network":
      {
        const c = action.control;
        if (typeof c !== "object") { throw new Error("Unexpected control"); }
        if ("settings" in c)
        {
          analyzer.settings = c.settings as NetworkSettings;
          if (analyzer.limits && ["polar", "smith"].includes(analyzer.settings.format))
          {
            analyzer.limits = reply({ ...analyzer.limits.config, enabled: false, visible: false }, analyzer.trace);
          }
        }
        else if ("networkLimits" in c) { analyzer.limits = reply(c.networkLimits, analyzer.trace); }
        break;
      }
      default: throw new Error(action.type);
    }
    return null;
  }, { parts: ["R", "C"].map((kind, i) => ({
    id: i + 1, hidden: false, locked: false, mirrored: false, rotation: "None", kind,
    label: kind + "1", value: i ? "1n" : "50", at: { x: 8 + i * 12, y: 12 },
    pins: [{ name: "1", offset: { x: 0, y: -2 } }, { name: "2", offset: { x: 0, y: 2 } }],
  })) });
  await launch("NetworkAnalyzer", "Virtual1");
  const panel = page.getByRole("region", { name: "Simulated Network analyzer" });
  const button = (name: string) => panel.getByRole("button", { name, exact: true });
  const line = panel.getByLabel("Show lines");
  const enabled = panel.getByLabel("Limit test", { exact: true });
  const display = panel.getByLabel("Display");
  await panel.getByLabel("CH1 port 1").selectOption({ label: "R1 · 1" });
  await panel.getByLabel("CH2 port 2").selectOption({ label: "C1 · 1" });
  await button("Sweep").click();
  await button("Limits").click();
  await expect(enabled).toBeDisabled();
  await button("Add limit").click();
  const first = panel.getByRole("group", { name: "Limit 1" });
  await first.getByLabel("Stop Hz").fill("0");
  await expect(button("Apply limits")).toBeDisabled();
  await first.getByLabel("Stop Hz").fill("2M");
  await first.getByLabel("Bound").selectOption("lower");
  await first.getByLabel("Start dB").fill("-5");
  await first.getByLabel("Stop dB").fill("-5");
  await button("Add limit").click();
  const second = panel.getByRole("group", { name: "Limit 2" });
  await second.getByLabel("Start Hz").fill("10M");
  await second.getByLabel("Start dB").fill("-12");
  await second.getByLabel("Stop dB").fill("-12");
  await button("Apply limits").click();
  await line.click();
  await expect(line).toBeChecked();
  await expect(panel.locator("[data-limit]")).toHaveCount(2);
  await expect(panel.locator("[data-limit-fail]")).toHaveCount(0);
  await enabled.click();
  await expect(enabled).toBeChecked();
  await expect(panel).toContainText("Limit test · FAIL");
  const failed = panel.locator("[data-limit-fail]");
  await expect(failed.first()).toHaveAttribute("aria-label", /Magnitude failed at .*MHz/);
  await expect(failed).toHaveCount(5);
  await expect(panel).toContainText("5 failed · 149 checked");
  await page.mouse.move(10, 10);
  await panel.screenshot({ path: info.outputPath("network-limits.png") });
  await line.click();
  await expect(line).not.toBeChecked();
  await expect(panel.locator("[data-limit]")).toHaveCount(0);
  await expect(failed).toHaveCount(5);
  await second.getByLabel("Start dB").fill("-10");
  await second.getByLabel("Stop dB").fill("-10");
  await button("Apply limits").click();
  await expect(panel).toContainText("Limit test · PASS");
  await expect(failed).toHaveCount(0);
  for (const plane of ["smith", "polar"])
  {
    if (!await enabled.isChecked()) { await enabled.click(); }
    await expect(enabled).toBeChecked();
    await line.click();
    await expect(line).toBeChecked();
    await display.selectOption(plane);
    await expect(panel).toContainText("Limit testing is off");
    await expect(panel.locator(".network-limit-status")).toHaveCount(0);
    await display.selectOption("magnitude");
    await expect(enabled).not.toBeChecked();
    await expect(line).not.toBeChecked();
    await expect(second.getByLabel("Start dB")).toHaveValue("-10");
  }
  expect(calls.filter(action => action.type === "acquire")).toHaveLength(1);
});
