import { expect, test } from "@playwright/test";
import { restoreOutput } from "../src/instruments/powerTypes";
import { legacy, placedLoad, reading, testSample } from "./fixtures/load";

test("placed DL3021 ranges, CC slew and Von lockout", async ({ page }, info) =>
{
  const { host, panel, button, field, menu, check, edit, input, capture } = await placedLoad(page, info);
  const range = menu("Range");
  await expect(range).toHaveValue("auto");
  await range.selectOption("low");
  await edit("Current", "4.01 A");
  await expect(field("Current")).toHaveAttribute("aria-invalid", "true");
  await edit("Current", "4 A");
  await check("Static slew").click();
  await edit("Static slew rate", "2 kA/s");
  await input(true);
  await expect(range).toBeDisabled();
  await expect(menu("Source test")).toBeDisabled();
  await expect(field("Start voltage (Von)")).toBeDisabled();
  expect(host.settings).toMatchObject({ range: "low", amperes: 4, staticSlew: 2000 });
  await edit("Static slew rate", "10 kA/s");
  await expect.poll(() => host.settings.staticSlew).toBe(10000);
  await capture("range");
  await input(false);
  await edit("Start voltage (Von)", "6 V");
  await check("Von latch").click();
  await input(true);
  await expect(panel).toContainText("Input armed");
  await expect(check("Von latch")).toBeDisabled();
  expect(host.settings).toMatchObject({ vonVolts: 6, vonLatch: true });
  await capture("von");
  host.readings = [reading("cc", 6.5, 4)];
  await expect(panel.locator(".power-monitor")).toContainText("CC6.5 V4 A");
  host.readings = [reading("cc", 5, 4)];
  await expect(panel.locator(".power-monitor")).toContainText("CC5 V4 A");
  await input(false);
  await check("Von latch").click();
  await input(true);
  await expect(panel).toContainText("Input armed");
  await input(false);
  await button("CV").click();
  await edit("Voltage", "15 V");
  await expect(field("Voltage")).toHaveValue("15 V");
  await range.selectOption("high");
  await edit("Voltage", "150 V");
  await button("CR").click();
  await edit("Resistance", "1 Ω");
  await expect(field("Resistance")).toHaveAttribute("aria-invalid", "true");
  await edit("Resistance", "2 Ω");
  await range.selectOption("low");
  await edit("Resistance", "80 mΩ");
  await expect.poll(() => host.settings.ohms).toBe(0.08);
  await button("CP").click();
  await expect(range).toHaveCount(0);
});

test("placed DL3021 pulses, toggles and directs individual trigger events", async ({ page }, info) =>
{
  const { host, calls, panel, button, field, menu, check, edit, input, capture } = await placedLoad(page, info);
  await button("Dynamic").press("Enter");
  await expect(menu("Transient")).toHaveValue("continuous");
  await menu("Transient").selectOption("pulsed");
  await edit("Slew rate", "10 kA/s");
  await check("Separate fall").click();
  await edit("Falling slew rate", "5 kA/s");
  await edit("Pulse width", "2 ms");
  await input(true);
  await expect(field("Pulse width")).toBeDisabled();
  await expect(panel).toContainText("Level B");
  expect(host.settings).toMatchObject({ highSeconds: 0.002, slewAmperesPerSecond: 10000,
    program: { kind: "pulsed", trigger: "manual", fallAmperesPerSecond: 5000 } });
  expect(restoreOutput(host, 0)).toBe(false);
  await button("Trigger").click();
  await expect(panel).toContainText("Level A");
  await expect(button("Trigger")).toBeDisabled();
  await capture("transient");
  await input(false);
  await menu("Transient").selectOption("toggled");
  for (const [source, name] of [["bus", "Send bus trigger"], ["digital", "Pulse digital input"]])
  {
    await menu("Trigger source").selectOption(source);
    await input(true);
    await expect(menu("Trigger source")).toBeDisabled();
    await button(name).press("Enter");
    await expect(panel).toContainText("Level A");
    await input(false);
  }
  expect(calls.flatMap(a => a.type === "load" && typeof a.control === "object" && "trigger" in a.control
    ? [a.control.trigger] : [])).toEqual(["manual", "bus", "digital"]);
});

