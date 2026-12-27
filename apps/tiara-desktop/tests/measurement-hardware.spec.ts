import { expect, test, type Page } from "@playwright/test";
import { join } from "node:path";
import { fixture } from "./fixtures/measurementOptions";
import { Hardware, commands, empty, first, lost, name, second, stale } from "./fixtures/measurementHardware";

async function setup(page: Page)
{
  const driver = new Hardware();
  const options = await fixture(page, driver);
  const { open, dialog } = options;
  await open();
  const region = dialog.getByRole("region", { name: "Hardware setup" });
  const button = (label: string) => region.getByRole("button", { name: label, exact: true });
  const device = region.getByRole("combobox", { name: "USB device" });
  const status = region.getByLabel("Reservation", { exact: true });
  const reserve = button("Reserve for this schematic");
  const release = button("Release");
  const refresh = button("Refresh");
  const information = button("HW Information");
  const discover = async () =>
  {
    await options.setup.click();
    await expect(region).toBeVisible();
  };
  const connect = async (id: string) =>
  {
    await device.selectOption(id);
    await reserve.click();
    await expect(status).toHaveText("Reserved for this schematic");
  };
  const capture = async (file: string) =>
  {
    const directory = process.env.TIARA_HW_SCREENSHOTS;
    if (!directory) { return; }
    await page.mouse.move(0, 0);
    await dialog.screenshot({ path: join(directory, file + ".png") });
  };
  return { ...options, driver, region, device, status, reserve, release, refresh, information, discover, connect, capture };
}

test("empty USB discovery disables owned commands and refresh reports a device with a failed driver", async ({ page }) =>
{
  const { region, driver, device, status, reserve, release, refresh, information, discover, capture, calls } = await setup(page);
  driver.devices = [];
  await discover();
  await expect(region).toContainText(empty);
  await expect(region.getByRole("list", { name: "Real-time services" })).toContainText("No device is reserved.");
  await expect(status).toHaveText("Not reserved");
  for (const control of [device, reserve, release, information]) { await expect(control).toBeDisabled(); }
  await expect(refresh).toBeEnabled();
  expect(calls).toEqual([{ type: "read", owner: "1:[]" }, { type: "setup", owner: "1:[]" }]);
  expect(driver.calls).toEqual([]);
  await capture("hardware-empty");
  const unavailable = "Windows reports a USB driver problem (Device Manager code 28).";
  driver.devices = [{ id: first, name, unavailable }];
  await refresh.click();
  await device.selectOption(first);
  await expect(region).toContainText(unavailable);
  await expect(reserve).toBeDisabled();
  await expect(information).toBeDisabled();
  await capture("hardware-driver");
  driver.devices[0].unavailable = null;
  await refresh.click();
  await expect(reserve).toBeEnabled();
  await expect(region).not.toContainText(unavailable);
  expect(driver.calls).toEqual(Array(2).fill({ type: "refresh", owner: "1:[]" }));
});

test("same-name USB devices retain their selected ID across reordering and reserve without applying T&M edits", async ({ page }) =>
{
  const { driver, dialog, region, device, status, reserve, release, refresh, information, discover, capture,
    matching, ok, calls, tab } = await setup(page);
  await matching.check();
  await discover();
  await expect(device).toHaveValue("");
  await expect(reserve).toBeDisabled();
  for (const id of [first, second])
  { await expect(device.locator("option").filter({ hasText: id })).toContainText(name); }
  await device.selectOption(second);
  await capture("hardware-select");
  driver.devices.reverse();
  await refresh.click();
  await expect(device.locator("option").nth(1)).toContainText(second);
  await expect(device).toHaveValue(second);
  await reserve.click();
  await expect(status).toHaveText("Reserved for this schematic");
  await expect(device).toBeDisabled();
  await expect(reserve).toBeDisabled();
  await expect(information).toBeEnabled();
  await information.click();
  await expect(region).toContainText(name + " · " + second + " · Windows reports the USB driver is running.");
  await expect(region).toContainText("No compatible measurement service is installed.");
  await expect(region).not.toContainText("fixture-1");
  await capture("hardware-reserved");
  await release.click();
  await expect(region).toContainText("Reservation released.");
  await expect(status).toHaveText("Not reserved");
  await expect(release).toBeDisabled();
  await expect(information).toBeDisabled();
  await expect(device).toBeEnabled();
  expect(driver.calls).toEqual([
    { type: "refresh", owner: "1:[]" }, { type: "connect", owner: "1:[]", id: second },
    { type: "information", owner: "1:[]", token: "fixture-1" }, { type: "disconnect", owner: "1:[]", token: "fixture-1" },
  ]);
  expect(calls.map(c => c.type)).toEqual(["read", "setup"]);
  await expect(matching).toBeChecked();
  await ok.click();
  await expect(dialog).toHaveCount(0);
  await expect(tab("Receiver.tsm").getByLabel("Unsaved changes")).toBeVisible();
  expect(calls.at(-1)).toMatchObject({ type: "apply", generatorMatching: true, disableHardware: false });
});

