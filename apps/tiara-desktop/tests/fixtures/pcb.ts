import { expect, type Page } from "@playwright/test";
import { emptySnapshot } from "../../src/types";
import { emptyAnalysis } from "../../src/analysis";
import type { Action, Land, Layout, Package, PcbView, Point, Track } from "../../src/pcb-design/types";
import { mockTauri } from "./tauri";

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

type Scenario = "ready" | "macro" | "empty" | "stale" | "catalog" | "many" | "rules" | "tracks"
  | "topola" | "topola-error" | "topola-back" | "topola-limit" | "artwork" | "annotation" | "tabs";

export async function setup(page: Page, scenario: Scenario = "ready")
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
  if (scenario === "tracks") { layout.tracks = structuredClone(routes); }
  if (scenario === "annotation") { view.canBackAnnotate = true; }
  if (scenario === "artwork")
  {
    layout.parts[2].graphics = [
      { layer: "F.Fab", drawing: { kind: "rect", points: [[-1.6, -0.8], [1.6, 0.8]], width: 0.1, fill: false, dash: "solid" } },
      { layer: "F.SilkS", drawing: { kind: "line", points: [[-1, -1.1], [1, -1.1]], width: 0.15, fill: false, dash: "solid" } },
    ];
    layout.rules = { layers: 2, clearance: 0.2, grid: 0.25, width: 0.25, classes: [], nets: [] };
    layout.tracks = [
      ...structuredClone(routes.slice(0, 4)),
      { net: "GND", layer: "back", width: 0.25, points: [[5, 14], [9, 18], [41, 18]] },
      { net: "GND", layer: "back", width: 0.25, points: [[41, 18], [45, 14]] },
    ];
    layout.legends = [
      { text: "Front silk", layer: "frontSilk", at: [12, 3], height: 1.8, rotation: 0, mirrored: false },
      { text: "Back silk", layer: "backSilk", at: [12, 22], height: 1.8, rotation: 0, mirrored: true },
      { text: "Front assembly", layer: "frontAssembly", at: [36, 3], height: 1.5, rotation: 0, mirrored: false },
      { text: "Back assembly", layer: "backAssembly", at: [36, 22], height: 1.5, rotation: 0, mirrored: true },
    ];
  }
  if (scenario.startsWith("topola"))
  {
    view.topolaAvailable = true;
    layout.rules = { layers: 2, clearance: 0.2, grid: 0.25, width: 0.25, classes: [], nets: [] };
    if (scenario === "topola-back") { layout.tracks = [routes[3]]; }
    if (scenario === "topola-limit")
    {
      layout.parts[0].pads = Array.from({ length: 1019 }, (_, i) =>
        ({ ...layout.parts[0].pads[0], at: [i % 40, Math.floor(i / 40)], number: String(i + 1) }));
    }
  }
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
    if (scenario === "tabs") {
      document.documents = [
        { id: "sensor", name: document.name, modified: true },
        { id: "other", name: "Other.tsm", modified: false },
      ];
    }
    let cancelled = false;
    const past: Layout[] = [], future: Layout[] = [];
    Object.assign(window, { isTauri: true, pcbCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { action: Action; id?: string }) =>
      {
        if (command === "analysis_status") { return analysis; }
        if (command === "interactive_status")
        {
          return { owner: document.interactiveOwner, epoch: "1", mode: "dc", running: false, busy: false, analysis };
        }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "symbol_libraries") { return []; }
        if (command === "activate_document") {
          const tab = document.documents?.find(d => d.id === args.id);
          if (!tab) { throw new Error("Unknown schematic"); }
          Object.assign(document, { ...tab, documentId: tab.id, interactiveOwner: tab.id + ":[]" });
          return structuredClone(document);
        }
        if (command === "snapshot" || command === "dock_snapshot") { return structuredClone(document); }
        if (command === "open_gerber_layers") {
          const point = ([x, y]: Point) => ({ x, y: layout.height - y });
          const bounds = { min: { x: 0, y: 0 }, max: { x: layout.width, y: layout.height } };
          const pads = layout.parts.flatMap(p => p.pads.map(pad => ({
            kind: "flash", polarity: "dark", aperture: { kind: "circle", diameter: 2 },
            position: point(p.rotation === 90
              ? [p.at![0] - pad.at[1], p.at![1] + pad.at[0]]
              : [p.at![0] + pad.at[0], p.at![1] + pad.at[1]]),
          })));
          const tracks = routes.flatMap(r => r.points.slice(1).map((end, i) => ({
            kind: "stroke", polarity: "dark", start: point(r.points[i]), end: point(end), width: r.width,
          })));
          const edges = [[0, 0], [layout.width, 0], [layout.width, layout.height], [0, layout.height], [0, 0]] as Point[];
          return { session: "sensor-fab", layers: [
            { name: "Sensor-F_Cu.gbr", geometry: { bounds, primitives: [...tracks, ...pads] } },
            { name: "Sensor-Edge_Cuts.gbr", geometry: { bounds, primitives: edges.slice(1).map((end, i) => ({
              kind: "stroke", polarity: "dark", start: point(edges[i]), end: point(end), width: 0.15,
            })) } },
          ] };
        }
        if (command === "edit" || command === "save_document") { throw new Error("Schematic changed"); }
        if (command !== "pcb_design") { return null; }
        if (document.documentId !== "sensor") { throw new Error("Wrong PCB owner"); }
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
          case "previewForward":
            state.forward = {
              name: state.projects[action.project].name, added: [], removed: [], footprints: [],
              values: [{ reference: "R1", before: "6.8k", after: "10k" }],
              pads: [{ reference: "J2", number: "1", before: "VIN", after: "SENSE" }],
              renamedNets: [], removedTracks: [2], removedRules: [],
              removedCopper: [{ net: "VIN", layer: "front", start: [5, 10], end: [45, 10], width: 0.25 }],
            };
            break;
          case "discardForward": state.forward = null; break;
          case "applyForward": state.forward = null; state.layout = structuredClone(layout); state.dirty = true; break;
          case "backAnnotate":
            if (!cancelled) { cancelled = true; return structuredClone(state); }
            state.message = "Created Sensor-renamed.ban and Sensor-renamed.tiara-pcb.";
            break;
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
          case "previewRoutes": case "topola": {
            if (scenario === "topola-error" && action.kind === "topola") { throw new Error("Topola routing rejected. Clearance violation."); }
            const candidates: Track[] = action.layer === "back"
              ? [{ layer: "back", net: "GND", points: [[5, 14], [10, 19], [40, 19], [45, 14]], width: 0.25 }]
              : structuredClone(routes);
            const tracks = candidates.filter(track => action.nets.includes(track.net));
            if (!tracks.length) { throw new Error("No connections could be routed."); }
            let length = 0;
            for (const { points } of tracks)
            {
              for (let i = 1; i < points.length; i++)
              {
                length += Math.hypot(points[i][0] - points[i - 1][0], points[i][1] - points[i - 1][1]);
              }
            }
            state.proposal = {
              tracks, layer: action.layer, length, nets: new Set(tracks.map(track => track.net)).size,
              engine: action.kind === "topola" ? "topola" : "builtin",
              issues: action.layer === "back" ? ["VIN and SENSE remain unrouted."]
                : tracks.length < routes.length ? ["Unrouted connections remain."] : [],
            };
            break;
          }
          case "discardRoutes": state.proposal = null; break;
          case "acceptRoutes":
            past.push(state.layout!); future.length = 0;
            state.layout = { ...state.layout!, tracks: [...state.layout!.tracks, ...state.proposal!.tracks.filter(t => action.nets.includes(t.net))] };
            state.proposal = null;
            state.dirty = true;
            break;
          case "edit": {
            const edit = action.edit;
            const board = structuredClone(state.layout!);
            switch (edit.kind)
            {
              case "legend":
                if (!edit.legend.text.trim() || edit.legend.at[0] > board.width || edit.legend.at[1] > board.height)
                {
                  throw new Error("Invalid board text or position.");
                }
                board.legends ??= [];
                board.legends[edit.index ?? board.legends.length] = edit.legend;
                break;
              case "removeLegend": board.legends!.splice(edit.index, 1); break;
              case "place": Object.assign(board.parts.find(part => part.reference === edit.reference)!, { at: edit.at, rotation: edit.rotation }); break;
              case "resize":
                if (edit.width < 47) { throw new Error("J2 would fall outside the board."); }
                board.width = edit.width; board.height = edit.height; break;
              case "autoRoute": board.tracks = structuredClone(routes); break;
              case "reshape":
                if (edit.points[1][0] === 13.75) { throw new Error("Track violates clearance."); }
                board.tracks[edit.index].points = edit.points;
                break;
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
  return page.getByRole("region", { name: "PCB Design" });
}

export function calls(page: Page)
{
  return page.evaluate(() => (window as unknown as { pcbCalls: Action[] }).pcbCalls);
}

export async function openBoard(page: Page, scenario: Scenario)
{
  const board = await setup(page, scenario);
  const button = (name: string) => board.getByRole("button", { name, exact: true });
  await page.keyboard.press("Control+Shift+p");
  await board.getByLabel("Modify existing project").check();
  await button("OK").click();
  await expect(board.locator(".pcb-svg")).toBeVisible();
  return { board, button, topola: button("Topola…"), preview: board.getByRole("region", { name: "Topola preview" }) };
}