test("placed DL3021 list editor handles CC, CV, CR and CP, pages steps and shows a held value", async ({ page }, info) =>
{
  const { host, panel, button, field, menu, check, edit, input, capture } = await placedLoad(page, info);
  await button("List").click();
  await edit("Steps", "513");
  await expect(field("Steps")).toHaveAttribute("aria-invalid", "true");
  await edit("Steps", "512");
  await menu("Page").selectOption({ label: "128" });
  await edit("Step 512 dwell", "50 µs");
  await expect.poll(() => host.settings.program?.list?.steps[511].dwellSeconds).toBe(0.00005);
  await edit("Steps", "3");
  await edit("Step 2 value", "2 A");
  await edit("Step 2 slew", "10 kA/s");
  await edit("Step 3 value", "500 mA");
  await edit("Cycles", "2");
  await menu("After list").selectOption("hold");
  await input(true);
  await expect(field("Steps")).toBeDisabled();
  await expect(button("OCP")).toBeDisabled();
  await expect(panel).toContainText("Step 1");
  expect(restoreOutput(host, 0)).toBe(false);
  await button("Trigger").click();
  await expect(panel).toContainText("Step 2 · Cycle 1");
  await capture("list");
  host.program = { state: "holding", step: 3, cycle: 2, level: null, value: 0.5 };
  await expect(panel).toContainText("HOLDING");
  await expect(button("Trigger")).toBeEnabled();
  await input(false);
  await button("Start list · Trigger").press("Enter");
  await expect(panel).toContainText("Step 2 · Cycle 1");
  await input(false);
  for (const mode of ["CV", "CR", "CP"])
  {
    await button("List").click();
    await button(mode).click();
    await button("List").click();
    await expect(field("Step 1 slew")).toHaveCount(0);
    await check("Continuous").click();
    await expect.poll(() => host.settings.program?.list?.cycles).toBeNull();
    await expect(menu("After list")).toBeDisabled();
    expect(host.settings.program?.list?.steps.every(step => step.slewAmperesPerSecond === null)).toBe(true);
    expect(host.settings.mode).toBe(mode.toLowerCase());
  }
  await page.setViewportSize({ width: 360, height: 640 });
  await expect.poll(() => panel.evaluate(node => node.scrollWidth - node.clientWidth)).toBeLessThanOrEqual(1);
});

test("placed DL3021 source test reports measured trip or timeout separately from load protection", async ({ page }, info) =>
{
  const { host, panel, button, menu, field, edit, input, capture } = await placedLoad(page, info);
  await button("OCP").click();
  await edit("OCP limit", "4 A");
  await menu("Source test").selectOption("ocp");
  await edit("Start voltage (Von)", "1 V");
  await edit("Start delay", "50 ms");
  await edit("Initial demand", "400 mA");
  await edit("Step size", "200 mA");
  await edit("Step time", "20 ms");
  await edit("Trip voltage", "3.2 V");
  await edit("Pass minimum", "800 mA");
  await edit("Pass maximum", "1.2 A");
  await edit("Timeout", "2 s");
  await input(true);
  await expect(field("Trip voltage")).toBeDisabled();
  expect(host.settings).toMatchObject({ ocpAmperes: 4, vonVolts: 1, test: { kind: "ocp", stepSeconds: 0.02,
    start: 0.4, delaySeconds: 0.05, step: 0.2, minimum: 0.8, maximum: 1.2, tripVolts: 3.2, timeoutSeconds: 2 } });
  expect(restoreOutput(host, 0)).toBe(false);
  for (const [reason, result] of [["pass", "PASS"], ["above", "Above maximum"], ["below", "Below minimum"], ["timeout", "Timeout"]] as const)
  {
    if (!host.enabled[0]) { await input(true); }
    host.test = testSample({ phase: "stopped", elapsedSeconds: reason === "timeout" ? 2.05 : 0.11, reason,
      target: 1, measured: { pass: 1, above: 1.4, below: 0.6, timeout: null }[reason] });
    host.enabled = [false];
    host.readings = [reading("off")];
    await expect(panel).toContainText(result);
    if (reason === "pass")
    {
      await expect(panel).toContainText("Trip 1 A");
      await capture("ocp");
    }
  }
  await menu("Source test").selectOption("opp");
  await input(true);
  host.test = testSample({ phase: "stopped", reason: "above", elapsedSeconds: 0.8, target: 6, measured: 6 });
  host.enabled = [false];
  host.readings = [reading("off")];
  await expect(panel).toContainText("FAIL · Above maximum");
  await expect(panel).toContainText("Trip 6 W");
  await capture("opp");
});

test("placed DL3021 battery cutoffs and CC + CV phase readouts restart cleanly", async ({ page }, info) =>
{
  const { host, panel, menu, check, edit, input, capture } = await placedLoad(page, info);
  await menu("Source test").selectOption("battery");
  await edit("Test current", "500 mA");
  await check("Time").click();
  await edit("Time cutoff", "1800 s");
  await check("Capacity").click();
  await edit("Capacity cutoff", "200 mAh");
  await input(true);
  expect(host.settings.test).toEqual({ kind: "battery", amperes: 0.5, stopVolts: 3, stopSeconds: 1800, stopMah: 200 });
  await expect(check("Voltage")).toBeDisabled();
  host.test = testSample({ phase: "stopped", reason: "capacity", elapsedSeconds: 1440, mah: 200 });
  host.enabled = [false];
  host.readings = [reading("off")];
  await expect(panel).toContainText("Capacity cutoff");
  await expect(panel).toContainText("200 mAh");
  await capture("battery");
  await check("Voltage").click();
  await input(true);
  await expect(panel).toContainText("0 mAh");
  expect(host.settings.test).toMatchObject({ stopVolts: null });
  await input(false);
  await menu("Source test").selectOption("charger");
  await edit("Test current", "800 mA");
  await edit("CV setpoint", "4.1 V");
  await input(true);
  await expect(panel).toContainText("CC phase");
  expect(host.settings.test).toEqual({ kind: "charger", amperes: 0.8, volts: 4.1 });
  host.readings = [reading("cv", 4.1, 0.4)];
  host.test = testSample({ phase: "cv", elapsedSeconds: 4.2, target: 4.1 });
  await expect(panel).toContainText("CV phase");
  await expect(panel.getByRole("button", { name: "CV", exact: true })).toHaveAttribute("aria-pressed", "true");
  await capture("charger");
  await input(false);
  await input(true);
  await expect(panel).toContainText("CC phase");
});

