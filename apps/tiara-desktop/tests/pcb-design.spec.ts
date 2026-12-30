import { expect, test, type Page } from "@playwright/test";
import { calls, openBoard, setup } from "./fixtures/pcb";

async function routeAll(page: Page)
{
  await page.getByRole("button", { name: "Auto-route", exact: true }).click();
  const plan = page.getByRole("dialog", { name: "Auto-route · Route nets" });
  const select = plan.getByRole("button", { name: "Select all" });
  if (await select.isEnabled()) { await select.click(); }
  await plan.getByRole("button", { name: "Preview routes" }).click();
  await page.getByRole("region", { name: "Auto-route preview" }).getByRole("button", { name: "Apply" }).click();
}

async function menu(page: Page)
{
  await page.getByRole("menuitem", { name: "Tools", exact: true }).click();
  await page.locator('[data-command-id="mnPCBTools"]').hover();
  return page.locator('[data-command-id="mnPCBWizard"]');
}

test("PCB setup and an unfinished trace stay mounted across tab changes and a narrow split", async ({ page }) =>
{
  await page.setViewportSize({ width: 1100, height: 800 });
  const board = await setup(page);
  const schematic = page.locator('[data-dock-tab="sensor"]').getByRole("tab");
  const pcb = page.getByRole("tab", { name: /PCB Design/ });
  const button = (name: string) => board.getByRole("button", { name, exact: true });
  await page.keyboard.press("Control+Shift+p");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await board.getByLabel("Board width").fill("84");
  await schematic.click();
  await expect(board).toBeHidden();
  await pcb.click();
  await expect(board.getByLabel("Board width")).toHaveValue("84");
  await board.getByLabel("Modify existing project").check();
  await button("OK").click();
  await button("Zoom in").click();
  const camera = await board.locator(".pcb-svg").getAttribute("viewBox");
  await button("Route").click();
  await board.locator('[data-package="J1"] [data-pad="1"]').click();
  await expect(button("Cancel route")).toBeVisible();
  await schematic.click();
  await expect(board).toBeHidden();
  await pcb.click();
  await expect(button("Cancel route")).toBeVisible();
  await expect(board.locator(".pcb-svg")).toHaveAttribute("viewBox", camera!);
  await pcb.click({ button: "right" });
  await page.getByRole("menuitem", { name: "Split right" }).click();
  await expect(page.getByRole("separator", { name: "Resize editor groups" })).toBeVisible();
  await expect(board.locator(".pcb-svg")).toBeInViewport();
  await expect(button("Cancel route")).toBeVisible();
  expect(await board.evaluate(pane => pane.scrollWidth <= pane.clientWidth)).toBe(true);
  await board.locator('[data-package="R1"] [data-pad="1"]').click();
  await expect(pcb.getByLabel("Unsaved changes")).toBeVisible();
  await page.keyboard.press("Control+w");
  const save = page.getByRole("dialog", { name: "Save PCB changes?" });
  await save.getByRole("button", { name: "Discard" }).click();
  await expect(pcb).toHaveCount(0);
  await expect(schematic).toBeVisible();
  expect((await calls(page)).map(action => action.kind)).toEqual(["open", "start", "edit", "close"]);
});

test("closing a hidden dirty board activates it before asking to save", async ({ page }) =>
{
  const { board, button } = await openBoard(page, "tracks");
  await button("Clear tracks").click();
  const pcb = page.getByRole("tab", { name: /PCB Design/ });
  await expect(pcb.getByLabel("Unsaved changes")).toBeVisible();
  await page.locator('[data-dock-tab="sensor"]').getByRole("tab").click();
  await expect(board).toBeHidden();
  await page.getByRole("button", { name: "Close PCB Design" }).click();
  const save = page.getByRole("dialog", { name: "Save PCB changes?" });
  await expect(save).toBeVisible();
  await expect(pcb).toHaveAttribute("aria-selected", "true");
  await save.getByRole("button", { name: "Cancel" }).click();
  await expect(board).toBeVisible();
  await expect(button("Undo")).toBeEnabled();
  expect((await calls(page)).map(action => action.kind)).toEqual(["open", "start", "edit"]);
});