test("refresh and HW Information drop unplugged reservations without silently selecting the remaining USB device", async ({ page }) =>
{
  const { driver, region, status, reserve, release, device, information, refresh, discover, connect } = await setup(page);
  await discover();
  for (const [index, check] of [information, refresh].entries())
  {
    await connect(first);
    const removed = driver.devices.shift()!;
    await check.click();
    await expect(region).toContainText(lost);
    await expect(status).toHaveText("Not reserved");
    await expect(device).toHaveValue("");
    await expect(device.locator("option").last()).toContainText(second);
    for (const control of [reserve, information, release]) { await expect(control).toBeDisabled(); }
    if (!index)
    {
      driver.devices.unshift(removed);
      await refresh.click();
      await expect(device.locator("option")).toHaveCount(3);
      await expect(device).toHaveValue("");
    }
  }
  await connect(second);
  await release.click();
  await expect(status).toHaveText("Not reserved");
  expect(driver.calls.at(-1)).toEqual({ type: "disconnect", owner: "1:[]", token: "fixture-3" });
});

test("discovery failures release the reservation and stale tokens require a fresh selection", async ({ page }) =>
{
  const { driver, region, device, refresh, status, release, information, alert, discover, connect } = await setup(page);
  await discover();
  await connect(second);
  driver.release();
  await information.click();
  await expect(alert).toContainText(stale);
  await expect(region).toContainText("Select Refresh to check the current device and reservation.");
  await refresh.click();
  await expect(alert).toHaveCount(0);
  await expect(status).toHaveText("Not reserved");
  await connect(first);
  driver.discoveryError = "Cannot enumerate USB devices: Access is denied. (os error 5)";
  await refresh.click();
  await expect(region).toContainText("Hardware discovery failed. " + driver.discoveryError);
  await expect(status).toHaveText("Not reserved");
  await expect(device).toBeDisabled();
  await expect(release).toBeDisabled();
  driver.discoveryError = "";
  await refresh.click();
  await expect(device).toBeEnabled();
  await expect(device).toHaveValue("");
  await connect(second);
  await information.click();
  await expect(region).toContainText("USB driver is running");
  expect(driver.calls.at(-1)).toEqual({ type: "information", owner: "1:[]", token: "fixture-3" });
});

test("foreign discovery replies and a device lost before reservation cannot replace the last device list", async ({ page }) =>
{
  const { driver, discover, alert, matching, device, region, refresh, reserve, status } = await setup(page);
  await matching.check();
  await discover();
  await device.selectOption(first);
  driver.devices.shift();
  driver.wrongOwner = true;
  await refresh.click();
  await expect(alert).toContainText("The active schematic changed");
  await expect(device).toHaveValue(first);
  driver.wrongOwner = false;
  await reserve.click();
  await expect(alert).toContainText("Device not found. Refresh the device list.");
  await expect(status).toHaveText("Not reserved");
  await refresh.click();
  await expect(alert).toHaveCount(0);
  await expect(device).toHaveValue("");
  await expect(region).not.toContainText(first);
  await expect(reserve).toBeDisabled();
  await expect(matching).toBeChecked();
});

