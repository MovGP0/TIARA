import { expect,test,type Page } from "@playwright/test";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot } from "../src/types";
import type { ManualSpec } from "../src/parts/manualFootprint";
import type { FootprintDraft, Point } from "../src/parts/types";
import { mockTauri } from "./fixtures/tauri";

async function open(page: Page)
{
  await mockTauri(page, ({empty,analysis})=>{
    const previews:ManualSpec[] = [], saves:ManualSpec[] = [];
    let created:FootprintDraft|undefined;
    function project(spec:ManualSpec):FootprintDraft
    {
      const local = ([x,y]:Point):Point => [x-spec.origin[0],y-spec.origin[1]];
      const draft:FootprintDraft = {
        footprint:{name:spec.name,description:"",tags:"",layer:"F.Cu",fields:[],models:[],pads:[]},
        geometry:{translate:[0,0],rotate:0,scale:[1,1],pads:[],graphics:[],texts:[],groups:[],zones:[],warnings:[]},
      };
      for (const item of spec.items)
      {
        if (item.kind==="pad")
        {
          if (draft.footprint.pads.some(p=>p.number.toLowerCase()===item.number.toLowerCase())) { throw "Duplicate pad number"; }
          const side = item.mount==="back" ? "B.Cu":"F.Cu";
          draft.footprint.pads.push({
            number:item.number,kind:item.drill ? "thru_hole":"smd",position_mm:local(item.at),shape:item.shape,
            size_mm:item.size,drill_mm:item.drill??null,angle:item.rotation,layers:item.drill ? ["*.Cu","*.Mask"]:[side],
            copper_faces:item.innerSize ? ["F.Cu","Inner.Cu","B.Cu"].map(layer=>({
              layer,shape:item.shape,size_mm:layer==="Inner.Cu" ? item.innerSize! : item.size,offset_mm:[0,0],
            })) : undefined,
          });
        }
        else if (item.kind==="line" || item.kind==="rect")
        {
          for (const layer of item.layers)
          {
            draft.geometry.graphics.push({layer,drawing:{kind:item.kind,points:[local(item.start),local(item.end)],
              width:item.width,fill:false,dash:"solid"}});
          }
        }
      }
      return draft;
    }
    Object.assign(window,{isTauri:true,previews,saves,__TAURI_INTERNALS__:{
      invoke: async (command:string,args:Record<string,unknown>={})=>{
        switch (command)
        {
          case "analysis_status": return analysis;
          case "library_snapshot": return {installed:false,totalModels:0,categories:[],groups:[]};
          case "symbol_libraries": return [];
          case "find_library_parts": {
            const rows = created && !args.query && !args.symbolsOnly
              ? [{id:0,kind:"footprint",name:created.footprint.name,library:"Custom"}]:[];
            return {rows,total:rows.length};
          }
          case "preview_manual_footprint": {
            const spec = args.spec as ManualSpec;
            previews.push(structuredClone(spec));
            return project(spec);
          }
          case "create_manual_footprint": {
            const spec = args.spec as ManualSpec;
            saves.push(structuredClone(spec));
            if (saves.length===1) { return null; }
            if (saves.length===2) { throw "Choose a new footprint name."; }
            created = project(spec);
            return {id:0,path:"Custom.pretty/"+spec.name+".kicad_mod"};
          }
          case "library_part": return created && {
            asset:{kind:"footprint",data:created.footprint},geometry:created.geometry,links:[],editableFootprint:true,
          };
          case "footprint_definition": return created && {name:created.footprint.name,revision:0,board:false,
            records:created.footprint.pads.map((pad,i)=>({index:i+2,tag:"pad",text:'(pad "'+pad.number+'" thru_hole circle (at '+
              pad.position_mm.join(" ")+') (size 1.4732 1.4732) (drill 0.9398) (layers "*.Cu" "*.Mask"))'}))};
        }
        return structuredClone(empty);
      },
    }});
  },{empty:emptySnapshot,analysis:emptyAnalysis});
  await page.goto("/");
  await page.getByLabel("Component library panel").getByRole("button",{name:"Library manager"}).click();
  const manager = page.getByRole("dialog",{name:"Library manager"});
  await manager.getByRole("button",{name:"New footprint…"}).click();
  const editor = page.getByRole("dialog",{name:"New footprint"});
  const button = (name:string) => editor.getByRole("button",{name,exact:true});
  const field = (name:string) => editor.getByLabel(name,{exact:true});
  const canvas = editor.getByRole("img",{name:"Footprint drawing"});
  const save = button("Save footprint…");
  const latest = async ()=>{
    await expect(save).toBeEnabled();
    return page.evaluate(()=>(Reflect.get(window,"previews") as ManualSpec[]).at(-1)!);
  };
  async function draw(tool:string,from:Point,to?:Point)
  {
    if (tool) { await button(tool).click(); }
    const [a,b] = await canvas.evaluate((svg,points)=>points.map(([x,y])=>{
      const point = new DOMPoint(x,y).matrixTransform((svg as SVGSVGElement).getScreenCTM()!);
      return [point.x,point.y] as Point;
    }),[from,to??from]);
    await page.mouse.move(...a);
    await page.mouse.down();
    if (to) { await page.mouse.move(...b,{steps:4}); }
    await page.mouse.up();
  }
  return {manager,editor,button,field,save,latest,draw,canvas};
}

