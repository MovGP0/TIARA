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

async function setup(page: Page, scenario: "ready" | "macro" | "empty" | "stale" | "catalog" | "many" | "rules" = "ready")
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
  if (scenario === "catalog" || scenario === "many")
  {
    view.footprints = [
      { name:"R_0805",ready:true,source:"User catalog · Workshop.fpl · record 0",choices:[
        {id:8,label:"User catalog · Workshop.fpl · record 0"},
        {id:21,label:"Installation · PACKAGE.FPL · record 14"},
      ]},
      { name:"DIP8",ready:false,issue:"Multiple FPL records match DIP8. Choose a footprint record.",choices:[
        {id:0,label:"User catalog · IC.fpl · record 9"},
        {id:14,label:"Installation · IC.FPL · record 21"},
      ]},
      { name:"HEADER_2",ready:true,source:"Installation · PACKAGE.FPL · record 38" },
      { name:"JST_2",ready:false,issue:"No footprint matches JST_2." },
    ];
    if (scenario === "many")
    {
      view.footprints.push({name:"Broken",ready:false,issue:"The FPL record has a duplicate pad number."});
      for (let i=0; i<80; i++)
      {
        view.footprints.push({name:"Header_"+i,ready:true,source:"Session · Headers.fpl · record "+i});
      }
    }
  }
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
          case "footprint": {
            const item = state.footprints.find(item => item.name === action.name)!;
            if (item.issue) { item.issue = null; item.source = item.name+".kicad_mod"; }
            item.ready = true;
            break;
          }
          case "selectFootprint": {
            const item = state.footprints.find(item => item.name === action.name)!;
            const record = item.choices?.find(choice => choice.id === action.id);
            if (!record || action.id===14) { throw new Error("Footprint record changed."); }
            item.ready = true; item.issue = null; item.source = record.label;
            break;
          }
          case "browse":
            state.template = scenario === "rules" ? {
              name: "Sensor.tiaratemplate", width: 50.8, height: 25.4, autoPlace: true, autoRoute: true,
              rules: { layers: 2, clearance: 0.254, grid: 0.5, width: 0.3175, classes: [{ name: "Power", width: 0.635 }], nets: [] },
            } : { name: "Module.tpc", width: 50.8, height: 25.4 };
            break;
          case "start":
            if (action.project === 0 && state.projects[0].format === "tpc") { throw new Error("Legacy TPC placement cannot be verified."); }
            if (action.project === null && !state.footprints[1].ready) { throw new Error("Missing footprint Passive:R_1206"); }
            state.layout = structuredClone(layout);
            if (action.template && state.template?.rules) { state.layout.rules = structuredClone(state.template.rules); }
            if (scenario==="catalog")
            {
              const fromCatalog = state.footprints[0].source?.includes("Workshop");
              Object.assign(state.layout.parts[1], {footprint:"R_0805",fpl:fromCatalog
                ? {origin:"catalog",library:"Workshop.fpl",record:0}
                : {origin:"installation",library:"PACKAGE.FPL",record:14}});
            }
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
              case "routeOn": board.tracks.push({ width: board.rules!.width, points: edit.points, net: edit.net, layer: edit.layer }); break;
              case "rules":
                board.rules = edit.rules;
                if (edit.resize)
                {
                  for (const track of board.tracks)
                  {
                    const rule = edit.rules.nets.find(item => item.net === track.net);
                    track.width = rule?.width ?? edit.rules.classes.find(c => c.name === rule?.class)?.width ?? edit.rules.width;
                  }
                }
                break;
              case "autoPlace": board.parts = structuredClone(layout.parts); break;
            }
            past.push(state.layout!); future.length = 0;
            state.layout = board; state.dirty = true; break;
          }
          case "save": case "saveAs":
            if (!cancelled) { cancelled = true; return structuredClone(state); }
            state.dirty = false; state.message = "Saved Sensor.tiara-pcb"; break;
          case "export": state.message = "Exported Sensor.kicad_pcb"; break;
          case "saveTemplate":
            if (!cancelled) { cancelled = true; return structuredClone(state); }
            state.message = "Saved Sensor.tiaratemplate"; break;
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
  await board.getByRole("button", { name: "Auto-route" }).click();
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