test("a reservation survives Cancel but switching documents releases it and never reuses a token", async ({ page }) =>
{
  const { driver, matching, open, discover, connect, information, cancel, switchTo, device, status, release } = await setup(page);
  await matching.check();
  await discover();
  await connect(first);
  await cancel.click();
  await open();
  await expect(matching).not.toBeChecked();
  await discover();
  await expect(device).toHaveValue(first);
  await expect(status).toHaveText("Reserved for this schematic");
  await information.click();
  await cancel.click();
  await switchTo("Filter.tsm");
  await open();
  await discover();
  await expect(status).toHaveText("Not reserved");
  await expect(release).toBeDisabled();
  await expect(device).toHaveValue("");
  await connect(first);
  await release.click();
  await expect(status).toHaveText("Not reserved");
  expect(driver.calls).toEqual([
    { type: "connect", owner: "1:[]", id: first }, { type: "information", owner: "1:[]", token: "fixture-1" },
    { type: "connect", owner: "2:[]", id: first }, { type: "disconnect", owner: "2:[]", token: "fixture-2" },
  ]);
});

test("keyboard reservation locks commands until acknowledgement and Disable Hardware applies only with OK", async ({ page }) =>
{
  const { driver, discover, dialog, region, device, status, reserve, hardware, setup: launch, release, information,
    refresh, matching, ok, cancel, open } = await setup(page);
  await page.setViewportSize({ width: 320, height: 640 });
  await discover();
  await expect(device).toBeFocused();
  await device.press("ArrowDown");
  await expect(device).toHaveValue(first);
  let unblock!: () => void;
  driver.hold = new Promise(resolve => { unblock = resolve; });
  try
  {
    await reserve.press("Space");
    await expect.poll(() => driver.calls.length).toBe(1);
    for (const control of [device, reserve, release, information, refresh, launch, matching, hardware, cancel])
    { await expect(control).toBeDisabled(); }
    await page.keyboard.press("Escape");
    await page.keyboard.press("Enter");
    await expect(dialog).toBeVisible();
  }
  finally { unblock(); }
  await expect(status).toHaveText("Reserved for this schematic");
  expect(driver.calls).toHaveLength(1);
  await expect(refresh).toBeFocused();
  await information.press("Enter");
  await expect(region).toContainText("USB driver is running");
  for (const container of [dialog, region])
  { expect(await container.evaluate(node => node.scrollWidth <= node.clientWidth)).toBe(true); }
  await page.keyboard.press("F1");
  await expect(dialog.getByText(/Reservations end when you release/)).toBeInViewport();
  await dialog.getByRole("button", { name: "Help" }).click();
  await hardware.check();
  await expect(region).toContainText("Saving Disable Hardware will release any reservation");
  await expect(launch).toBeDisabled();
  expect(driver.session?.id).toBe(first);
  await ok.click();
  await expect(dialog).toHaveCount(0);
  expect(driver.session).toBeNull();
  await open();
  await expect(hardware).toBeChecked();
  await expect(launch).toBeDisabled();
  await expect(region).toHaveCount(0);
});

test("all real-time commands explain missing live handlers even if a provider advertises one service", async ({ page }) =>
{
  const { driver, discover, connect, region, cancel } = await setup(page);
  driver.advertised = "mnSCPReal";
  await discover();
  await connect(first);
  const services = region.getByRole("list", { name: "Real-time services" });
  await expect(services.getByRole("listitem").filter({ hasText: "Oscilloscope" }))
    .toContainText("Provider available. TIARA has no live measurement handler yet.");
  await expect(services.getByRole("listitem").filter({ hasText: "Function Generator" }))
    .toContainText("No compatible measurement service is installed.");
  await cancel.click();
  await page.locator('[data-command-id="mnTM"]').click();
  for (const [instrument, command] of commands)
  {
    await page.locator('[data-command-id="' + instrument + '"]').hover();
    const item = page.locator('[data-command-id="' + command + '"]');
    await expect(item).toBeVisible();
    await expect(item).toBeDisabled();
    await expect(item).toHaveAccessibleDescription("Live measurement is unavailable. Check T&M Options → HW Setup for device status.");
  }
  expect(driver.calls).toHaveLength(1);
});
