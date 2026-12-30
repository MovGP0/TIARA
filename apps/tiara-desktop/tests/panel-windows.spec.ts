import { expect, test, type Page } from "@playwright/test";
import { calls, openBoard, setup } from "./fixtures/pcb";
import { mockTauri } from "./fixtures/tauri";

// Two complete workbench pages may load concurrently in the development server.
test.setTimeout(40_000);

type Panel = "pcb" | "gerber";
interface Call { name: string; args: Record<string, unknown> }
const tab = (page: Page, id: Panel) => page.locator(`[data-dock-tab="${id}"]`).getByRole("tab");
const viewer = (page: Page) => page.getByRole("region", { name: "Gerber Viewer" });
const board = (page: Page) => page.getByRole("region", { name: "PCB Design" });
const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const events = (page: Page): Promise<Call[]> => page.evaluate(() => Reflect.get(window, "panelEvents"));
const emit = (page: Page, event: string, payload: Panel) => page.evaluate(({ event, payload }) =>
  Reflect.get(window, "__TAURI_INTERNALS__").invoke("plugin:event|emit", { event, payload }), { event, payload });

// Keep the owning circuit fixture's revision checks and undo history. Only window
// creation and destruction are simulated. The React roots share the real channel.
async function move(page: Page, id: Panel, reject = false)
{
  await page.evaluate(reject => {
    const native = Reflect.get(window, "__TAURI_INTERNALS__");
    const invoke = native.invoke;
    const history: Call[] = [];
    Reflect.set(window, "panelEvents", history);
    native.invoke = async (name: string, args: Record<string, unknown>) => {
      if (["dock_open", "dock_done", "close_gerber_layers", "export_gerber_layer"].includes(name))
      {
        history.push({ name, args });
        if (reject && name === "dock_open") { throw new Error("Cannot create panel window."); }
        if (name === "export_gerber_layer") { return "Sensor-copy.gbr"; }
      }
      return invoke(name, args);
    };
  }, reject);
  await tab(page, id).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Move to new window" }).click();
  await expect.poll(() => events(page)).toContainEqual({ name: "dock_open", args: expect.objectContaining({
    id, panelDockId: expect.stringMatching(/^[a-f0-9]{32}$/), panelSession: id === "pcb" ? "board-4" : "sensor-fab",
  }) });
}

async function detach(page: Page, id: Panel)
{
  await move(page, id);
  const panelDockId = (await events(page)).find(call => call.name === "dock_open")!.args.panelDockId;
  const child = await page.context().newPage();
  await mockTauri(child, id => {
    const history: Call[] = [];
    Object.assign(window, { isTauri: true, panelEvents: history, __TAURI_INTERNALS__: {
      metadata: { currentWindow: { label: "dock-" + id } },
      invoke: async (name: string, args: Record<string, unknown>) => {
        history.push({ name, args });
        if (name !== "dock_done") { throw new Error("Unexpected native command in child window " + name); }
      },
    } });
  }, id);
  await child.goto(`/index.html?detached=${id}&panelDockId=${panelDockId}`);
  const ready = { name: "dock_done", args: { id, panelDockId, ready: true } };
  await expect.poll(() => events(child), { timeout: 10_000 }).toEqual([ready]);
  await expect(tab(page, id)).toHaveCount(0);

  async function destroy()
  {
    await expect.poll(() => events(child)).toEqual([ready, { name: "dock_done", args: { id, panelDockId } }]);
    await child.close();
    await emit(page, "tiara:dock-return", id);
    await expect(tab(page, id)).toHaveAttribute("aria-selected", "true");
  }
  return { child, destroy };
}

test("PCB edits in a detached window use the original session, revision and undo history", async ({ page }) => {
  const { board: main, button: edit } = await openBoard(page, "tracks");
  await edit("Clear tracks").click();
  await edit("Zoom in").click();
  const camera = await main.locator(".pcb-svg").getAttribute("viewBox");
  const { child, destroy } = await detach(page, "pcb");
  const detached = board(child);
  await expect(detached.locator(".pcb-svg")).toHaveAttribute("viewBox", camera!);
  await expect(detached.getByText("Unsaved", { exact: true })).toBeVisible();
  await button(child, "Undo").click();
  await expect(detached.locator("[data-track]")).toHaveCount(5);
  await button(child, "Redo").click();
  await expect(detached.locator("[data-track]")).toHaveCount(0);
  await button(child, "Dock back").click();
  await destroy();
  await expect(tab(page, "pcb").getByLabel("Unsaved changes")).toBeVisible();
  await expect(main.locator(".pcb-svg")).toHaveAttribute("viewBox", camera!);
  await edit("Undo").click();
  await expect(main.locator("[data-track]")).toHaveCount(5);
  expect((await calls(page)).slice(3)).toEqual(["undo", "redo", "undo"].map((kind, i) =>
    ({ kind, session: "board-4", revision: 3 + i })));
});