test("a narrower list or diagnostic range keeps the original static setpoint", async ({ page }, info) =>
{
  const { host, panel, menu, button, field, edit } = await placedLoad(page, info);
  await edit("Current", "10 A");
  await button("List").click();
  await edit("Step 1 value", "500 mA");
  await edit("Step 2 value", "1 A");
  await menu("Range").selectOption("low");
  await expect(panel).toContainText("restores Auto range for 10 A");
  await button("List").click();
  await expect(field("Current")).toHaveValue("10 A");
  await expect(menu("Range")).toHaveValue("auto");
  await menu("Source test").selectOption("battery");
  await menu("Range").selectOption("low");
  await expect(panel).toContainText("restores Auto range for 10 A");
  await menu("Source test").selectOption("");
  await expect.poll(() => host.settings.range).toBe("auto");
  expect(host.settings.amperes).toBe(10);
});

test("legacy static loads are restorable, automatic transient runs are not", () =>
{
  const panel = { settings: legacy(), enabled: [true] };
  expect(restoreOutput(panel, 0)).toBe(true);
  panel.settings.dynamic = true;
  expect(restoreOutput(panel, 0)).toBe(false);
});

test("placed DL3021 short is temporary, bounded and cannot rearm after a trip", async ({ page }, info) =>
{
  const { host, panel, button, field, menu, edit, input, capture } = await placedLoad(page, info);
  const short = button("Short");
  await expect(short).toBeDisabled();
  await edit("Current", "44 A");
  await expect(field("Current")).toHaveAttribute("aria-invalid", "true");
  await field("Current").press("Escape");
  await button("CR").click();
  await input(true);
  await short.press("Enter");
  await expect(panel.locator(".power-monitor")).toContainText("SHORT1.48 V44 A");
  await expect(button("CC")).toBeDisabled();
  await expect(field("Resistance")).toBeDisabled();
  await expect(short).toHaveAttribute("aria-pressed", "true");
  expect(restoreOutput(host, 0)).toBe(false);
  await capture("short");
  await short.click();
  await expect(panel.locator(".power-monitor")).toContainText("CR");
  await expect(field("Resistance")).toHaveValue("10 Ω");
  expect(host.settings.mode).toBe("cr");
  await button("OCP").click();
  await short.click();
  await expect(short).toHaveAttribute("aria-pressed", "true");
  host.readings = [{ ...reading("tripped", 1.48, 44), trip: "ocp" }];
  host.short = false;
  host.enabled[0] = false;
  await expect(panel).toContainText("OCP trip");
  await expect(short).toBeDisabled();
  await button("Reset trips").click();
  await menu("Source test").selectOption("battery");
  await input(true);
  await expect(short).toBeDisabled();
});

test("placed DL3021 sense pair is differential and remains distinct from the power terminals", async ({ page }, info) =>
{
  const { host, calls, panel, menu, input, capture } = await placedLoad(page, info, "remote");
  const added = calls.find(c => c.type === "addLoad");
  expect(added?.type === "addLoad" && added.channels[1]).toEqual({ number: 2, port: { type: "voltage",
    leads: ["S+", "S-"].map(name => ({ type: "pin", value: { part: 8, name } })) } });
  const sense = menu("Voltage sense");
  await expect(sense).toHaveValue("local");
  await input(true);
  await expect(panel.locator(".power-monitor")).toContainText("CC4.8 V1 A");
  await expect(sense).toBeDisabled();
  await input(false);
  await sense.selectOption("remote");
  await input(true);
  await expect(panel.locator(".power-monitor")).toContainText("CC5 V1 A");
  expect(host.settings.remoteSense).toBe(true);
  await capture("sense");
  await input(false);
  await sense.selectOption("local");
  await input(true);
  await expect(panel.locator(".power-monitor")).toContainText("CC4.8 V1 A");
});

test("two-pin load drafts work locally and cannot enable a missing remote sense pair", async ({ page }, info) =>
{
  const { panel, menu, button, input } = await placedLoad(page, info, "legacy");
  await menu("Voltage sense").selectOption("remote");
  await expect(panel).toContainText("Use a four-pin load");
  await expect(button("Input")).toBeDisabled();
  await button("List").click();
  await expect(button("Start list · Trigger")).toBeDisabled();
  await button("List").click();
  await menu("Voltage sense").selectOption("local");
  await input(true);
  await expect(panel.locator(".power-monitor")).toContainText("CC5 V1 A");
});