test("draw a two-pad axial resistor in mils, verify the stack, cancel, retry and reopen",async ({page})=>{
  test.slow();
  const {manager,editor,button,field,save,latest,draw,canvas} = await open(page);
  await expect(save).toBeDisabled();
  await field("Footprint name").fill("R_Axial_P25.4mm");
  await field("Units").selectOption("mil");
  const view = await canvas.getAttribute("viewBox");
  await draw("Pad",[-12.7,0]);
  await expect(field("Position X")).toHaveValue("-500");
  await field("Pad diameter").fill("58");
  await field("Drill width").fill("37");
  await field("Drill height").fill("37");
  await field("Different inner copper").check();
  await field("Inner diameter").fill("78");
  await draw("Pad",[12.7,0]);
  await expect(field("Pad number")).toHaveValue("2");
  await field("Pad number").fill("1");
  await expect(editor.getByRole("alert")).toContainText("Duplicate pad number");
  await expect(save).toBeDisabled();
  await field("Pad number").fill("2");
  await draw("Rectangle",[-10.668,-3.81],[10.668,3.81]);
  await field("F.Fab").check();
  await draw("Line",[-10.668,0],[-11.684,0]);
  await draw("Line",[10.668,0],[11.684,0]);
  await expect(canvas).toHaveAttribute("viewBox",view!);
  await field("Selected item").selectOption("0");
  const spec = await latest();
  const pad = {kind:"pad",mount:"throughHole",shape:"circle",rotation:0,size:[1.4732,1.4732],drill:[0.9398,0.9398],
    innerSize:[1.9812,1.9812],mask:true,paste:false};
  expect(spec).toEqual({name:"R_Axial_P25.4mm",origin:[0,0],items:[
    {...pad,number:"1",at:[-12.7,0]},{...pad,number:"2",at:[12.7,0]},
    {kind:"rect",start:[-10.668,-3.81],end:[10.668,3.81],width:0.127,layers:["F.SilkS","F.Fab"]},
    {kind:"line",start:[-10.668,0],end:[-11.684,0],width:0.127,layers:["F.SilkS"]},
    {kind:"line",start:[10.668,0],end:[11.684,0],width:0.127,layers:["F.SilkS"]},
  ]});
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await editor.screenshot({path:process.env.TIARA_TEXT_SCREENSHOTS+"/manual-footprint.png"});
  }
  await button("Preview").click();
  const inner = editor.getByLabel("Footprint layer");
  await inner.selectOption("Inner.Cu");
  await expect(editor.locator('[data-face="Inner.Cu"]')).toHaveCount(2);
  await expect(editor.getByLabel("Generated footprint").locator('[data-drill]')).toHaveCount(2);
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await editor.screenshot({path:process.env.TIARA_TEXT_SCREENSHOTS+"/manual-inner.png"});
  }
  await save.click();
  await expect(save).toBeEnabled();
  await save.click();
  await expect(editor.getByRole("alert")).toContainText("Choose a new footprint name");
  await save.click();
  await expect(editor).toHaveCount(0);
  expect(await page.evaluate(()=>Reflect.get(window,"saves"))).toEqual([spec,spec,spec]);
  await expect(manager.getByText(/Custom.pretty.*R_Axial_P25.4mm.kicad_mod/)).toBeVisible();
  await manager.getByText("Edit footprint…").click();
  const reopened = page.getByRole("dialog",{name:"Edit footprint"});
  await expect(reopened.getByRole("button",{name:"Pad 2"})).toBeVisible();
  await expect(reopened.getByLabel("Pad number")).toHaveCount(0);
  await expect(reopened.getByRole("button",{name:"Remove item…"})).toHaveCount(0);
});

test("edit SMD layers, drag, set the origin, change units and undo without writing",async ({page})=>{
  const {editor,field,draw,button,latest} = await open(page);
  await draw("Pad",[-6,0]);
  await field("Pad number").fill("A1");
  await field("Mount").selectOption("back");
  await field("Pad shape").selectOption("roundrect");
  await field("Pad width").fill("2.54");
  await expect(field("Drill width")).toHaveCount(0);
  await draw("",[-6,0],[-5,1.5]);
  await expect(field("Position X")).toHaveValue("-5");
  await button("Undo").click();
  await expect(field("Position X")).toHaveValue("-6");
  await expect(field("Pad width")).toHaveValue("2.54");
  await button("Redo").click();
  await field("Solder mask").uncheck();
  await draw("Origin",[1,-1]);
  await field("Origin Y").fill("-2.54");
  await field("Units").selectOption("mil");
  await expect(field("Origin Y")).toHaveValue("-100");
  await field("Units").selectOption("mm");
  await draw("Circle",[2,0],[4,0]);
  await draw("Arc",[-3,0],[0,0]);
  await field("Mid Y").fill("-2");
  await draw("Text",[2,4]);
  await field("Text content").fill("PIN A");
  await field("B.Fab").check();
  await field("F.SilkS").uncheck();
  await button("Duplicate").click();
  await button("Undo").click();
  await button("Redo").click();
  await button("Remove").click();
  const spec = await latest();
  expect(spec.origin).toEqual([1,-2.54]);
  expect(spec.items).toMatchObject([
    {kind:"pad",mount:"back",number:"A1",shape:"roundrect",at:[-5,1.5],size:[2.54,1.6],mask:false,paste:true},
    {kind:"circle",center:[2,0],end:[4,0]},
    {kind:"arc",start:[-3,0],end:[0,0],mid:[-1.5,-2]},
    {kind:"text",text:"PIN A",at:[2,4],layers:["B.Fab"]},
  ]);
  await button("Cancel").click();
  await page.getByRole("button",{name:"Keep drawing"}).click();
  await expect(editor).toBeVisible();
  await button("Cancel").click();
  await page.getByRole("button",{name:"Discard",exact:true}).click();
  await expect(editor).toHaveCount(0);
  expect(await page.evaluate(()=>Reflect.get(window,"saves"))).toEqual([]);
});
