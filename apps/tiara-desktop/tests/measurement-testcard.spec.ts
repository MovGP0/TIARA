import { expect, test, type Locator, type Page } from "@playwright/test";
import { join } from "node:path";
import { first, lost, setup, stale, staleCard } from "./fixtures/measurementHardware";

const board = "Example RLC board";
const owner = "1:[]";
const reserveFirst = "Reserve a USB device in T&M Options → HW Setup first.";
const alreadyOpen = "A testcard is already open for this schematic.";
const notOpen = "No testcard is open for this schematic.";

async function capture(subject: Locator, file: string)
{
  const directory = process.env.TIARA_CARD_SCREENSHOTS;
  if (directory) { await subject.screenshot({ path: join(directory, file + ".png") }); }
}

async function testcard(page: Page, supported = true)
{
  const bench = await setup(page, false);
  const { driver, open, discover, connect, cancel, dialog } = bench;
  if (supported)
  {
    driver.devices = [{ id: first, name: "Example USB provider (test fixture)", unavailable: null }];
    driver.testcardName = board;
  }
  const root = page.locator('[data-command-id="mnTM"]');
  const menu = page.getByRole("menu", { name: "T&M", exact: true });
  const command = menu.getByRole("menuitem", { name: "Open Testcard", exact: true });
  const closeCommand = menu.getByRole("menuitem", { name: "Close Testcard", exact: true });
  const footer = page.locator("footer.status-bar");
  const active = footer.getByLabel("Active testcard");
  const openMenu = async () =>
  {
    await root.press("ArrowDown");
    await expect(command).toHaveAttribute("data-command-id", "mnOpenTestcard");
    await expect(command.locator("kbd")).toBeEmpty();
    await expect(closeCommand).toHaveAttribute("data-command-id", "mnCloseTestcard");
    await expect(closeCommand.locator("kbd")).toBeEmpty();
  };
  const reserve = async () =>
  {
    await open();
    await discover();
    await connect(first);
    await cancel.click();
    await expect(dialog).toHaveCount(0);
  };
  const openCard = async () =>
  {
    await openMenu();
    await expect(command).toBeEnabled();
    await command.click();
  };
  const closeCard = async () =>
  {
    await openMenu();
    await expect(closeCommand).toBeEnabled();
    await closeCommand.click();
  };
  const blocked = async (reason: string, screenshot?: string) =>
  {
    await openMenu();
    await expect(command).toBeDisabled();
    await expect(command).toHaveAccessibleDescription(reason);
    if (reason !== alreadyOpen)
    {
      await expect(closeCommand).toBeDisabled();
      await expect(closeCommand).toHaveAccessibleDescription(reason);
      await page.keyboard.press("c");
    }
    if (screenshot) { await menu.focus(); await capture(menu, screenshot); }
    const count = driver.calls.length;
    await page.keyboard.press("t");
    await expect(menu).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(menu).toHaveCount(0);
    expect(driver.calls).toHaveLength(count);
  };
  return { ...bench, command, closeCommand, menu, footer, active, openMenu, reserve, openCard, closeCard, blocked };
}

test("Open Testcard is disabled without a reservation and for a USB driver without a testcard service", async ({ page }) =>
{
  const { blocked, reserve, driver, active } = await testcard(page, false);
  await blocked(reserveFirst);
  await reserve();
  await blocked("The reserved device has no testcard provider.", "testcard-unavailable");
  expect(driver.calls).toEqual([{ type: "connect", owner, id: first }]);
  await expect(active).toHaveCount(0);
});

test("the T mnemonic opens exactly one provider board with the reservation retained after Cancel", async ({ page }) =>
{
  const { driver, openMenu, menu, command, reserve, footer, active, blocked, open, discover, region, release,
    status, dialog, cancel, calls, device } = await testcard(page);
  await reserve();
  await openMenu();
  await expect(command).toBeEnabled();
  await command.hover();
  await capture(menu, "testcard-menu");
  await page.keyboard.press("t");
  await expect(menu).toHaveCount(0);
  await expect(active).toHaveText("Testcard · " + board);
  await expect(footer).not.toContainText("card-1");
  await page.setViewportSize({ width: 800, height: 720 });
  await capture(footer, "testcard-active");
  await page.setViewportSize({ width: 1440, height: 960 });
  expect(driver.calls).toEqual([
    { type: "connect", owner, id: first }, { type: "openTestcard", owner, token: "fixture-1" },
  ]);
  await blocked(alreadyOpen);
  await open();
  await discover();
  await expect(device).toHaveValue(first);
  await expect(region.getByLabel("Active testcard")).toHaveText("Testcard · " + board);
  await expect(region).not.toContainText("card-1");
  await page.mouse.move(0, 0);
  await capture(dialog, "testcard-setup");
  await release.click();
  await expect(status).toHaveText("Not reserved");
  await expect(region.getByLabel("Active testcard")).toHaveCount(0);
  await cancel.click();
  await expect(active).toHaveCount(0);
  await blocked(reserveFirst);
  expect(driver.calls.at(-1)).toEqual({ type: "disconnect", owner, token: "fixture-1" });
  expect(calls.map(c => c.type)).toEqual(["read", "setup", "read", "setup"]);
});

