import { expect, test, type Locator, type Page } from "@playwright/test";
import { join } from "node:path";
import { locations, setup, stale } from "./fixtures/fpga";

const vendors = [
  { command: "mnExportToVivado", name: "Xilinx Vivado", target: "xdc", suffix: "vivado" },
  { command: "mnExportToISE", name: "Xilinx ISE", target: "ucf", suffix: "ise" },
  { command: "mnExportToQuartus", name: "Intel Quartus", target: "qsf", suffix: "quartus" },
] as const;
const [vivado, ise, quartus] = vendors;
const directory = process.env.TIARA_VENDOR_SCREENSHOTS;
const vhdl = "C:\\Example designs\\Logic\\HalfAdder.vhd";
const pins = "C:\\Example designs\\Pins\\Board A.";

async function capture(subject: Locator, name: string)
{
  if (directory) { await subject.screenshot({ path: join(directory, "vendor-" + name + ".png") }); }
}

async function vendor(page: Page, choice: typeof vendors[number])
{
  // Named exports must work without the generic synthesis switch.
  const fixture = await setup(page, false, choice.name);
  const root = page.locator('[data-command-id="mnTM"]');
  const label = "Export to FPGA Software";
  const parent = page.getByRole("menuitem", { name: label, exact: true });
  const submenu = page.getByRole("menu", { name: label, exact: true });
  const row = submenu.getByRole("menuitem", { name: choice.name + "...", exact: true });
  const openVendor = async (keyboard = false) =>
  {
    if (keyboard)
    {
      await root.press("ArrowDown");
      await parent.press("ArrowRight");
      await expect(submenu.getByRole("menuitem")).toHaveText(vendors.map(item => item.name + "..."));
      for (let i = 0; i < vendors.indexOf(choice); ++i) { await page.keyboard.press("ArrowDown"); }
      await expect(row).toBeFocused();
    }
    else
    {
      await root.click();
      await parent.hover();
    }
    await expect(row).toHaveAttribute("data-command-id", choice.command);
    await expect(row.locator("kbd")).toBeEmpty();
    if (keyboard && choice === ise) { await capture(submenu, "menu"); }
    if (keyboard) { await page.keyboard.press("Enter"); }
    else { await row.click(); }
  };
  return { ...fixture, openVendor };
}

for (const choice of vendors)
{
  const { command, target, suffix, name } = choice;
  test(name + " keyboard export locks the target and reports both independently selected paths", async ({ page }) =>
  {
    const { host, calls, changes, openVendor, dialog, format, bind, save, saved } = await vendor(page, choice);
    const constraints = pins + target;
    host.files = { vhdl, constraints };
    await openVendor(true);
    await bind();
    await expect(format).toHaveValue(target);
    await expect(format).toBeDisabled();
    await expect(dialog).toContainText(name + (choice === vivado ? " found." : " not found."));
    await expect(dialog).toContainText("HalfAdder.vhd");
    await expect(dialog).toContainText("HalfAdder." + target);
    await expect(dialog).toContainText("TIARA will not launch the application.");
    await expect(dialog).toContainText("Save the VHDL source first, then the " + target.toUpperCase() + " pin assignments.");
    await expect(dialog).toContainText("Cancel either dialog to skip only that file.");
    await expect(dialog).toContainText("Existing files will never be overwritten.");
    await save.focus();
    await capture(dialog, suffix);
    await page.keyboard.press("Enter");
    await expect(dialog).toHaveCount(0);
    await expect(saved.locator("code")).toHaveText([vhdl, constraints]);
    await expect(saved).not.toContainText("skipped");
    expect(changes).toEqual([]);
    expect(calls).toEqual([{ type: "open", command },
      { type: "save", session: "project-1", entity: "HalfAdder", locations, target }]);
  });

  test(name + " refuses a stale schematic and cancels only the failed session", async ({ page }) =>
  {
    const { host, calls, openVendor, dialog, bind, save, saved } = await vendor(page, choice);
    await openVendor();
    await bind();
    host.error = stale;
    await save.click();
    await expect(dialog.getByRole("alert")).toContainText(stale);
    await expect(saved).toHaveCount(0);
    host.error = "";
    await page.keyboard.press("Escape");
    await expect(dialog).toHaveCount(0);
    expect(calls).toEqual([{ type: "open", command },
      { type: "save", session: "project-1", entity: "HalfAdder", locations, target },
      { type: "cancel", session: "project-1" }]);
  });
}

test("a reply for another vendor is cancelled before showing any pin assignments", async ({ page }) =>
{
  const { host, calls, openVendor, saved } = await vendor(page, vivado);
  host.foreign = quartus.command;
  await openVendor();
  await expect(page.getByRole("alert")).toContainText("The FPGA export command changed. Reopen the export dialog.");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(saved).toHaveCount(0);
  expect(calls).toEqual([{ type: "open", command: vivado.command }, { type: "cancel", session: "project-1" }]);
});

test("skipping both pickers preserves assignments for a constraints-only retry and blocks duplicate submits", async ({ page }) =>
{
  const { host, calls, openVendor, dialog, format, entity, pin, bind, save, saved } = await vendor(page, quartus);
  await openVendor();
  await bind();
  host.cancelled = true;
  await save.click();
  await expect(save).toBeEnabled();
  await expect(saved).toHaveCount(0);
  await expect(entity).toHaveValue("HalfAdder");
  await expect(format).toHaveValue("qsf");
  for (const [i, location] of locations.entries()) { await expect(pin(i)).toHaveValue(location); }
  host.cancelled = false;
  host.files = { constraints: pins + "qsf" };
  let release!: () => void;
  host.hold = new Promise(resolve => { release = resolve; });
  await save.click();
  await expect(dialog.getByRole("button", { name: "Cancel" })).toBeDisabled();
  await page.keyboard.press("Enter");
  await page.keyboard.press("Escape");
  await expect(dialog).toBeVisible();
  release();
  await expect(saved).toContainText("VHDL file skipped.");
  await expect(saved.locator("code")).toHaveText([pins + "qsf"]);
  const request = { type: "save", session: "project-1", entity: "HalfAdder", locations, target: "qsf" };
  expect(calls).toEqual([{ type: "open", command: quartus.command }, request, request]);
});

test("skipping the second file preserves the VHDL path without announcing a failed write", async ({ page }) =>
{
  const { host, openVendor, bind, save, saved } = await vendor(page, ise);
  await openVendor();
  await page.setViewportSize({ width: 560, height: 720 });
  await bind();
  host.files = { vhdl, constraints: null, warning: null };
  await save.click();
  await expect(saved).toContainText("Constraint file skipped.");
  await expect(saved.locator("code")).toHaveText([vhdl]);
  await expect(saved).not.toContainText("not saved");
  await capture(saved, "partial");
  await saved.getByRole("button", { name: "Dismiss FPGA files" }).click();
  await expect(saved).toHaveCount(0);
});

test("a second-file failure shows the first saved path and a warning distinct from cancellation", async ({ page }) =>
{
  const { host, openVendor, bind, dialog, save, saved } = await vendor(page, vivado);
  await openVendor();
  await bind();
  const warning = pins + "xdc already exists. Choose a different name.";
  host.files = { vhdl, warning };
  await save.click();
  await expect(dialog).toHaveCount(0);
  await expect(saved).toContainText("Constraint file not saved.");
  await expect(saved).toContainText(warning);
  await expect(saved.locator("code")).toHaveText([vhdl]);
  await expect(saved).not.toContainText("skipped");
});
