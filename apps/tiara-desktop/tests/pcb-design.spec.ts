import { expect, test, type Page } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import { emptyAnalysis } from "../src/analysis";
import type { Action, Land, Layout, Package, PcbView, Point, Track } from "../src/pcb-design/types";
import { mockTauri } from "./fixtures/tauri";

function fixture(): Layout
{
  const header = "Connector:Header_1x02";
  function part(reference: string, value: string, at: Point, nets: [string, string], rotation = 0): Package
  {
    const through = reference.startsWith("J");
    const pads: Land[] = nets.map((net, i) => ({
      number: String(i + 1), net, angle: 0, at: [through ? 0 : (i ? 2 : -2), through ? 4 * i : 0],
      shape: through ? i ? "circle" : "rect" : "roundrect", radius: through ? null : 0.25,
      size: through ? [2.4, 2.4] : [1.7, 2], drill: through ? [1, 1] : null,
      kind: through ? "thru_hole" : "smd", layers: through ? ["*.Cu", "*.Mask"] : ["F.Cu", "F.Mask"],
    }));
    return { reference, value, at, pads, rotation, footprint: through ? header : "Passive:R_1206" };
  }
  return { width: 50.8, height: 25.4, tracks: [], parts: [
    part("J1", "Input", [5, 10], ["VIN", "GND"]),
    part("R1", "10k", [16, 8], ["VIN", "SENSE"]),
    part("R2", "4.7k", [30, 13], ["SENSE", "GND"], 90),
    part("J2", "Output", [45, 10], ["SENSE", "GND"]),
  ] };
}