test("lost hardware during Open Testcard clears the reservation and reports the native notice", async ({ page }) =>
{
  const { driver, reserve, openCard, active, blocked } = await testcard(page);
  await reserve();
  driver.devices = [];
  await openCard();
  await expect(page.getByRole("alert")).toContainText(lost);
  await expect(active).toHaveCount(0);
  await blocked(reserveFirst);
  expect(driver.calls.at(-1)).toEqual({ type: "openTestcard", owner, token: "fixture-1" });
});

test("a stale token or missing board cannot fabricate a successful opening", async ({ page }) =>
{
  const { driver, reserve, openCard, active, open, discover, status, cancel, connect } = await testcard(page);
  await reserve();
  driver.release();
  await openCard();
  await expect(page.getByRole("alert")).toContainText(stale);
  await expect(active).toHaveCount(0);
  await page.getByRole("button", { name: "Dismiss message" }).click();
  await open();
  await discover();
  await expect(status).toHaveText("Not reserved");
  await connect(first);
  await cancel.click();
  driver.openError = "No testcard is inserted.";
  await openCard();
  await expect(page.getByRole("alert")).toContainText(driver.openError);
  await expect(active).toHaveCount(0);
  expect(driver.calls.at(-1)).toEqual({ type: "openTestcard", owner, token: "fixture-2" });
  await page.getByRole("button", { name: "Dismiss message" }).click();
  driver.openError = "";
  await openCard();
  await expect(active).toHaveText("Testcard · " + board);
});

for (const fault of ["wrongOwner", "wrongReservation"] as const)
{
  test("a mismatched testcard reply cannot activate the board (" + fault + ")", async ({ page }) =>
  {
    const { driver, reserve, openCard, active, switchTo, blocked } = await testcard(page);
    await reserve();
    driver[fault] = true;
    await openCard();
    await expect(page.getByRole("alert")).toContainText("The hardware reservation changed. Refresh HW Setup.");
    await expect(active).toHaveCount(0);
    await page.getByRole("button", { name: "Dismiss message" }).click();
    await switchTo("Filter.tsm");
    await blocked(reserveFirst);
    expect(driver.calls.at(-1)).toEqual({ type: "openTestcard", owner, token: "fixture-1" });
  });
}

for (const pending of ["open", "close"])
{
  test("both testcard mnemonics are locked while " + pending + " is pending", async ({ page }) =>
  {
    const { driver, reserve, openCard, closeCard, active, openMenu, menu, command, closeCommand } = await testcard(page);
    await reserve();
    const closing = pending === "close";
    if (closing)
    {
      await openCard();
      await expect(active).toHaveText("Testcard · " + board);
    }
    const requests = closing ? ["connect", "openTestcard", "closeTestcard"] : ["connect", "openTestcard"];
    let release!: () => void;
    driver.hold = new Promise(resolve => { release = resolve; });
    try
    {
      await (closing ? closeCard() : openCard());
      await expect.poll(() => driver.calls.map(c => c.type)).toEqual(requests);
      await openMenu();
      await expect(command).toBeDisabled();
      await expect(closeCommand).toBeDisabled();
      await page.keyboard.press("t");
      await page.keyboard.press("c");
      await expect(menu).toBeVisible();
      await page.keyboard.press("Escape");
    }
    finally { release(); }
    await expect(active).toHaveCount(closing ? 0 : 1);
    expect(driver.calls.map(c => c.type)).toEqual(requests);
  });
}

test("each schematic must reserve its own provider and applying Disable Hardware drops the active board", async ({ page }) =>
{
  const { driver, reserve, openCard, active, switchTo, blocked, open, hardware, ok, dialog } = await testcard(page);
  await reserve();
  await openCard();
  await expect(active).toHaveText("Testcard · " + board);
  await switchTo("Filter.tsm");
  await expect(active).toHaveCount(0);
  await blocked(reserveFirst);
  await reserve();
  await openCard();
  await expect(active).toHaveText("Testcard · " + board);
  expect(driver.calls.at(-1)).toEqual({ type: "openTestcard", owner: "2:[]", token: "fixture-2" });
  await open();
  await hardware.check();
  await ok.click();
  await expect(dialog).toHaveCount(0);
  await expect(active).toHaveCount(0);
  await blocked("Hardware is disabled. Enable it in T&M Options first.");
});