test("PCB Design shows catalog precedence and selects exact FPL records without losing the setup", async ({ page }) =>
{
  const dialog = await setup(page,"catalog");
  await page.keyboard.press("Control+Shift+p");
  const button = (name:string) => dialog.getByRole("button",{name,exact:true});
  const group = (name:string) => dialog.getByRole("group",{name,exact:true});
  const dip = dialog.getByLabel("FPL record for DIP8");
  await expect(group("R_0805")).toContainText("User catalog · Workshop.fpl · record 0");
  await expect(group("HEADER_2")).toContainText("Installation · PACKAGE.FPL · record 38");
  await expect(group("JST_2")).toContainText("No footprint matches");
  await expect(group("DIP8")).toContainText("Multiple FPL records match");
  await expect(button("Use record for DIP8")).toBeDisabled();
  await dialog.getByLabel("Board width").fill("68");
  await dip.selectOption("14");
  await button("Use record for DIP8").click();
  await expect(dialog.getByRole("alert")).toContainText("Footprint record changed");
  await expect(dip).toHaveValue("14");
  await expect(dialog.getByText("2 of 4 ready")).toBeVisible();
  await button("Choose footprint JST_2").click();
  await expect(group("JST_2")).toContainText("JST_2.kicad_mod");
  await dip.selectOption("0");
  await expect(button("Use record for DIP8")).toBeEnabled();
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await page.mouse.move(8,8);
    await dialog.screenshot({path:process.env.TIARA_TEXT_SCREENSHOTS+"/pcb-fpl-picker.png"});
  }
  await button("Use record for DIP8").click();
  await expect(group("DIP8")).toContainText("User catalog · IC.fpl · record 9");
  expect((await calls(page)).at(-1)).toEqual({kind:"selectFootprint",session:"board-4",revision:2,name:"DIP8",id:0});
  await expect(dialog.getByText("4 of 4 ready")).toBeVisible();
  await button("Change record for R_0805").click();
  await dialog.getByLabel("FPL record for R_0805").selectOption("21");
  await button("Use record for R_0805").click();
  await expect(group("R_0805")).toContainText("Installation · PACKAGE.FPL · record 14");
  await expect(dialog.getByLabel("FPL record for R_0805")).toHaveCount(0);
  await expect(dialog.getByLabel("Board width")).toHaveValue("68");
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await page.mouse.move(8,8);
    await dialog.screenshot({path:process.env.TIARA_TEXT_SCREENSHOTS+"/pcb-fpl-resolved.png"});
  }
  await button("OK").click();
  await dialog.getByLabel("Component",{exact:true}).selectOption("R1");
  await expect(dialog.getByText("Installation · PACKAGE.FPL · record 14")).toBeVisible();
  expect((await calls(page)).at(-1)).toMatchObject({kind:"start",width:68,revision:4});
});

test("large assignment lists filter by record identity and stay confined to the wizard",async ({page})=>{
  await page.setViewportSize({width:980,height:700});
  const dialog = await setup(page,"many");
  await page.keyboard.press("Control+Shift+p");
  await expect(dialog.getByText("The FPL record has a duplicate pad number.")).toBeVisible();
  const list = dialog.locator(".pcb-assignments");
  expect(await list.evaluate(node=>node.scrollHeight>node.clientHeight)).toBe(true);
  await expect(dialog.getByRole("button",{name:"OK",exact:true})).toBeInViewport();
  const filter = dialog.getByLabel("Filter footprints");
  await filter.fill("record 79");
  await filter.press("Enter");
  await expect(dialog.getByRole("group",{name:"Header_79"})).toContainText("Session · Headers.fpl · record 79");
  await expect(list.getByRole("group")).toHaveCount(1);
  await filter.fill("No match");
  await expect(list).toHaveText("No matching footprints.");
  await dialog.getByLabel("Modify existing project").check();
  await expect(filter).toHaveCount(0);
  expect((await calls(page)).map(action=>action.kind)).toEqual(["open"]);
});