test("application exit returns the dirty PCB before asking whether to save it", async ({ page }) => {
  const { button: edit } = await openBoard(page, "tracks");
  await edit("Clear tracks").click();
  const { child, destroy } = await detach(page, "pcb");
  const confirm = page.getByRole("dialog", { name: "Save PCB changes?" });
  await emit(page, "tiara:pcb-close-before-exit", "pcb");
  await expect.poll(async () => (await events(page)).at(-1)).toMatchObject({ name: "dock_done", args: { id: "pcb" } });
  await expect(confirm).toHaveCount(0);
  await emit(child, "tiara:dock-close", "pcb");
  await destroy();
  await expect(confirm).toBeVisible();
  expect((await calls(page)).map(action => action.kind)).toEqual(["open", "start", "edit"]);
  await confirm.getByRole("button", { name: "Discard" }).click();
  await expect(tab(page, "pcb")).toHaveCount(0);
  expect((await calls(page)).at(-1)).toEqual({ kind: "close", session: "board-4", revision: 3 });
});

test("native window close returns an unfinished manual route including the last typed bend", async ({ page }) => {
  const { board: main, button: edit } = await openBoard(page, "topola");
  await edit("Back").click();
  await edit("Route").click();
  await main.getByLabel("Start pad").selectOption({ label: "J1.2 · GND · 5.000, 14.000 mm" });
  await edit("Start track").click();
  await main.getByLabel("Bend X (mm)").fill("9.127");
  await main.getByLabel("End pad").selectOption({ label: "J2.2 · GND · 45.000, 14.000 mm" });
  const { child, destroy } = await detach(page, "pcb");
  const detached = board(child);
  await expect(button(child, "Back")).toHaveAttribute("aria-pressed", "true");
  await expect(detached.getByLabel("Bend X (mm)")).toHaveValue("9.127");
  await detached.getByLabel("Bend Y (mm)").fill("17.5");
  await emit(child, "tiara:dock-close", "pcb");
  await destroy();
  await expect(main.getByLabel("Bend Y (mm)")).toHaveValue("17.5");
  await edit("Add bend").click();
  await edit("Finish track").click();
  await expect(main.locator("[data-track]")).toHaveCount(1);
  expect((await calls(page)).slice(2)).toEqual([{ kind: "edit", session: "board-4", revision: 2,
    edit: { kind: "routeOn", net: "GND", points: [[5, 14], [9.127, 17.5], [45, 14]], layer: "back" } }]);
});

test("a detached wizard redocks on Escape without closing the project", async ({ page }) => {
  const main = await setup(page);
  await page.keyboard.press("Control+Shift+p");
  await main.getByLabel("Board width").fill("84");
  const { child, destroy } = await detach(page, "pcb");
  await expect(board(child).getByLabel("Board width")).toHaveValue("84");
  await board(child).getByLabel("Board height").fill("43");
  await child.keyboard.press("Escape");
  await destroy();
  await expect(main.getByLabel("Board height")).toHaveValue("43");
  expect(await calls(page)).toEqual([{ kind: "open", owner: "sensor:[]" }]);
});

