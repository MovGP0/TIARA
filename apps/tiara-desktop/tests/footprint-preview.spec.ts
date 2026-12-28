import { test, expect } from "@playwright/test";
import { join } from "node:path";
import { mockTauri } from "./fixtures/tauri";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot } from "../src/types";
import { padView, placed } from "../src/parts/footprintDrawing";
import type { Geometry, Land } from "../src/parts/footprintDrawing";
import type { Footprint } from "../src/parts/types";

const footprint:Footprint = {
  name:"Test",layer:"F.Cu",fields:[],models:[],tags:"",description:"",
  pads:[
    {number:"1",shape:"roundrect",kind:"thru_hole",position_mm:[1,2],angle:180,size_mm:[2,4],drill_mm:[1,2],
      corner_radius_mm:0.25,has_shape_overrides:true,offset_mm:[0.1,0],layers:["*.Cu","*.Mask","F.Paste"]},
    {number:"2",shape:"custom",kind:"smd",position_mm:[-3,1],angle:90,size_mm:[1,1],drill_mm:null,layers:["F.Cu"]},
  ],
};
const base:Land = {mask:0.1,paste:[-0.1,-0.2],chamfer:[],chamfer_ratio:0,delta:[0,0],anchor:null,primitives:[],stacked:false};
const geometry:Geometry = {
  translate:[10,20],rotate:90,scale:[1,1],groups:[{name:"Contacts",members:2}],warnings:[],
  pads:[{...base,chamfer:["top_right"],chamfer_ratio:0.2},
    {...base,anchor:"rect",primitives:[{kind:"circle",points:[[0.5,0],[1,0]],width:0,fill:true,dash:"solid"}]}],
  graphics:[{layer:"F.SilkS",drawing:{kind:"arc",points:[[-5,-1],[-4,-2],[-3,-1]],width:0.2,fill:false,dash:"solid"}}],
  zones:[{layers:["F.Cu"],keepout:true,name:"Guard",polygons:[[[-1,-1],[0,0],[-1,1]]]}],
  texts:[{value:"A",at:[-3,-2],angle:90,layer:"F.SilkS",size:[1,1],bold:false,italic:false,justify:[],hidden:false}],
};

test("footprint dimensions stay local while placement and paste margins are applied per axis",() =>
{
  const pad = footprint.pads[0];
  expect(placed(pad.position_mm,geometry)).toEqual([12,19]);
  expect(padView(pad,geometry.pads[0],"B.Mask")).toMatchObject({w:2.2,h:4.2,unknown:false});
  expect(padView(pad,geometry.pads[0],"F.Paste")).toMatchObject({w:1.8,h:3.6,unknown:false});
  const trapezoid = padView({...pad,has_shape_overrides:false,shape:"trapezoid"},{...base,delta:[0,1]},"F.Cu");
  expect(trapezoid.path).toBe("M-0.5,-2L0.5,-2L1.5,2L-1.5,2Z");
  expect(padView(pad,{...base,stacked:true},"all").unknown).toBe(true);
});

test("footprint inspection switches placement, layers and zoom without changing source pads",async ({page}) =>
{
  await mockTauri(page, ({empty,analysis,footprint,geometry}) =>
  {
    const row = {id:0,kind:"footprint",name:"Test",library:"Sockets"};
    let opened = false;
    Object.assign(window,{isTauri:true,__TAURI_INTERNALS__:{ invoke:async (command:string) =>
    {
      if (command==="analysis_status") { return analysis; }
      if (command==="library_snapshot") { return {installed:false,totalModels:0,categories:[],groups:[]}; }
      if (command==="add_part_library") { opened=true; return 0; }
      if (command==="find_library_parts") { return {total:Number(opened),rows:opened?[row]:[]}; }
      if (command==="library_part") { return {...row,links:[],geometry,asset:{kind:"footprint",data:footprint}}; }
      return structuredClone(empty);
    }}});
  },{empty:emptySnapshot,analysis:emptyAnalysis,footprint,geometry});
  await page.goto("/");
  await page.getByRole("button",{name:"Parts library",exact:true}).click();
  const dialog = page.getByRole("dialog",{name:"Library manager"});
  await dialog.getByText("Import file…").click();
  const figure = dialog.locator(".fp-view");
  const layout = figure.getByRole("img",{name:"Pad locations"});
  const layer = figure.getByLabel("Footprint layer");
  const pad = layout.locator('[data-pad="1"]');
  await expect(pad).toHaveAttribute("transform","translate(1 2) rotate(-90)");
  await expect(pad.locator("path")).toHaveAttribute("d",/A0.25,0.25/);
  await expect(layout.locator('[data-pad="2"] circle')).toHaveCount(1);
  await expect(layout.locator("text")).toHaveText("A");
  await pad.click();
  await expect(figure.locator(".fp-measure")).toContainText("X 1 Y 2 · 90°");
  await figure.getByRole("button",{name:"Board"}).click();
  await expect(figure.locator(".fp-measure")).toContainText("X 12 Y 19 · 180°");
  await layer.selectOption("holes");
  await expect(pad.locator("rect")).toHaveAttribute("height","2");
  await expect(layout.locator('[data-pad="2"]')).toHaveCount(0);
  await layer.selectOption("F.Paste");
  await expect(pad.locator("rect")).toHaveCount(0);
  await expect(pad.locator("path")).toHaveAttribute("transform","translate(0.1 0)");
  await layer.selectOption("zones");
  await expect(layout.locator("path title")).toContainText("Guard");
  await layer.selectOption("F.SilkS");
  await expect(layout.locator("path")).toHaveAttribute("d",/ A /);
  await figure.getByRole("button",{name:"Zoom in footprint"}).click();
  await expect(figure.locator(".fp-readout")).toContainText("2×");
  await layout.press("Home");
  await expect(figure.locator(".fp-readout")).toContainText("1×");
});

