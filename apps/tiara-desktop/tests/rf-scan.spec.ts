import { expect, test } from "@playwright/test";
import { placed } from "./fixtures/rf";

test("placed RF generator waits for Single, sweep key and one bus trigger per point", async ({ page }, info) =>
{
  // Replay the corresponding native scan snapshots. The IPC test measures
  // phase through a real 50-ohm load at the same control transitions.
  const { calls, panel, button, select, dial } = await placed(page, (source, control) =>
  {
    const event = typeof control === "object" && "scan" in control ? control.scan : null;
    const point = event === "bus" ? (source.scan?.point ?? 0) + 1 : null;
    source.scan = { point, cycle: point || event === "key" ? 1 : 0,
      phase: !source.enabled ? "idle" : event === "single" ? "sweep" : point === 3 ? "complete" :
        event === "key" || point ? "point" : "single" };
    source.point = point;
    if (point) { source.frequencyHz = 1e6 + (point - 1) * 0.5e6; }
  });
  await button("Sweep").click();
  await select("Sweep type").selectOption("step");
  await dial("Points", "3");
  await select("Sweep mode").selectOption("single");
  await select("Sweep trigger").selectOption("key");
  await select("Point trigger").selectOption("bus");
  await expect(button("Single")).toBeDisabled();
  await button("RF output").click();
  await expect(panel).toContainText("Press Single");
  await expect(button("Key Trig")).toBeDisabled();
  await button("Single").click();
  await expect(panel).toContainText("Waiting for sweep trigger");
  await expect(button("Bus *TRG")).toBeDisabled();
  await button("Key Trig").click();
  await expect(panel).toContainText("Waiting for point trigger");
  await expect(button("Key Trig")).toBeDisabled();
  await button("Bus *TRG").click();
  await expect(panel).toContainText("Point 1");
  await expect(button("Modulation")).toHaveAttribute("aria-pressed", "false");
  await button("Bus *TRG").click();
  await expect(panel).toContainText("Point 2");
  await expect(panel).toContainText("1.5 MHz");
  await page.mouse.move(0, 0);
  await panel.screenshot({ path: info.outputPath("triggers.png") });
  await button("Bus *TRG").click();
  await expect(panel).toContainText("Sweep complete");
  await expect(button("Bus *TRG")).toBeDisabled();
  await button("Reset sweep").click();
  await expect(panel).toContainText("Press Single");
  await expect(button("RF output")).toHaveAttribute("aria-pressed", "true");
  expect(calls.flatMap(a => a.type === "rf" && typeof a.control === "object" && "scan" in a.control
    ? [a.control.scan] : [])).toEqual(["single", "key", "bus", "bus", "bus", "reset"]);
});

test("continuous ramp clears the point source and accepts a simulated falling edge", async ({ page }) =>
{
  const { calls, devices, button, select, panel } = await placed(page, (source, control) =>
  {
    const running = typeof control === "object" && "scan" in control && control.scan === "falling";
    source.scan = { point: null, cycle: running ? 1 : 0, phase: running ? "running" : source.enabled ? "sweep" : "idle" };
  });
  await button("Sweep").click();
  await expect(select("Point trigger")).toBeDisabled();
  await select("Sweep type").selectOption("step");
  await select("Point trigger").selectOption("key");
  await select("Sweep mode").selectOption("continuous");
  await select("Sweep trigger").selectOption("external");
  await select("Trigger edge").selectOption("falling");
  await select("Sweep type").selectOption("chirp");
  await expect(select("Point trigger")).toHaveValue("auto");
  await expect(select("Point trigger")).toBeDisabled();
  await expect(button("Simulate falling edge")).toBeDisabled();
  await button("RF output").click();
  await button("Simulate falling edge").click();
  await expect(panel).toContainText("Sweeping · Pass 1");
  await expect(button("Simulate falling edge")).toBeDisabled();
  expect(devices.get("1")?.settings.scan).toEqual({ mode: "continuous", point: "auto", sweep: "external", falling: true });
  expect(calls.some(a => a.type === "rf" && typeof a.control === "object" && "scan" in a.control
    && a.control.scan === "falling")).toBe(true);
  await page.setViewportSize({ width: 360, height: 640 });
  expect(await panel.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
});
