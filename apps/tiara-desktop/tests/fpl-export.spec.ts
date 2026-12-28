import { expect,test,type Page } from "@playwright/test";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot } from "../src/types";
import type { Footprint,FplRequest } from "../src/parts/types";
import { mockTauri } from "./fixtures/tauri";

const warnings = [
  "Outline drawings, labels and fabrication artwork are omitted.",
  "KiCad internal copper layers share one FPL inner layer (IN1).",
  "KiCad text fields, including reference and value labels, are not stored.",
  "Mask contours match the nominal copper. KiCad mask clearances are not transferred.",
  "The FPL stores single-precision mil dimensions. Coordinates and sizes may round by up to 0.001 mil.",
];

async function open(page:Page)
{
  await mockTauri(page,({empty,analysis,warnings})=>{
    const rows = ["R_Axial_P25.4mm","EC_4","Broken","BoardHeader","Imported"].map((name,id)=>({
      id,kind:"footprint",name,library:id===4 ? "Legacy":"Custom",
    }));
    const saved:FplRequest[] = [];
    function part(id:number,converted:boolean):Footprint
    {
      const pin = (n:number):Footprint["pads"][number]=>({
        number:String(n+1),kind:"thru_hole",shape:"circle",position_mm:[id===1 ? n*2.54:n ? 12.7:-12.7,0],
        size_mm:[1.4732,1.4732],angle:0,drill_mm:[0.9398,0.9398],layers:["*.Cu"],has_shape_overrides:true,
        copper_faces:["F.Cu",converted?"In1.Cu":"Inner.Cu","B.Cu"].map(layer=>({
          layer,shape:"circle",offset_mm:[0,0],size_mm:layer.startsWith("In") ? [1.9812,1.9812]:[1.4732,1.4732],
        })),
      });
      return {name:rows[id].name,layer:"F.Cu",tags:"",description:"",fields:[],models:[],
        pads:Array.from({length:id===1 ? 4:2},(_,i)=>pin(i))};
    }
    Object.assign(window,{isTauri:true,saved,__TAURI_INTERNALS__:{
      invoke:async(command:string,args:Record<string,unknown>={})=>{
        const id = Number(args.id);
        switch (command)
        {
          case "analysis_status": return analysis;
          case "library_snapshot": return {installed:false,totalModels:0,categories:[],groups:[]};
          case "symbol_libraries": return [];
          case "find_library_parts": return args.symbolsOnly ? {rows:[],total:0} : {rows,total:rows.length};
          case "library_part": return {asset:{kind:"footprint",data:part(id,false)},links:[],editableFootprint:id!==4,boardFootprint:id===3};
          case "footprint_definition": return {revision:42,board:id===3,name:rows[id].name,records:[]};
          case "fpl_options":
            if (args.revision!==42 || id===2) { throw "Unsupported pad numbering."; }
            return {footprint:part(id,true),warnings:id===0 ? warnings:warnings.slice(-1),
              libraries:id===1 ? []:[{id:4,label:"Engineering.fpl",groups:["Connectors","Resistors"]},{id:5,label:"Prototype.fpl",groups:[]}]};
          case "export_fpl": {
            const request = args.request as FplRequest;
            saved.push(structuredClone(request));
            if (request.id===0 && saved.length===1) { return null; }
            if (request.group==="Connectors") { throw "A footprint with this name already exists."; }
            return "Packages/Updated.fpl";
          }
        }
        return structuredClone(empty);
      },
    }});
  },{empty:emptySnapshot,analysis:emptyAnalysis,warnings});
  await page.goto("/");
  await page.getByLabel("Component library panel").getByRole("button",{name:"Library manager"}).click();
  const manager = page.getByRole("dialog",{name:"Library manager"});
  const select = (name:string)=>manager.getByRole("button",{name:new RegExp(name)}).click();
  const add = manager.getByRole("button",{name:"Add to TINA library…"});
  const dialog = page.getByRole("dialog",{name:"Add to TINA library"});
  const field = (name:string)=>dialog.getByLabel(name,{exact:true});
  const save = dialog.getByRole("button",{name:"Save FPL copy…"});
  const saved = ()=>page.evaluate(()=>Reflect.get(window,"saved") as FplRequest[]);
  return {manager,select,add,dialog,field,save,saved};
}

