import { expect, test } from "@playwright/test";
import { placed } from "./fixtures/supply";
import { draftDefinition, draftSymbols } from "../src/draftSymbols";
import type { Part } from "../src/types";

test("the six original supply pins resolve to the original drawing", () =>
{
  const { pins } = draftSymbols.PowerSupply;
  expect(pins.slice(6).map(pin => pin.name)).toEqual(["D0", "D1", "D2", "D3", "DGND"]);
  const saved: Part = { id: 8, kind: "PowerSupply", label: "PS1", value: "", at: { x: 20, y: 20 },
    rotation: "None", mirrored: false, locked: false, hidden: false,
    pins: pins.slice(0, 6).map(({ name, x, y }) => ({ name, offset: { x, y } })) };
  expect(draftDefinition(saved)?.pins).toEqual(pins.slice(0, 6));
});

test("placed DP832 routes digital leads through DGND and sets independent inputs and outputs", async ({ page }, info) =>
{
  const { calls, host, button, panel } = await placed(page, supply =>
  {
    supply.triggers = [0, 1, 2, 3].map(i => ({ connected: i < 2, high: null, nextPs: null, trace: [] }));
    if (supply.settings.triggers?.[0]?.direction === "output")
    {
      supply.triggers[0] = { connected: true, high: false, nextPs: 3000000000, trace:
        [0, 250000000, 1000000000, 1250000000, 2000000000, 2250000000].map((atPs, k) => ({ atPs, high: k % 2 === 0 })) };
    }
  }, [true, true, true, true, true, true, true, true, false, false, true]);
  await expect.poll(() => calls.some(c => c.type === "addSupply")).toBe(true);
  const add = calls.find(c => c.type === "addSupply");
  if (add?.type !== "addSupply") { throw new Error("Missing supply"); }
  expect(add.channels.slice(3)).toEqual(["D0", "D1"].map((name, i) => ({ number: i + 4, port: { type: "voltage",
    leads: [name, "DGND"].map(pin => ({ type: "pin", value: { part: 8, name: pin } })) } })));
  await button("Trigger").click();
  await button("D1").click();
  const select = (name: string, value: string) => panel.getByRole("combobox", { name, exact: true }).selectOption(value);
  await select("Direction", "input");
  await button("Control CH1").click();
  await expect(button("Apply D1")).toBeDisabled();
  await button("Control CH1").click();
  await select("Input condition", "falling");
  await select("Response", "toggle");
  await button("Apply D1").click();
  await expect.poll(() => host.settings.triggers?.[1]).toEqual({
    direction: "input", channels: [true, false, false], edge: "falling", response: "toggle",
  });
  await button("D0").click();
  await select("Direction", "output");
  await select("Output condition", "auto");
  await select("Signal", "square");
  const period = panel.getByLabel("Period (ms)");
  await period.fill("0.09");
  await expect(button("Apply D0")).toBeDisabled();
  await period.fill("1");
  await panel.getByLabel("Duty (%)").fill("25");
  await button("Apply D0").click();
  await expect(panel).toContainText("Last transition · 2.25 ms");
  await expect(panel).toContainText("Next · 3 ms");
  await expect.poll(() => host.settings.triggers?.[0]).toEqual({ direction: "output", channel: 1,
    condition: { kind: "auto" }, negative: false, square: { seconds: 0.001, duty: 0.25 } });
  await page.mouse.move(0, 0);
  await panel.screenshot({ path: info.outputPath("trigger.png") });
  await button("D2").click();
  await expect(panel).toContainText("Unwired");
  await select("Direction", "output");
  await select("Output condition", "power");
  await select("Comparison", "below");
  await panel.getByLabel("Threshold (W)").fill("0.75");
  await select("Polarity", "negative");
  await button("Apply D2").click();
  await expect.poll(() => host.settings.triggers?.[2]).toMatchObject({ negative: true, square: null,
    condition: { kind: "measured", quantity: "power", comparison: "below", value: 0.75 } });
  await button("D1").click();
  await expect(panel.getByLabel("Response")).toHaveValue("toggle");
  await select("Direction", "off");
  await button("Apply D1").click();
  await expect.poll(() => host.settings.triggers?.[1]).toBeNull();
  expect(host.settings.triggers?.[0]?.direction).toBe("output");
});