test("PCB Design validates a new board, routes actual pads and closes with the latest saved revision", async ({ page }) =>
{
  const dialog = await setup(page);
  const button = (name: string) => dialog.getByRole("button", { name, exact: true });
  const item = await menu(page);
  await expect(item).toContainText("Shift+Ctrl+P");
  await item.click();
  await button("OK").click();
  await expect(dialog.getByRole("alert")).toContainText("Missing footprint");
  await button("Choose footprint Passive:R_1206").click();
  await dialog.getByLabel("Use board template").check();
  await button("Browse…").click();
  await expect(dialog.getByLabel("Board width")).toHaveValue("50.8");
  await dialog.getByLabel("Units").selectOption("inch");
  await expect(dialog.getByLabel("Board height")).toHaveValue("1");
  await dialog.getByLabel("Board width").fill("0");
  await expect(button("OK")).toBeDisabled();
  await dialog.getByLabel("Board width").fill("2");
  await dialog.getByLabel("Modify existing project").check();
  await expect(dialog.getByLabel("Board width")).toBeDisabled();
  await dialog.getByLabel("New project").check();
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await page.mouse.move(8, 8);
    await page.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/pcb-wizard.png" });
  }
  await button("OK").click();
  await expect(dialog.getByText("Unrouted connections remain.")).toBeVisible();
  expect((await calls(page)).at(-1)).toMatchObject({ kind: "start", project: null, width: 2, height: 1,
    unit: "inch", template: true, autoPlace: true, autoRoute: false });
  await page.keyboard.press("Control+Shift+p");
  await expect.poll(async () => (await calls(page)).filter(action => action.kind === "open")).toEqual([{ kind: "open", owner: "sensor:[]" }]);
  await button("Route").click();
  const pad = (part: string, number: number) => dialog.locator('[data-package="' + part + '"] [data-pad="' + number + '"]');
  await pad("R1", 2).click();
  await pad("J1", 1).click();
  await expect(dialog.getByRole("status")).toContainText("another pad on SENSE");
  await pad("R2", 1).click();
  await expect(dialog.locator("[data-track]")).toHaveCount(1);
  expect((await calls(page)).at(-1)).toMatchObject({ kind: "edit", edit: { kind: "route", net: "SENSE", points: [[18, 8], [30, 11]] } });
  await button("Undo").click();
  await expect(dialog.locator("[data-track]")).toHaveCount(0);
  await page.keyboard.press("Control+y");
  await expect(dialog.locator("[data-track]")).toHaveCount(1);
  await dialog.locator('[data-track="0"]').click();
  await button("Remove selected track").click();
  await expect(dialog.locator("[data-track]")).toHaveCount(0);
  await routeAll(page);
  await expect(dialog.locator("[data-track]")).toHaveCount(5);
  await pad("R1", 2).click();
  await expect(dialog.locator(".pcb-pad.highlight")).toHaveCount(3);
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await page.mouse.move(8, 8);
    await page.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/pcb-design.png" });
  }
  await button("Export KiCad…").click();
  await expect(dialog.getByText("Exported Sensor.kicad_pcb")).toBeVisible();
  await page.getByRole("button", { name: "Close PCB Design" }).click();
  const confirm = page.getByRole("dialog", { name: "Save PCB changes?" });
  await confirm.getByRole("button", { name: "Save", exact: true }).click();
  await expect(confirm).toBeVisible();
  await confirm.getByRole("button", { name: "Cancel" }).click();
  await expect(dialog.getByRole("heading", { name: /Unsaved/ })).toBeVisible();
  await page.evaluate(() => (window as unknown as {
    __TAURI_INTERNALS__: { invoke: (cmd: string, args: object) => Promise<void> };
  }).__TAURI_INTERNALS__.invoke("plugin:event|emit", { event: "tiara:pcb-close-before-exit" }));
  await confirm.getByRole("button", { name: "Save", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByLabel("Unsaved changes")).toBeVisible();
  await expect(page.locator('.schematic [data-part-id="1"]')).toHaveClass(/selected/);
  expect((await calls(page)).at(-1)?.kind).toBe("close");
});