test("preview converted pads, acknowledge losses, cancel a copy and retry an imported group",async ({page})=>{
  const {manager,select,add,dialog,field,save,saved} = await open(page);
  await select("R_Axial");
  await add.click();
  await expect(dialog.getByRole("listitem")).toHaveText(warnings);
  await expect(save).toBeDisabled();
  await field("Library name").fill("Workshop");
  await field("New group name").fill("Axial resistors");
  await expect(save).toBeDisabled();
  await field("I accept the listed losses").check();
  await expect(save).toBeEnabled();
  await expect(dialog.locator("[data-drill]")).toHaveCount(2);
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await dialog.screenshot({path:process.env.TIARA_TEXT_SCREENSHOTS+"/fpl-new-library.png"});
  }
  await save.click();
  await expect(save).toBeEnabled();
  const base = {id:0,revision:42,warnings};
  expect(await saved()).toEqual([{...base,libraryId:null,name:"Workshop",group:"Axial resistors"}]);
  await field("TINA footprint library").selectOption("4");
  await expect(field("I accept the listed losses")).not.toBeChecked();
  await expect(field("Library name")).toHaveCount(0);
  await field("I accept the listed losses").check();
  await save.click();
  await expect(dialog.getByRole("alert")).toContainText("already exists");
  await field("Group").selectOption({label:"Resistors"});
  await expect(dialog.getByRole("alert")).toHaveCount(0);
  await field("Footprint layer").selectOption("In1.Cu");
  await field("Inspect pad").selectOption("0");
  await expect(dialog.getByText(/In1.Cu circle 1.9812 × 1.9812 mm/).last()).toBeVisible();
  await expect(dialog.locator('[data-face="In1.Cu"]')).toHaveCount(2);
  await expect(dialog.locator('[data-face="B.Cu"]')).toHaveCount(0);
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await dialog.screenshot({path:process.env.TIARA_TEXT_SCREENSHOTS+"/fpl-existing-group.png"});
  }
  await save.click();
  await expect(dialog).toHaveCount(0);
  expect((await saved()).slice(1)).toEqual(["Connectors","Resistors"].map(group=>({...base,libraryId:4,group,name:""})));
  await expect(manager.getByText("Exported to Packages/Updated.fpl")).toBeVisible();
  await expect(add).toBeEnabled();
});

test("create a new group in an imported library and copy a four-pin package",async ({page})=>{
  const {select,add,dialog,field,save,saved} = await open(page);
  await select("R_Axial");
  await add.click();
  await field("TINA footprint library").selectOption("4");
  await field("Group").selectOption({label:"New group…"});
  await field("I accept the listed losses").check();
  await expect(save).toBeDisabled();
  await field("New group name").fill("Custom");
  await save.click();
  await expect(save).toBeEnabled();
  expect(await saved()).toEqual([{id:0,revision:42,warnings,name:"",libraryId:4,group:"Custom"}]);
  await dialog.getByRole("button",{name:"Cancel"}).click();
  await select("EC_4");
  await add.click();
  await expect(dialog.locator("[data-drill]")).toHaveCount(4);
  await field("I accept the listed losses").check();
  await field("Library name").fill("Custom");
  await field("New group name").fill(" ");
  await expect(save).toBeDisabled();
  await field("New group name").fill("Headers");
  await save.click();
  await expect(dialog).toHaveCount(0);
  expect((await saved())[1]).toEqual({id:1,revision:42,libraryId:null,name:"Custom",group:"Headers",warnings:warnings.slice(-1)});
});

test("unsupported conversions cannot save and the command excludes board and read-only footprints",async ({page})=>{
  const {manager,select,add,dialog,save,saved} = await open(page);
  await select("Broken");
  await add.click();
  await expect(dialog.getByRole("alert")).toContainText("Unsupported pad numbering.");
  await expect(save).toBeDisabled();
  await dialog.getByRole("button",{name:"Cancel"}).click();
  await select("BoardHeader");
  await expect(manager.getByRole("button",{name:"Export board…"})).toBeVisible();
  await expect(add).toHaveCount(0);
  await select("Imported");
  await expect(manager.getByRole("button",{name:"Edit footprint…"})).toHaveCount(0);
  await expect(add).toHaveCount(0);
  expect(await saved()).toEqual([]);
});