async function activated(page: Page)
{
  const bench = await testcard(page);
  await bench.reserve();
  await bench.openCard();
  await expect(bench.active).toHaveText("Testcard · " + board);
  return bench;
}

test("C closes the active board only in T&M and reopening uses a new card token on the same reservation", async ({ page }) =>
{
  const { openMenu, command, closeCommand, menu, open, discover, region, status, device, active, cancel, openCard, closeCard,
    driver } = await activated(page);
  await page.keyboard.press("c");
  await openMenu();
  await expect(command).toBeDisabled();
  await expect(closeCommand).toBeEnabled();
  await expect(closeCommand).toBeFocused();
  expect(driver.calls).toHaveLength(2);
  await capture(menu, "testcard-close");
  await page.keyboard.press("c");
  await expect(menu).toHaveCount(0);
  await expect(active).toHaveCount(0);
  const close = { type: "closeTestcard", owner, token: "fixture-1", cardToken: "card-1" };
  expect(driver.calls.at(-1)).toEqual(close);
  await openMenu();
  await expect(command).toBeEnabled();
  await expect(closeCommand).toBeDisabled();
  await expect(closeCommand).toHaveAccessibleDescription(notOpen);
  await page.keyboard.press("c");
  await expect(menu).toBeVisible();
  await page.keyboard.press("Escape");
  await open();
  await discover();
  await expect(status).toHaveText("Reserved for this schematic");
  await expect(device).toHaveValue(first);
  await expect(region.getByLabel("Active testcard")).toHaveCount(0);
  await cancel.click();
  await openCard();
  await expect(active).toHaveText("Testcard · " + board);
  await closeCard();
  await expect(active).toHaveCount(0);
  expect(driver.calls).toEqual([
    { type: "connect", owner, id: first }, { type: "openTestcard", owner, token: "fixture-1" }, close,
    { type: "openTestcard", owner, token: "fixture-1" }, { ...close, cardToken: "card-2" },
  ]);
});

test("a provider unable to stop pending operations leaves the same card selected for a retry", async ({ page }) =>
{
  const { driver, active, closeCard, blocked } = await activated(page);
  driver.closeError = "Cannot stop pending measurements.";
  await closeCard();
  await expect(page.getByRole("alert")).toContainText(driver.closeError);
  await expect(active).toHaveText("Testcard · " + board);
  await blocked(alreadyOpen);
  driver.closeError = "";
  await closeCard();
  await expect(active).toHaveCount(0);
  await expect(page.getByRole("alert")).toHaveCount(0);
  expect(driver.calls.slice(-2)).toEqual(Array(2).fill({
    type: "closeTestcard", owner, token: "fixture-1", cardToken: "card-1",
  }));
});

test("a stale card token cannot close the replacement and HW Setup refreshes the current selection", async ({ page }) =>
{
  const { driver, active, closeCard, open, discover, region, cancel } = await activated(page);
  driver.activeCard = { name: "Example filter board", token: "replacement" };
  await closeCard();
  await expect(page.getByRole("alert")).toContainText(staleCard);
  await expect(active).toHaveText("Testcard · " + board);
  await page.getByRole("button", { name: "Dismiss message" }).click();
  await open();
  await discover();
  await expect(region.getByLabel("Active testcard")).toHaveText("Testcard · Example filter board");
  await cancel.click();
  await expect(active).toHaveText("Testcard · Example filter board");
  await closeCard();
  await expect(active).toHaveCount(0);
  expect(driver.calls.at(-1)).toEqual({ type: "closeTestcard", owner, token: "fixture-1", cardToken: "replacement" });
});

for (const fault of ["wrongOwner", "wrongReservation", "wrongCard"] as const)
{
  test("a mismatched Close Testcard reply leaves the confirmed board on screen (" + fault + ")", async ({ page }) =>
  {
    const { driver, active, closeCard, blocked } = await activated(page);
    driver[fault] = true;
    await closeCard();
    await expect(page.getByRole("alert")).toContainText(fault === "wrongCard" ?
      staleCard : "The hardware reservation changed. Refresh HW Setup.");
    await expect(active).toHaveText("Testcard · " + board);
    await blocked(alreadyOpen);
  });
}

for (const loss of ["unplug", "discovery failure"])
{
  test("Close Testcard clears both hardware and board after " + loss, async ({ page }) =>
  {
    const { driver, active, closeCard, blocked } = await activated(page);
    if (loss === "unplug") { driver.devices = []; }
    else { driver.discoveryError = "Cannot enumerate USB devices: Access is denied. (os error 5)"; }
    await closeCard();
    await expect(page.getByRole("alert")).toContainText(loss === "unplug" ? lost :
      "Hardware discovery failed. " + driver.discoveryError);
    await expect(active).toHaveCount(0);
    await blocked(reserveFirst);
  });
}