test("PCB keyboard shortcut, filtered existing projects, placement, resize and discard", async ({ page }) =>
{
  const dialog = await setup(page);
  const button = (name: string) => dialog.getByRole("button", { name, exact: true });
  await page.keyboard.press("Control+Shift+p");
  await dialog.getByLabel("Modify existing project").check();
  const projects = dialog.getByLabel("Existing project", { exact: true });
  await expect(projects).toHaveValue("1");
  await dialog.getByLabel("Show all").check();
  await expect(projects).toHaveValue("0");
  await button("OK").click();
  await expect(dialog.getByRole("alert")).toContainText("Legacy TPC placement");
  await button("Open project…").click();
  await expect(projects.locator("option:checked")).toHaveText("Verified.tiara-pcb");
  await button("OK").click();
  await button("Rotate 90°").click();
  await expect(dialog.getByText(/90°/).filter({ hasText: /mm/ })).toHaveCount(1);
  await button("Unplace").click();
  await expect(dialog.locator('[data-package="J1"]')).toHaveCount(0);
  await button("Place").click();
  await dialog.locator(".pcb-svg").click({ position: { x: 210, y: 245 } });
  await expect(dialog.locator('[data-package="J1"]')).toHaveCount(1);
  await button("Unplace").click();
  await button("Auto-place").click();
  await dialog.getByLabel("Width", { exact: true }).fill("40");
  await button("Resize").click();
  await expect(dialog.getByRole("alert")).toContainText("J2 would fall outside");
  await dialog.getByLabel("Width", { exact: true }).fill("55");
  await button("Resize").click();
  await expect(dialog.getByRole("alert")).toHaveCount(0);
  await expect(dialog.getByLabel("Width", { exact: true })).toHaveValue("55");
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Discard", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect((await calls(page)).some(action => action.kind === "save")).toBe(false);
});

test("PCB drag snaps in board space, saves a copy and keeps the schematic open", async ({ page }) =>
{
  const dialog = await setup(page);
  const button = (name: string) => dialog.getByRole("button", { name, exact: true });
  await page.keyboard.press("Control+Shift+p");
  await dialog.getByLabel("Modify existing project").check();
  await button("OK").click();
  await button("Zoom in").click();
  const position = await dialog.locator('[data-package="R1"] rect').first().boundingBox();
  if (!position) { throw new Error("Missing resistor"); }
  const x = position.x + position.width / 2, y = position.y + position.height / 2;
  await page.mouse.move(x, y); await page.mouse.down();
  await page.mouse.move(x + 25, y + 38, { steps: 4 }); await page.mouse.up();
  await expect(dialog.getByRole("heading", { name: /Unsaved/ })).toBeVisible();
  const move = (await calls(page)).at(-1);
  if (move?.kind !== "edit" || move.edit.kind !== "place" || !move.edit.at) { throw new Error("Missing placement request"); }
  expect(move.edit.reference).toBe("R1");
  expect(move.edit.at[0]).toBeGreaterThan(16);
  expect(move.edit.at[1]).toBeGreaterThan(8);
  expect(move.edit.at.every(value => Number.isInteger(value * 4))).toBe(true);
  await routeAll(page);
  await button("Clear tracks").click();
  await expect(dialog.locator("[data-track]")).toHaveCount(0);
  await button("Save as…").click();
  await expect(dialog.getByRole("heading", { name: /Unsaved/ })).toBeVisible();
  await page.keyboard.press("Control+Shift+s");
  await expect(dialog.getByText("Saved Sensor.tiara-pcb")).toBeVisible();
  expect((await calls(page)).filter(action => action.kind === "saveAs")).toHaveLength(2);
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(page.getByLabel("Unsaved changes")).toBeVisible();
});

async function loadTemplate(page: Page)
{
  const dialog = await setup(page, "rules");
  await page.keyboard.press("Control+Shift+p");
  await dialog.getByRole("button", { name: "Choose footprint Passive:R_1206" }).click();
  await dialog.getByLabel("Use board template").check();
  await dialog.getByRole("button", { name: "Browse…" }).click();
  await expect(dialog.getByText("Sensor.tiaratemplate")).toBeVisible();
  await expect(dialog.getByText("2 · Front and back")).toBeVisible();
  await expect(dialog.getByText(/Grid 0.5 mm · Clearance 0.254 mm · Track width 0.3175 mm/)).toBeVisible();
  await expect(dialog.getByText("Classes · Power 0.635 mm")).toBeVisible();
  await expect(dialog.getByLabel("Autorouting")).toBeChecked();
  await dialog.getByLabel("Autorouting").uncheck();
  return dialog;
}