test("FPL copper faces share a bore and stay independently inspectable in the layout and assembly", async ({page}) =>
{
  await page.setViewportSize({width:1400,height:1080});
  await mockTauri(page, ({empty,analysis}) =>
  {
    const row = {id:0,kind:"footprint",name:"Terminal strip · 4 poles",library:"Connectors.FPL",record:3};
    const pads = [0,1,2,3].map(i => ({
      number:String(i+1),kind:"thru_hole",position_mm:[4*i,0],angle:0,drill_mm:[1,1],
      shape:"rect",size_mm:[2.8,3],offset_mm:[0,0],has_shape_overrides:true,layers:["F.Cu","In1.Cu","B.Cu","F.Mask"],
      copper_faces:[
        {layer:"F.Cu",shape:"rect",size_mm:[2.8,3],offset_mm:[0,0]},
        {layer:"In1.Cu",shape:i===3?"custom":"circle",size_mm:[1.6,1.6],offset_mm:[0,0]},
        {layer:"B.Cu",shape:"circle",size_mm:[2.4,2.4],offset_mm:[i===0?0.25:0,0]},
      ],
    }));
    let opened = false;
    Object.assign(window,{isTauri:true,__TAURI_INTERNALS__:{ invoke:async (command:string) =>
    {
      if (command==="analysis_status") { return analysis; }
      if (command==="library_snapshot") { return {installed:false,totalModels:0,categories:[],groups:[]}; }
      if (command==="add_part_library") { opened=true; return 0; }
      if (command==="find_library_parts") { return {total:Number(opened),rows:opened?[row]:[]}; }
      if (command==="library_part") { return {...row,links:[],asset:{kind:"footprint",data:{
        name:row.name,description:"4 mm pitch",tags:"",layer:"",fields:[],models:[],pads,
      }}}; }
      return structuredClone(empty);
    }}});
  },{empty:emptySnapshot,analysis:emptyAnalysis});
  await page.goto("/");
  await page.getByRole("button",{name:"Parts library",exact:true}).click();
  const dialog = page.getByRole("dialog",{name:"Library manager"});
  await dialog.getByText("Import file…").click();
  await expect(dialog.getByRole("heading",{name:"Pads (4)"})).toBeAttached();
  const row = dialog.locator("dd").first();
  await expect(row).toContainText("F.Cu rect 2.8 × 3 mm");
  await expect(row).toContainText("In1.Cu circle 1.6 × 1.6 mm");
  await expect(row).toContainText("B.Cu circle 2.4 × 2.4 mm · local offset 0.25, 0 mm");
  const figure = dialog.locator(".fp-view");
  const layer = figure.getByLabel("Footprint layer");
  const pad = figure.locator('[data-pad="1"]');
  await expect(figure.locator("[data-pad]")).toHaveCount(4);
  await expect(pad.locator("[data-face]")).toHaveCount(3);
  await expect(pad.locator("[data-drill]")).toHaveCount(1);
  await expect(figure.locator("rect[stroke-dasharray]")).toHaveCount(1);
  await figure.getByRole("button",{name:"Numbers"}).click();
  await expect(figure.locator("text")).toHaveText(["1","2","3","4"]);
  await figure.getByLabel("Inspect pad").selectOption("0");
  const hint = figure.getByRole("status");
  await expect(hint).toContainText("Pad 1 · F.Cu rect");
  const screenshots = process.env.TIARA_TEXT_SCREENSHOTS;
  if (screenshots) { await figure.screenshot({path:join(screenshots,"fpl-copper-faces.png")}); }
  await layer.selectOption("B.Cu");
  await expect(pad.locator("[data-face]")).toHaveAttribute("x","-0.95");
  await expect(pad.locator("[data-face]")).toHaveAttribute("rx","1.2");
  await expect(pad.locator("[data-drill]")).toHaveAttribute("x","-0.5");
  await expect(hint).toContainText("B.Cu circle 2.4 × 2.4 mm");
  await expect(hint).not.toContainText("F.Cu");
  await expect(figure.locator(".pad-outline-note")).toHaveCount(0);
  await layer.selectOption("In1.Cu");
  await expect(pad.locator("[data-face]")).toHaveAttribute("rx","0.8");
  await expect(figure.locator(".pad-outline-note")).toContainText("unverified outline");
  await layer.selectOption("F.Cu");
  await expect(pad.locator("[data-face]")).toHaveAttribute("rx","0");
  await layer.selectOption("holes");
  await expect(figure.locator("[data-face]")).toHaveCount(0);
  await expect(figure.locator("[data-drill]")).toHaveCount(4);
  await layer.selectOption("F.Mask");
  await expect(figure.locator("[data-pad]")).toHaveCount(0);
  await expect(figure.locator(".pad-outline-note")).toContainText("mask or paste");

  await dialog.getByRole("button",{name:"Preview assembly"}).click();
  const assembly = dialog.getByRole("group",{name:"Footprint assembly"});
  await expect(assembly.getByRole("img",{name:"Assembled footprint"})).toBeVisible();
  await expect(assembly.getByRole("alert")).toContainText("Pad 4 on In1.Cu omitted");
  const copper = assembly.getByRole("combobox",{name:"Copper layer"});
  const count = async () => Number.parseInt((await assembly.locator("figcaption").innerText()).replaceAll(",",""));
  const total = await count();
  await copper.selectOption("In1.Cu");
  const inner = await count();
  expect(inner).toBeGreaterThan(0);
  await copper.selectOption("F.Cu");
  const front = await count();
  expect(front).toBeGreaterThan(inner);
  await copper.selectOption("B.Cu");
  expect(total).toBe(inner+front+await count());
});