test("Gerber layer selection, camera and export return to the session that opened the artwork", async ({ page }) => {
  await openBoard(page, "tracks");
  await button(page, "Open Gerber…").click();
  const main = viewer(page);
  await main.getByLabel("Sensor-Edge_Cuts.gbr", { exact: true }).uncheck();
  await main.getByRole("button", { name: "Zoom in" }).click();
  await main.getByLabel("Layer to export").selectOption("1");
  const { child, destroy } = await detach(page, "gerber");
  const detached = viewer(child);
  await expect(detached.getByLabel("Zoom", { exact: true })).toHaveText("125%");
  await expect(detached.getByLabel("Sensor-Edge_Cuts.gbr", { exact: true })).not.toBeChecked();
  await expect(detached.getByLabel("Layer to export")).toHaveValue("1");
  await button(child, "Export Gerber…").click();
  await button(child, "Export…").click();
  await expect(detached.getByRole("status", { name: "Export result" })).toContainText("Sensor-copy.gbr");
  await button(child, "Zoom in").click();
  await button(child, "Show all").click();
  await button(child, "Dock back").click();
  await destroy();
  await expect(main.getByLabel("Zoom", { exact: true })).toHaveText("156%");
  await expect(main.getByLabel("Sensor-Edge_Cuts.gbr", { exact: true })).toBeChecked();
  await expect(main.getByRole("status", { name: "Export result" })).toContainText("Sensor-copy.gbr");
  expect((await events(page)).slice(1)).toEqual([{ name: "export_gerber_layer", args: { session: "sensor-fab", index: 1 } }]);
  await main.getByRole("button", { name: "Close", exact: true }).click();
  await expect.poll(async () => (await events(page)).at(-1)).toEqual({ name: "close_gerber_layers", args: { session: "sensor-fab" } });
});

test("a detached viewer opens source in the main window and follows valid changes", async ({ page }) => {
  await openBoard(page, "tracks");
  await button(page, "Open Gerber…").click();
  await page.evaluate(() => {
    const native = Reflect.get(window, "__TAURI_INTERNALS__");
    const invoke = native.invoke;
    native.invoke = async (command: string, args: Record<string, unknown>) => {
      if (command === "read_gerber_source") { return { text: "G04 test*", revision: 0 }; }
      if (command === "set_gerber_dirty") { return; }
      if (command === "update_gerber_source") {
        return { revision: 1, geometry: {
          bounds: { min: { x: 0, y: 0 }, max: { x: 80, y: 42 } },
          primitives: [{ kind: "stroke", polarity: "dark", start: { x: 1, y: 1 }, end: { x: 79, y: 41 }, width: 2 }],
        } };
      }
      return invoke(command, args);
    };
  });
  const { child, destroy } = await detach(page, "gerber");
  await button(child, "Edit source Sensor-F_Cu.gbr").click();
  const source = page.getByRole("textbox", { name: "Source of Sensor-F_Cu.gbr" });
  await source.fill("G04 modified*");
  await expect(viewer(child).getByLabel("Artwork extent")).toContainText("80.000");
  await button(child, "Dock back").click();
  await destroy();
  await expect(viewer(page).getByLabel("Artwork extent")).toContainText("80.000");
  await page.locator('[data-dock-tab="gerber-source-0"]').getByRole("tab").click();
  await expect(source).toHaveValue("G04 modified*");
});

test("changed net selections follow an unapplied routing preview across both windows", async ({ page }) => {
  const { topola, preview } = await openBoard(page, "topola");
  await topola.click();
  await button(page, "Preview routes").click();
  await preview.getByRole("checkbox", { name: "VIN" }).uncheck();
  const { child, destroy } = await detach(page, "pcb");
  await expect(board(child).getByRole("checkbox", { name: "VIN" })).not.toBeChecked();
  await board(child).getByRole("checkbox", { name: "SENSE" }).uncheck();
  await child.keyboard.press("Control+w");
  await destroy();
  await expect(preview.getByRole("checkbox", { name: "VIN" })).not.toBeChecked();
  await expect(preview.getByRole("checkbox", { name: "SENSE" })).not.toBeChecked();
  await preview.getByRole("button", { name: "Apply" }).click();
  await expect.poll(async () => (await calls(page)).at(-1)).toEqual({
    kind: "acceptRoutes", session: "board-4", revision: 3, nets: ["GND"],
  });
});

test("rejecting window creation preserves the chosen nets and the pending routing proposal", async ({ page }) => {
  const { topola, preview } = await openBoard(page, "topola");
  await topola.click();
  await button(page, "Preview routes").click();
  await preview.getByRole("checkbox", { name: "VIN" }).uncheck();
  await move(page, "pcb", true);
  await expect(page.getByRole("alert")).toContainText("Cannot create panel window.");
  await tab(page, "pcb").click();
  await expect(preview.getByRole("checkbox", { name: "VIN" })).not.toBeChecked();
  await preview.getByRole("button", { name: "Apply" }).click();
  await expect.poll(async () => (await calls(page)).at(-1)).toEqual({
    kind: "acceptRoutes", session: "board-4", revision: 3, nets: ["GND", "SENSE"],
  });
});