test("board templates preview defaults and save independently of the project", async ({ page }) =>
{
  const dialog = await loadTemplate(page);
  if (process.env.TIARA_PCB_SCREENSHOTS)
  {
    await page.mouse.move(8, 8);
    await dialog.screenshot({ path: process.env.TIARA_PCB_SCREENSHOTS + "/pcb-template.png" });
  }
  await dialog.getByRole("button", { name: "OK" }).click();
  await expect(dialog.getByText("2 copper layers · 0.5 mm grid")).toBeVisible();
  await expect(dialog.getByText("0.3175 mm trace · 0.254 mm clearance")).toBeVisible();
  expect((await calls(page)).at(-1)).toMatchObject({ kind: "start", width: 50.8, height: 25.4, template: true, autoRoute: false });
  const save = dialog.getByRole("button", { name: "Save template…" });
  await save.click();
  await expect(dialog.getByText("Saved Sensor.tiaratemplate")).toHaveCount(0);
  const cancelled = (await calls(page)).at(-1);
  await save.click();
  expect((await calls(page)).at(-1)).toEqual(cancelled);
  await expect(dialog.getByText("Saved Sensor.tiaratemplate")).toBeVisible();
  await expect(dialog.getByRole("heading", { name: /Unsaved/ })).toBeVisible();
});

test("F4 edits widths in mil, assigns multiple nets and retains class identity on rename", async ({ page }) =>
{
  const board = await loadTemplate(page);
  await board.getByRole("button", { name: "OK" }).click();
  await routeAll(page);
  await page.keyboard.press("F4");
  const dialog = page.getByRole("dialog", { name: "Net Editor", exact: true });
  const button = (name: string) => dialog.getByRole("button", { name, exact: true });
  await dialog.getByLabel("Units").selectOption("mil");
  await expect(dialog.getByLabel("Track width")).toHaveValue("12.5");
  await expect(dialog.getByLabel("Clearance")).toHaveValue("10");
  await dialog.getByLabel("GND", { exact: true }).check();
  await dialog.getByLabel("VIN", { exact: true }).check();
  await dialog.getByLabel("Class for GND").selectOption({ label: "Power" });
  await expect(dialog.getByLabel("Class for VIN").locator(":checked")).toHaveText("Power");
  await button("Clear selection (2)").click();
  await dialog.getByLabel("Class name 1").fill("Supply");
  await expect(dialog.getByLabel("Class for VIN").locator(":checked")).toHaveText("Supply");
  await dialog.getByLabel("Override for VIN").fill("30");
  await expect(dialog.getByRole("row", { name: /VIN/ }).locator("td").last()).toHaveText("30");
  await expect(dialog.getByRole("row", { name: /GND/ }).locator("td").last()).toHaveText("25");
  await dialog.getByLabel("Resize existing tracks").check();
  await dialog.getByLabel("Grid").fill("20");
  await dialog.getByLabel("Units").selectOption("mm");
  await expect(dialog.getByLabel("Grid")).toHaveValue("0.508");
  await expect(dialog.getByLabel("Override for VIN")).toHaveValue("0.762");
  await dialog.getByLabel("Units").selectOption("mil");
  if (process.env.TIARA_PCB_SCREENSHOTS)
  {
    await page.mouse.move(8, 8);
    await dialog.screenshot({ path: process.env.TIARA_PCB_SCREENSHOTS + "/pcb-net-editor.png" });
  }
  await button("Apply").click();
  await expect(dialog).toHaveCount(0);
  expect((await calls(page)).at(-1)).toMatchObject({ kind: "edit", edit: { kind: "rules", resize: true, rules: {
    layers: 2, clearance: 0.254, grid: 0.508, width: 0.3175, classes: [{ name: "Supply", width: 0.635 }],
    nets: [{ net: "GND", class: "Supply", width: null }, { net: "VIN", class: "Supply", width: 0.762 }],
  } } });
  await board.getByLabel("Highlight net").selectOption("VIN");
  await expect(board.getByText("0.762 mm trace · 0.254 mm clearance")).toBeVisible();
  await board.getByRole("button", { name: "Undo" }).click();
  await expect(board.getByText("0.3175 mm trace · 0.254 mm clearance")).toBeVisible();
  await board.getByRole("button", { name: "Redo" }).click();
  await board.getByRole("button", { name: "Net Editor…" }).click();
  await button("Delete class Supply").click();
  await expect(dialog.getByLabel("Class for VIN")).toHaveValue("");
  await expect(dialog.getByLabel("Override for VIN")).toHaveValue("0.762");
  await button("Modify all").click();
  await expect(dialog.getByLabel("Override for VIN")).toHaveValue("");
  await button("Apply").click();
  expect((await calls(page)).at(-1)).toMatchObject({ kind: "edit", edit: { kind: "rules", resize: false, rules: { classes: [], nets: [] } } });
});

