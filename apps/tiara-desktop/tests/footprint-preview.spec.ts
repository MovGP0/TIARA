import { test, expect } from "@playwright/test";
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
