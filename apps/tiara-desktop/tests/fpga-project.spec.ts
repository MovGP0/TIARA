import { expect, test } from "@playwright/test";
import { capture, disabled, locations, ports, setup, stale, title, tools } from "./fixtures/fpga";

test("only accepted Digital simulation options enable or disable T&M synthesis", async ({ page }) =>
{
  const { open, dialog, changes, calls } = await setup(page, false);
  const options = page.getByRole("dialog", { name: "Analysis Options" });
  const checkbox = options.getByRole("checkbox", { name: "Generate synthesizable code" });
  const change = async (value: boolean, accept: boolean) =>
  {
    await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
    await page.locator('[data-command-id="AnalOptions"]').click();
    await options.getByLabel("Options page").selectOption("digitalSimulation");
    await expect(options.getByLabel("Options page")).toHaveValue("digitalSimulation");
    await expect(checkbox).toBeChecked({ checked: !value });
    await checkbox.click();
    await expect(checkbox).toBeChecked({ checked: value });
    await expect(checkbox).toBeEnabled();
    expect(changes.at(-1)).toEqual({ type: "change", session: "options", message: { type: "synthesisToggled", value } });
    if (accept && value)
    {
      await capture(options, "fpga-options");
      await capture(options.getByRole("group", { name: "Digital simulation" }), "fpga-digital");
    }
    await options.getByRole("button", { name: accept ? "OK" : "Cancel", exact: true }).click();
    await expect(options).toHaveCount(0);
  };
  const rejected = async () =>
  {
    await open();
    await expect(page.getByRole("alert")).toContainText(disabled);
    await expect(dialog).toHaveCount(0);
    await page.getByRole("button", { name: "Dismiss message" }).click();
  };
  await change(true, false);
  await rejected();
  await change(true, true);
  await change(false, false);
  await open();
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(dialog).toHaveCount(0);
  await change(false, true);
  await rejected();
  expect(calls).toEqual([{ type: "open" }, { type: "open" }, { type: "cancel", session: "project-1" }, { type: "open" }]);
});

for (const { target, name, available } of tools)
{
  test("T&M exports the half-adder with ordered pins and reports both " + target.toUpperCase() + " project paths", async ({ page }) =>
  {
    const { open, dialog, format, bind, calls, save, saved } = await setup(page);
    await open(target === "ucf");
    await bind();
    await expect(dialog.getByRole("rowheader")).toHaveText(ports.map(port => port.name));
    await expect(dialog.getByRole("cell", { name: /^(Input|Output)$/ })).toHaveText(["Input", "Input", "Output", "Output"]);
    await expect(format).toHaveValue("ucf");
    await format.selectOption(target);
    await expect(dialog).toContainText(name + (available ? " found." : " not found."));
    await expect(dialog).toContainText("Tools are optional for file creation.");
    await expect(dialog.getByText("HalfAdder.vhd", { exact: true })).toBeVisible();
    await expect(dialog.getByText("HalfAdder." + target, { exact: true })).toBeVisible();
    if (target === "ucf") { await save.focus(); await capture(dialog, "fpga-project"); }
    await save.click();
    await expect(dialog).toHaveCount(0);
    expect(calls).toEqual([{ type: "open" }, { type: "save", session: "project-1", entity: "HalfAdder", locations, target }]);
    await expect(saved).toContainText("C:\\Example designs\\Board A\\HalfAdder.vhd");
    await expect(saved).toContainText("C:\\Example designs\\Board A\\HalfAdder." + target);
    await saved.getByRole("button", { name: "Dismiss FPGA files" }).click();
    await expect(saved).toHaveCount(0);
  });
}

test("unsupported HDL and stale session errors surface without presenting success or retaining the old session", async ({ page }) =>
{
  const { open, host, dialog, entity, bind, calls, save, saved } = await setup(page);
  host.error = "Sequential devices are unsupported for FPGA synthesis.";
  await open();
  await expect(page.getByRole("alert")).toContainText(host.error);
  await expect(dialog).toHaveCount(0);
  await page.getByRole("button", { name: "Dismiss message" }).click();
  host.error = "";
  await open();
  await bind();
  host.error = stale;
  await save.click();
  await expect(dialog.getByRole("alert")).toContainText(host.error);
  await expect(saved).toHaveCount(0);
  host.error = "";
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  expect(calls.at(-1)).toEqual({ type: "cancel", session: "project-1" });
  await open();
  await expect(entity).toBeFocused();
  await dialog.getByRole("button", { name: "Close " + title }).click();
  await expect(dialog).toHaveCount(0);
  expect(calls.at(-1)).toEqual({ type: "cancel", session: "project-2" });
});

test("missing pins and existing output files leave the same project open for correction", async ({ page }) =>
{
  const { open, bind, entity, pin, dialog, host, calls, save, saved } = await setup(page);
  await open();
  await bind();
  await pin(0).clear();
  host.error = 'Invalid FPGA package pin location "".';
  await save.click();
  await expect(dialog.getByRole("alert")).toContainText(host.error);
  expect(calls.at(-1)).toMatchObject({ locations: ["", "B2", "C3", "D4"] });
  await pin(0).fill("A1");
  host.error = "C:\\Example designs\\Board A\\HalfAdder.ucf already exists. Choose a new entity or folder.";
  await save.click();
  await expect(dialog.getByRole("alert")).toContainText(host.error);
  await expect(saved).toHaveCount(0);
  host.error = "";
  await entity.fill("HalfAdder2");
  await entity.press("Enter");
  await expect(saved).toContainText("HalfAdder2.ucf");
  expect(calls.at(-1)).toEqual({ type: "save", session: "project-1", entity: "HalfAdder2", locations, target: "ucf" });
});

test("pin errors and cancelled folder picker retain edits, pending export blocks duplicate requests", async ({ page }) =>
{
  const { open, host, dialog, entity, format, pin, bind, calls, save, saved } = await setup(page);
  await open();
  await page.setViewportSize({ width: 320, height: 600 });
  await bind();
  await format.selectOption("qsf");
  await pin(3).fill("a1");
  host.error = "Duplicate FPGA package pin PIN_A1.";
  await save.click();
  await expect(dialog.getByRole("alert")).toContainText(host.error);
  await expect(pin(3)).toHaveValue("a1");
  expect(calls.at(-1)).toMatchObject({ locations: ["A1", "B2", "C3", "a1"] });
  await pin(3).fill("D4");
  host.error = "";
  host.cancelled = true;
  await save.click();
  await expect(save).toBeEnabled();
  await expect(dialog.getByRole("alert")).toHaveCount(0);
  await expect(saved).toHaveCount(0);
  await expect(entity).toHaveValue("HalfAdder");
  await expect(format).toHaveValue("qsf");
  for (const [i, location] of locations.entries()) { await expect(pin(i)).toHaveValue(location); }
  expect(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
  host.cancelled = false;
  let release!: () => void;
  host.hold = new Promise(resolve => { release = resolve; });
  await save.click();
  await expect(dialog.getByRole("button", { name: "Cancel" })).toBeDisabled();
  await page.keyboard.press("Enter");
  await page.keyboard.press("Escape");
  await expect(dialog).toBeVisible();
  release();
  await expect(saved).toBeVisible();
  const request = { type: "save", session: "project-1", entity: "HalfAdder", locations, target: "qsf" };
  expect(calls.slice(2)).toEqual([request, request]);
});
