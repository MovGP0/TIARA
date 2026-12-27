import { expect, test } from "@playwright/test";
import { capture, disabled, fixture, native, nested, noHardware } from "./fixtures/measurementOptions";

test("T&M Options applies matching to one sheet and Disable Hardware across documents", async ({ page }) =>
{
  const { open, dialog, matching, hardware, setup, ok, cancel, calls, tab, switchTo } = await fixture(page);
  await open(true);
  await expect(matching).toBeEnabled();
  await expect(matching).not.toBeChecked();
  await expect(hardware).not.toBeChecked();
  await expect(setup).toBeDisabled();
  await expect(dialog).toContainText(noHardware);
  await matching.check();
  await hardware.check();
  expect(calls).toEqual([{ type: "read", owner: "1:[]" }]);
  await page.mouse.move(0, 0);
  await capture(dialog, "options");
  await ok.click();
  await expect(dialog).toHaveCount(0);
  expect(calls[1]).toEqual({
    type: "apply", owner: "1:[]", expected: { generatorMatching: false, disableHardware: false },
    generatorMatching: true, disableHardware: true,
  });
  await expect(tab("Receiver.tsm").getByLabel("Unsaved changes")).toBeVisible();
  await switchTo("Filter.tsm");
  await open();
  await expect(matching).not.toBeChecked();
  await expect(hardware).toBeChecked();
  await hardware.uncheck();
  await ok.click();
  await expect(dialog).toHaveCount(0);
  expect(calls.slice(2)).toEqual([
    { type: "read", owner: "2:[]" },
    { type: "apply", owner: "2:[]", expected: { generatorMatching: false, disableHardware: true },
      generatorMatching: false, disableHardware: false },
  ]);
  await expect(tab("Filter.tsm").getByLabel("Unsaved changes")).toHaveCount(0);
  await switchTo("Receiver.tsm");
  await open();
  await expect(matching).toBeChecked();
  await expect(hardware).not.toBeChecked();
  await cancel.click();
});