async function setup(page: Page, scenario: "ready" | "macro" | "empty" | "stale" = "ready")
{
  const layout = fixture();
  const routes: Track[] = [
    { net: "VIN", width: 0.25, points: [[5, 10], [10, 10], [12, 8], [14, 8]] },
    { net: "SENSE", width: 0.25, points: [[18, 8], [24, 8], [27, 11], [30, 11]] },
    { net: "SENSE", width: 0.25, points: [[30, 11], [38, 11], [39, 10], [45, 10]] },
    { net: "GND", width: 0.25, points: [[5, 14], [9, 18], [27, 18], [30, 15]] },
    { net: "GND", width: 0.25, points: [[30, 15], [33, 18], [41, 18], [45, 14]] },
  ];
  const view: PcbView = {
    session: "board-4", revision: 1, name: "Sensor divider", layout: null,
    setup: { width: 60, height: 32, unit: "mm", template: false, autoPlace: true, autoRoute: false },
    template: null, dirty: false, canUndo: false, canRedo: false, message: null, issues: [],
    projects: [{ name: "Legacy.tpc", matching: false, format: "tpc" }, { name: "Sensor.tiara-pcb", matching: true, format: "tiara" }],
    footprints: [{ name: "Connector:Header_1x02", ready: true }, { name: "Passive:R_1206", ready: false }],
  };
  await mockTauri(page, ({ empty, scenario, state, analysis, layout, routes }) =>
  {
    const document = { ...empty, name: "Sensor divider.tsm", documentId: "sensor", interactiveOwner: "sensor:[]",
      modified: true, selected: [1], macroDepth: scenario === "macro" ? 1 : 0, parts: scenario === "empty" ? [] :
        [1, 2].map(id => ({ id, kind: "R", label: "R" + id, value: id === 1 ? "10k" : "4.7k", at: { x: 14, y: 8 * id },
          rotation: "None", mirrored: false, hidden: false, locked: false,
          pins: [{ name: "1", offset: { x: -3, y: 0 } }, { name: "2", offset: { x: 3, y: 0 } }] })) };
    const calls: Action[] = [];
    let cancelled = false;
    const past: Layout[] = [], future: Layout[] = [];
    Object.assign(window, { isTauri: true, pcbCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { action: Action }) =>
      {
        if (command === "analysis_status") { return analysis; }
        if (command === "interactive_status")
        {
          return { owner: document.interactiveOwner, epoch: "1", mode: "dc", running: false, busy: false, analysis };
        }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "symbol_libraries") { return []; }
        if (command === "snapshot") { return structuredClone(document); }
        if (command === "edit" || command === "save_document") { throw new Error("Schematic changed"); }
        if (command !== "pcb_design") { return null; }
        const action = args.action;
        calls.push(action);
        if (action.kind === "open")
        {
          if (scenario === "stale" || action.owner !== document.interactiveOwner) { throw new Error("The active sheet changed."); }
          return structuredClone(state);
        }
        if (action.revision !== state.revision || action.session !== state.session) { throw new Error("Wrong PCB revision"); }
        if (action.kind === "close") { return null; }
        state.message = null;
        switch (action.kind)
        {
          case "openProject":
            state.projects.unshift({ name: "Verified.tiara-pcb", format: "tiara", matching: false }); break;
          case "footprint": state.footprints.find(item => item.name === action.name)!.ready = true; break;
          case "browse": state.template = { name: "Module.tpc", width: 50.8, height: 25.4 }; break;
          case "start":
            if (action.project === 0 && state.projects[0].format === "tpc") { throw new Error("Legacy TPC placement cannot be verified."); }
            if (action.project === null && !state.footprints[1].ready) { throw new Error("Missing footprint Passive:R_1206"); }
            state.layout = structuredClone(layout);
            state.dirty = action.project === null;
            break;
          case "undo": future.push(state.layout!); state.layout = past.pop()!; break;
          case "redo": past.push(state.layout!); state.layout = future.pop()!; break;
          case "edit": {
            const edit = action.edit;
            const board = structuredClone(state.layout!);
            switch (edit.kind)
            {
              case "place": Object.assign(board.parts.find(part => part.reference === edit.reference)!, { at: edit.at, rotation: edit.rotation }); break;
              case "resize":
                if (edit.width < 47) { throw new Error("J2 would fall outside the board."); }
                board.width = edit.width; board.height = edit.height; break;
              case "autoRoute": board.tracks = structuredClone(routes); break;
              case "clearTracks": board.tracks = []; break;
              case "removeTrack": board.tracks.splice(edit.index, 1); break;
              case "route": board.tracks.push({ width: 0.25, points: edit.points, net: edit.net }); break;
              case "autoPlace": board.parts = structuredClone(layout.parts); break;
            }
            past.push(state.layout!); future.length = 0;
            state.layout = board; state.dirty = true; break;
          }
          case "save": case "saveAs":
            if (!cancelled) { cancelled = true; return structuredClone(state); }
            state.dirty = false; state.message = "Saved Sensor.tiara-pcb"; break;
          case "export": state.message = "Exported Sensor.kicad_pcb"; break;
        }
        state.revision++;
        state.canUndo = past.length > 0;
        state.canRedo = future.length > 0;
        state.issues = state.layout && state.layout.tracks.length < 5 ? ["Unrouted connections remain."] : [];
        return structuredClone(state);
      },
    } });
  }, { empty: emptySnapshot, scenario, state: view, analysis: emptyAnalysis, layout, routes });
  await page.goto("/");
  await expect(page.getByLabel("Unsaved changes")).toBeVisible();
  return page.getByRole("dialog", { name: "PCB Design" });
}

function calls(page: Page)
{
  return page.evaluate(() => (window as unknown as { pcbCalls: Action[] }).pcbCalls);
}

async function menu(page: Page)
{
  await page.getByRole("menuitem", { name: "Tools", exact: true }).click();
  await page.locator('[data-command-id="mnPCBTools"]').hover();
  return page.locator('[data-command-id="mnPCBWizard"]');
}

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
  await button("Auto-route").click();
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
  await button("Close PCB Design").click();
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
  await button("Auto-route").click();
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