test("Net Editor validates input and cancelling discards all unsaved changes", async ({ page }) =>
{
  await page.setViewportSize({ width: 790, height: 600 });
  const board = await setup(page);
  await page.keyboard.press("Control+Shift+p");
  await board.getByLabel("Modify existing project").check();
  await board.getByRole("button", { name: "OK" }).click();
  const previous = await calls(page);
  await board.getByRole("button", { name: "Net Editor…" }).click();
  const dialog = page.getByRole("dialog", { name: "Net Editor", exact: true });
  const apply = dialog.getByRole("button", { name: "Apply" });
  await dialog.getByLabel("Copper layers").selectOption("4");
  await dialog.getByLabel("Clearance").fill("0");
  await expect(apply).toBeDisabled();
  await dialog.getByLabel("Clearance").fill("0.3");
  await dialog.getByRole("button", { name: "Add class" }).click();
  await dialog.getByRole("button", { name: "Add class" }).click();
  await dialog.getByLabel("Class name 2").fill("class 1");
  await expect(dialog.getByRole("alert")).toContainText("unique");
  await expect(apply).toBeDisabled();
  await dialog.getByLabel("Class name 2").fill("Signal");
  await dialog.getByLabel("Filter nets").fill("sense");
  await expect(dialog.getByLabel("Class for GND")).toHaveCount(0);
  await dialog.getByLabel("Class for SENSE").selectOption({ label: "Signal" });
  await expect(apply).toBeEnabled();
  await expect(apply).toBeInViewport();
  if (process.env.TIARA_PCB_SCREENSHOTS)
  {
    await page.mouse.move(8, 8);
    await dialog.screenshot({ path: process.env.TIARA_PCB_SCREENSHOTS + "/pcb-net-editor-small.png" });
  }
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(board.getByText("1 copper layer · 0.25 mm grid")).toBeVisible();
  expect(await calls(page)).toEqual(previous);
});

test("back copper uses plated endpoints, snaps bends to the active grid and preserves existing layers", async ({ page }) =>
{
  const board = await loadTemplate(page);
  await board.getByRole("button", { name: "OK" }).click();
  const pad = (part: string, number: number) => board.locator('[data-package="' + part + '"] [data-pad="' + number + '"]');
  await board.getByRole("button", { name: "Back", exact: true }).click();
  await board.getByRole("button", { name: "Route", exact: true }).click();
  await pad("R1", 1).click();
  await expect(board.getByRole("status")).toContainText("through-hole");
  await pad("J1", 2).click();
  await page.keyboard.press("F4");
  await expect(page.getByRole("dialog", { name: "Net Editor" })).toHaveCount(0);
  await expect(board.getByRole("button", { name: "Front" })).toBeDisabled();
  const bend = await board.locator(".pcb-svg").evaluate(node =>
  {
    const world = (node as SVGSVGElement).getScreenCTM()!;
    const point = new DOMPoint(24.34, 20.14).matrixTransform(world);
    return { x: point.x, y: point.y };
  });
  await page.mouse.click(bend.x, bend.y);
  await pad("J2", 2).click();
  await expect(board.locator('[data-layer="back"]')).toHaveCount(1);
  await expect(board.getByText("1 track", { exact: true })).toBeVisible();
  expect((await calls(page)).at(-1)).toMatchObject({ kind: "edit", edit: {
    kind: "routeOn", net: "GND", layer: "back", points: [[5, 14], [24.5, 20], [45, 14]],
  } });
  await board.getByLabel("Highlight net").selectOption("");
  if (process.env.TIARA_PCB_SCREENSHOTS)
  {
    await page.mouse.move(8, 8);
    await board.screenshot({ path: process.env.TIARA_PCB_SCREENSHOTS + "/pcb-back.png" });
  }
  await page.keyboard.press("F4");
  const dialog = page.getByRole("dialog", { name: "Net Editor", exact: true });
  await dialog.getByLabel("Copper layers").selectOption("1");
  await expect(dialog.getByRole("alert")).toContainText("Remove back tracks");
  await expect(dialog.getByRole("button", { name: "Apply" })).toBeDisabled();
});

