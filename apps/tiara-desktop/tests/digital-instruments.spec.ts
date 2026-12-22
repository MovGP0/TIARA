import { expect, test, type Page } from "@playwright/test";
import { bench } from "./fixtures/bench";
import type { Pattern, PatternSettings } from "../src/instruments/digitalTypes";

const pattern: PatternSettings = {
  clockHz: 1e6, length: 4, repeats: 1,
  lanes: Array.from({ length: 16 }, (_, i) => ({ enabled: i < 2, kind: "data", bits: ["0101", "0011"][i] ?? "0000" })),
};


async function open(page: Page)
{
  let source: Pattern;
  const { calls, launch, saved } = await bench<"pattern">(page, { pattern }, (action, status) =>
  {
    expect(status.mode?.type).toBe("digital");
    status.editableInputs = [{ net: 1, name: "Input A", terminal: { type: "pin", value: { part: 1, name: "1" } } }];
    switch (action.type)
    {
      case "addPattern":
        source = { settings: action.settings as PatternSettings, running: false };
        status.devices.push({ instance: "1", channels: [], pattern: source });
        return "1";
      case "update":
        status.devices.find(d => d.instance === action.instance)!.channels =
          action.channels.map(c => ({ number: c.number, kind: c.port.type, frequencyHz: null, units: [] }));
        break;
      case "pattern":
        if (typeof action.control === "object") { source.settings = action.control.settings as PatternSettings; }
        else { source.running = action.control === "run"; }
        break;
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