test("the shared O mnemonic cycles to Options and keeps keyboard focus inside the narrow dialog", async ({ page }) =>
{
  const { dialog, matching, button, calls } = await fixture(page);
  await page.locator('[data-command-id="mnTM"]').press("ArrowDown");
  await page.keyboard.press("o");
  await expect(page.locator('[data-command-id="Oscilloscope"]')).toBeFocused();
  await page.keyboard.press("o");
  await expect(page.locator('[data-command-id="MeasOptions"]')).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(matching).toBeFocused();
  await page.setViewportSize({ width: 320, height: 640 });
  await page.keyboard.press("F1");
  await expect(button("Help")).toHaveAttribute("aria-expanded", "true");
  expect(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
  await button("OK").press("Tab");
  await expect(button("Close T&M Options")).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  expect(calls).toEqual([{ type: "read", owner: "1:[]" }]);
});

test("Cancel, Escape and the title-bar close discard local edits, including after Help", async ({ page }) =>
{
  const { open, dialog, button, matching, hardware, cancel, calls, tab } = await fixture(page);
  for (const dismiss of ["Cancel", "Escape", "Close T&M Options"])
  {
    await open();
    await expect(matching).not.toBeChecked();
    await expect(hardware).not.toBeChecked();
    await matching.check();
    await hardware.check();
    if (dismiss === "Cancel")
    {
      await button("Help").click();
      await expect(button("Help")).toHaveAttribute("aria-expanded", "true");
      await expect(dialog.getByText("How these settings work")).toBeVisible();
      await button("Help").click();
      await expect(button("Help")).toHaveAttribute("aria-expanded", "false");
      await expect(matching).toBeChecked();
      await expect(hardware).toBeChecked();
      await cancel.click();
    }
    else if (dismiss === "Escape") { await page.keyboard.press("Escape"); }
    else { await button(dismiss).click(); }
    await expect(dialog).toHaveCount(0);
  }
  expect(calls).toEqual(Array(3).fill({ type: "read", owner: "1:[]" }));
  await expect(tab("Receiver.tsm").getByLabel("Unsaved changes")).toHaveCount(0);
});

test("native and nested sheets explain unavailable matching while keeping the hardware preference editable", async ({ page }) =>
{
  const { open, dialog, matching, hardware, setup, ok, calls, switchTo, tab } = await fixture(page);
  for (const [file, owner, reason] of [["Legacy.tsc", "3:[]", native], ["Stage.tsm", "4:[7]", nested]])
  {
    await switchTo(file);
    await open();
    await expect(dialog).toContainText(reason);
    await expect(matching).toBeDisabled();
    await expect(hardware).toBeEnabled();
    await expect(setup).toBeDisabled();
    const previous = await hardware.isChecked();
    await hardware.click();
    if (file === "Legacy.tsc") { await capture(dialog, "options-native"); }
    await ok.click();
    await expect(dialog).toHaveCount(0);
    expect(calls.slice(-2)).toEqual([
      { type: "read", owner },
      { type: "apply", owner, expected: { generatorMatching: false, disableHardware: previous },
        generatorMatching: false, disableHardware: !previous },
    ]);
    await expect(tab(file).getByLabel("Unsaved changes")).toHaveCount(0);
  }
});

test("HW Setup requests only the active owner and preserves drafts without applying them", async ({ page }) =>
{
  const { open, dialog, matching, hardware, setup, cancel, host, alert, calls } = await fixture(page, true);
  await open();
  await expect(setup).toBeEnabled();
  await matching.check();
  await hardware.check();
  await expect(setup).toBeDisabled();
  await hardware.uncheck();
  host.error = "Unable to initialize the measurement adapter.";
  await setup.click();
  await expect(alert).toContainText(host.error);
  await expect(matching).toBeChecked();
  host.error = "";
  await setup.click();
  await expect(alert).toHaveCount(0);
  await expect(matching).toBeChecked();
  await cancel.click();
  await expect(dialog).toHaveCount(0);
  expect(calls.map(c => [c.type, c.owner])).toEqual([["read", "1:[]"], ["setup", "1:[]"], ["setup", "1:[]"]]);
});

test("enabling an installed provider requires committing the hardware preference before setup", async ({ page }) =>
{
  const { open, dialog, hardware, setup, ok, cancel, calls } = await fixture(page, true);
  await open();
  await hardware.check();
  await ok.click();
  await expect(dialog).toHaveCount(0);
  await open();
  await expect(hardware).toBeChecked();
  await hardware.uncheck();
  await expect(setup).toBeDisabled();
  await expect(dialog).toContainText(disabled);
  await ok.click();
  await expect(dialog).toHaveCount(0);
  await open();
  await expect(setup).toBeEnabled();
  await cancel.click();
  expect(calls.map(c => c.type)).toEqual(["read", "apply", "read", "apply", "read"]);
});

test("a pending read can be dismissed before editing another circuit", async ({ page }) =>
{
  const { open, dialog, ok, host, switchTo, calls, matching, cancel } = await fixture(page);
  let release!: () => void;
  host.hold = new Promise(resolve => { release = resolve; });
  try
  {
    await open();
    await expect(dialog.getByRole("status")).toContainText("Reading measurement options");
    await expect(ok).toBeDisabled();
    await page.keyboard.press("Escape");
    await expect(dialog).toHaveCount(0);
    await switchTo("Filter.tsm");
    host.hold = Promise.resolve();
    await open();
    await matching.check();
  }
  finally { release(); }
  await expect(matching).toBeChecked();
  await cancel.click();
  expect(calls).toEqual([{ type: "read", owner: "1:[]" }, { type: "read", owner: "2:[]" }]);
});

test("read and apply failures keep drafts recoverable and a pending apply cannot be sent twice", async ({ page }) =>
{
  const { open, dialog, matching, hardware, ok, cancel, button, host, alert, calls } = await fixture(page);
  host.error = "The preference store is not readable.";
  await open();
  await expect(alert).toContainText(host.error);
  host.error = "";
  await button("Retry").click();
  await matching.check();
  host.error = "Failed to write measurement preferences.";
  await ok.click();
  await expect(alert).toContainText(host.error);
  await expect(matching).toBeChecked();
  host.error = "";
  let release!: () => void;
  host.hold = new Promise(resolve => { release = resolve; });
  try
  {
    await ok.click();
    await expect.poll(() => calls.map(c => c.type)).toEqual(["read", "read", "apply", "apply"]);
    for (const control of [button("Running…"), cancel, matching, hardware]) { await expect(control).toBeDisabled(); }
    await page.keyboard.press("Enter");
    await page.keyboard.press("Escape");
    await expect(dialog).toBeVisible();
  }
  finally { release(); }
  await expect(dialog).toHaveCount(0);
  expect(calls).toHaveLength(4);
  expect(calls[3]).toEqual(calls[2]);
});

test("a concurrent hardware change rejects a stale matching edit without dirtying the schematic", async ({ page }) =>
{
  const { open, dialog, matching, hardware, ok, cancel, host, alert, tab } = await fixture(page);
  await open();
  await matching.check();
  host.disableHardware = true;
  await ok.click();
  await expect(alert).toContainText("Measurement options changed. Reopen T&M Options.");
  await expect(matching).toBeChecked();
  await expect(hardware).not.toBeChecked();
  await cancel.click();
  await expect(dialog).toHaveCount(0);
  await expect(tab("Receiver.tsm").getByLabel("Unsaved changes")).toHaveCount(0);
  await open();
  await expect(matching).not.toBeChecked();
  await expect(hardware).toBeChecked();
  await cancel.click();
});

test("foreign read replies and mismatched applied snapshots cannot replace the active sheet", async ({ page }) =>
{
  const { open, dialog, matching, ok, cancel, host, alert, tab } = await fixture(page);
  host.wrongOwner = true;
  await open();
  await expect(alert).toContainText("The active schematic changed");
  await cancel.click();
  host.wrongOwner = false;
  await open();
  await matching.check();
  host.wrongDocument = true;
  await ok.click();
  await expect(alert).toContainText("The active schematic changed");
  await cancel.click();
  await expect(dialog).toHaveCount(0);
  await expect(tab("Receiver.tsm")).toHaveAttribute("aria-selected", "true");
  await expect(tab("Receiver.tsm").getByLabel("Unsaved changes")).toHaveCount(0);
});