test("the built-in router defaults to a highlighted net and applies only selected routes", async ({ page }) =>
{
  const { board, button } = await openBoard(page, "topola");
  await board.getByLabel("Highlight net").selectOption("SENSE");
  await button("Auto-route").click();
  const plan = page.getByRole("dialog", { name: "Auto-route · Route nets" });
  await expect(plan.getByLabel("SENSE")).toBeChecked();
  await expect(plan.getByLabel("VIN")).not.toBeChecked();
  await plan.getByLabel("Routing layer").selectOption("back");
  await expect(plan.getByLabel("SENSE")).toHaveCount(0);
  await expect(plan.getByRole("button", { name: "Preview routes" })).toBeDisabled();
  await plan.getByLabel("Routing layer").selectOption("front");
  await plan.getByLabel("VIN").check();
  if (process.env.TIARA_PCB_SCREENSHOTS)
  {
    await page.mouse.move(8, 8);
    await plan.screenshot({ path: process.env.TIARA_PCB_SCREENSHOTS + "/pcb-route-plan.png" });
  }
  await plan.getByRole("button", { name: "Preview routes" }).click();
  await expect(board.locator("[data-proposed-track]")).toHaveCount(3);
  expect((await calls(page)).at(-1)).toMatchObject({ kind: "previewRoutes", nets: ["SENSE", "VIN"], layer: "front" });
  const preview = board.getByRole("region", { name: "Auto-route preview" });
  await preview.getByRole("button", { name: "Clear", exact: true }).click();
  await expect(button("Apply")).toBeDisabled();
  await preview.getByLabel("SENSE", { exact: true }).check();
  await expect(board.locator("[data-proposed-track]")).toHaveCount(2);
  await expect(preview.getByText(/recheck the selected subset/)).toBeVisible();
  await button("Apply").click();
  await expect(board.locator("[data-track]")).toHaveCount(2);
  expect((await calls(page)).at(-1)).toMatchObject({ kind: "acceptRoutes", nets: ["SENSE"] });
  await expect(board.locator('[data-track][data-net="SENSE"]')).toHaveCount(2);
  await button("Undo").click();
  await expect(board.locator("[data-track]")).toHaveCount(0);
});

test("Topola previews routes without committing them, applies as one edit and supports undo", async ({ page }) =>
{
  const { board, button, topola, preview } = await openBoard(page, "topola");
  await topola.click();
  await page.getByRole("button", { name: "Preview routes" }).click();
  await expect(preview).toBeVisible();
  const before = await calls(page);
  expect(before.at(-1)).toEqual({ kind: "topola", layer: "front", session: "board-4", revision: 2, nets: ["GND", "SENSE", "VIN"] });
  await expect(board.locator("[data-proposed-track]")).toHaveCount(5);
  await expect(board.locator("[data-track]")).toHaveCount(0);
  await expect(preview.locator("dd")).toHaveText(["5", "3", /[\d.]+ mm/]);
  await expect(preview.getByText("No reported problems.")).toBeVisible();
  await expect(board.getByRole("heading", { name: /Unsaved/ })).toHaveCount(0);
  for (const name of ["Save", "Net Editor…", "Route", "Auto-route", "Undo", "Export KiCad…"])
  {
    await expect(button(name)).toBeDisabled();
  }
  await page.keyboard.press("F4");
  await page.keyboard.press("Control+s");
  await page.keyboard.press("Control+z");
  await expect(page.getByRole("dialog", { name: "Net Editor" })).toHaveCount(0);
  await board.locator('[data-package="J1"] [data-pad="1"]').click();
  if (process.env.TIARA_PCB_SCREENSHOTS)
  {
    await page.mouse.move(8, 8);
    await board.screenshot({ path: process.env.TIARA_PCB_SCREENSHOTS + "/pcb-topola.png" });
  }
  await preview.getByLabel("Highlight proposed net").selectOption("GND");
  await expect(board.locator(".pcb-pad.highlight")).toHaveCount(3);
  expect(await calls(page)).toEqual(before);
  await button("Apply").click();
  await expect(preview).toHaveCount(0);
  expect((await calls(page)).at(-1)).toEqual({ kind: "acceptRoutes", session: "board-4", revision: 3, nets: ["GND", "SENSE", "VIN"] });
  await expect(board.locator("[data-track]")).toHaveCount(5);
  await expect(board.locator("[data-proposed-track]")).toHaveCount(0);
  await expect(topola).toBeDisabled();
  await expect(button("Auto-route")).toBeEnabled();
  await button("Undo").click();
  await expect(board.locator("[data-track]")).toHaveCount(0);
  await expect(topola).toBeEnabled();
});

test("back Topola preview preserves front tracks and discards with Escape or Discard", async ({ page }) =>
{
  const { board, button, topola, preview } = await openBoard(page, "topola-back");
  await expect(topola).toBeDisabled();
  await expect(board.getByText(/Topola needs an empty routing face/)).toBeVisible();
  await button("Back").click();
  for (const discard of [() => page.keyboard.press("Escape"), () => button("Discard").click()])
  {
    await topola.click();
    const plan = page.getByRole("dialog", { name: "Topola · Route nets" });
    await plan.getByLabel("Routing layer").selectOption("front");
    await expect(plan.getByRole("button", { name: "Preview routes" })).toBeDisabled();
    await plan.getByLabel("Routing layer").selectOption("back");
    await plan.getByRole("button", { name: "Preview routes" }).click();
    await expect(preview.getByText("VIN and SENSE remain unrouted.")).toBeVisible();
    await expect(preview.locator("dd").last()).toHaveText((30 + 2 * Math.hypot(5, 5)).toFixed(3) + " mm");
    expect((await calls(page)).at(-1)).toMatchObject({ kind: "topola", layer: "back", nets: ["GND"] });
    await expect(board.locator("[data-proposed-track]")).toHaveCount(1);
    await expect(board.locator('[data-track][data-layer="front"]')).toHaveCount(1);
    await discard();
    await expect(preview).toHaveCount(0);
    expect((await calls(page)).at(-1)?.kind).toBe("discardRoutes");
    await expect(board.locator("[data-track]")).toHaveCount(1);
    await expect(button("Undo")).toBeDisabled();
  }
});

test("Topola refusal leaves manual routing and project state intact", async ({ page }) =>
{
  const { board, button, topola, preview } = await openBoard(page, "topola-error");
  await button("Unplace").click();
  await expect(topola).toBeDisabled();
  await button("Undo").click();
  await button("Route").click();
  await board.locator('[data-package="R1"] [data-pad="1"]').click();
  await expect(topola).toBeDisabled();
  await page.keyboard.press("Escape");
  await topola.click();
  await page.getByRole("button", { name: "Preview routes" }).click();
  await expect(page.getByRole("alert")).toContainText("Clearance violation");
  await page.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(preview).toHaveCount(0);
  await expect(board.locator("[data-track]")).toHaveCount(0);
  await expect(button("Redo")).toBeEnabled();
  await routeAll(page);
  await expect(board.locator("[data-track]")).toHaveCount(5);
});

test("closing a dirty board discards a pending Topola preview before the save prompt", async ({ page }) =>
{
  const { board, button, topola, preview } = await openBoard(page, "topola");
  await button("Rotate 90°").click();
  await topola.click();
  await page.getByRole("button", { name: "Preview routes" }).click();
  await expect(preview).toBeVisible();
  await page.getByRole("button", { name: "Close PCB Design" }).click();
  const prompt = page.getByRole("dialog", { name: "Save PCB changes?" });
  await prompt.getByRole("button", { name: "Cancel" }).click();
  await expect(preview).toHaveCount(0);
  await expect(board.locator("[data-track]")).toHaveCount(0);
  await expect(button("Undo")).toBeEnabled();
  expect((await calls(page)).at(-1)?.kind).toBe("discardRoutes");
});

for (const scenario of ["ready", "topola-limit"] as const)
{
  test("Topola explains why routing is unavailable for " + scenario, async ({ page }) =>
  {
    const { button, topola } = await openBoard(page, scenario);
    await expect(topola).toBeDisabled();
    await expect(topola).toHaveAttribute("title", scenario === "ready" ? /TIARA_TOPOLA/ : /1,024 pads/);
    await expect(button("Auto-route")).toBeEnabled();
    expect((await calls(page)).some(action => action.kind === "topola")).toBe(false);
  });
}

for (const scenario of ["empty", "macro", "stale"] as const)
{
  test("PCB Design protects schematic ownership: " + scenario, async ({ page }) =>
  {
    const dialog = await setup(page, scenario);
    if (scenario === "stale")
    {
      await page.keyboard.press("Control+Shift+p");
      await expect(page.getByRole("alert")).toContainText("active sheet changed");
    }
    else
    {
      await expect(await menu(page)).toBeDisabled();
      await page.keyboard.press("Escape");
      await page.keyboard.press("Control+Shift+p");
      expect(await calls(page)).toEqual([]);
    }
    await expect(dialog).toHaveCount(0);
  });
}
