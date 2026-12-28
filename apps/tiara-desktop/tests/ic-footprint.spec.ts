import { expect, test, type Page } from "@playwright/test";
import { join } from "node:path";
import { emptySnapshot } from "../src/types";
import { emptyAnalysis } from "../src/analysis";
import type { IcSpec } from "../src/parts/icFootprint";
import type { FootprintDraft, Point } from "../src/parts/types";
import { mockTauri } from "./fixtures/tauri";

async function open(page: Page)
{
  await mockTauri(page, ({empty,analysis}) =>
  {
    const previews: IcSpec[] = [], saves: IcSpec[] = [];
    let created: FootprintDraft | undefined;
    // Synthetic QFP preview with the wizard's side order, top-view axes and fab outline.
    // Other package cases exercise the request and validation contract only.
    function example(spec: IcSpec): FootprintDraft
    {
      const corners: Point[] = [[-3.5,-3],[-3,-3.5],[3.5,-3.5],[3.5,3.5],[-3.5,3.5]];
      const contacts = Array.from({length:32},(_,i) =>
      {
        const d = (i%8-3.5)*0.8;
        const position: Point = i<8 ? [-4.25,d] : i<16 ? [d,4.25] : i<24 ? [4.25,-d] : [-d,-4.25];
        return {position_mm:position,angle:Math.floor(i/8)%2*90,number:String(i+1),kind:"smd",shape:"roundrect",
          drill_mm:null,size_mm:[1.5,0.45] as Point,corner_radius_mm:0.1125,layers:["F.Cu","F.Paste","F.Mask"]};
      });
      return {
        footprint:{name:spec.name,description:"QFP, 32 pins",tags:"QFP",layer:"F.Cu",models:[],fields:[],pads:contacts},
        geometry:{translate:[0,0],scale:[1,1],rotate:0,zones:[],groups:[],warnings:[],
          pads:contacts.map(() => ({mask:0,paste:[0,0],anchor:null,chamfer:[],chamfer_ratio:0,delta:[0,0],primitives:[],stacked:false})),
          texts:["REF**",spec.name].map((value,i) => ({value,layer:i?"F.Fab":"F.SilkS",angle:0,at:[0,i?6.5:-6.5],size:[1,1],
            bold:false,italic:false,justify:[],hidden:false})),
          graphics:[
            {layer:"F.Fab",drawing:{kind:"poly",points:corners,width:0.1,fill:false,dash:"solid"}},
            {layer:"F.SilkS",drawing:{kind:"circle",points:[[-5.6,-2.8],[-5.4,-2.8]],width:0.1,fill:true,dash:"solid"}},
          ]},
      };
    }
    Object.assign(window,{ isTauri:true, previews, saves, __TAURI_INTERNALS__: {
      invoke: async (command:string,args:Record<string,unknown>={}) =>
      {
        if (command==="analysis_status") { return analysis; }
        if (command==="library_snapshot") { return {installed:false,totalModels:0,categories:[],groups:[]}; }
        if (command==="symbol_libraries") { return []; }
        if (command==="find_library_parts")
        {
          const rows = created && args.offset===100 && !args.query && !args.footprintsOnly
            ? [{id:100,name:created.footprint.name,library:"Custom",kind:"footprint"}] : [];
          return {rows,total:rows.length ? 101 : 0};
        }
        if (command==="preview_ic_footprint")
        {
          const spec = args.spec as IcSpec;
          previews.push(structuredClone(spec));
          if (spec.name==="Delayed")
          {
            await new Promise<void>(resolve => Object.assign(window,{finishOldPreview:resolve}));
          }
          if (spec.pitchY===0.1) { throw "Pads overlap or touch. Increase pitch or span."; }
          return example(spec);
        }
        if (command==="create_ic_footprint")
        {
          const spec = args.spec as IcSpec;
          saves.push(structuredClone(spec));
          if (saves.length===1) { return null; }
          if (saves.length===2) { throw "Choose a new filename."; }
          created = example(spec);
          return {id:100,path:"Custom.pretty/"+spec.name+".kicad_mod"};
        }
        if (command==="library_part" && args.id===100 && created)
        {
          return {asset:{kind:"footprint",data:created.footprint},geometry:created.geometry,links:[],editableFootprint:true};
        }
        if (command==="footprint_definition" && args.id===100 && created)
        {
          return {revision:1,board:false,name:created.footprint.name,records:created.footprint.pads.map((pad,i) => ({
            index:i+3,tag:"pad",text:'(pad "' + pad.number + '" smd roundrect (at ' + pad.position_mm.join(" ") + ' ' + pad.angle
              + ') (size 1.5 0.45) (layers "F.Cu" "F.Paste" "F.Mask") (roundrect_rratio 0.25))',
          }))};
        }
        return structuredClone(empty);
      },
    }});
  },{empty:emptySnapshot,analysis:emptyAnalysis});
  await page.goto("/");
  await page.getByLabel("Component library panel").getByRole("button",{name:"Library manager"}).click();
  const manager = page.getByRole("dialog",{name:"Library manager"});
  await manager.getByLabel("Search parts").fill("Other");
  await manager.getByRole("button",{name:"IC Footprint Wizard…"}).click();
  const dialog = page.getByRole("dialog",{name:"IC Footprint Wizard"});
  const field = (name:string) => dialog.getByRole(["Package family","Units","Numbering","Direction","Pad shape"].includes(name)
    ? "combobox" : name==="Footprint name" ? "textbox" : "spinbutton",{name,exact:true});
  const save = dialog.getByRole("button",{name:"Save footprint…"});
  const current = async () =>
  {
    await expect(save).toBeEnabled();
    return page.evaluate(() => (Reflect.get(window,"previews") as IcSpec[]).at(-1)!);
  };
  const writes = () => page.evaluate(() => Reflect.get(window,"saves") as IcSpec[]);
  return {manager,dialog,field,save,current,writes};
}

test("all ten families use their own dimensions, numbering and drill settings",async ({page}) =>
{
  test.slow(); // Wait for two debounced previews in each package family.
  const {dialog,field,current,writes,manager} = await open(page);
  const family = field("Package family");
  await expect(family.locator("option")).toHaveCount(10);
  const cases: [string,number,number,string,string][] = [
    ["DIP",2,4,"round","8"],["SIP",8,1,"round","8"],["ZIP",8,2,"round","8"],
    ["PGA",5,5,"round","25"],["SPGA",7,7,"round","25"],["SOP",2,4,"roundRect","8"],
    ["LCC",8,8,"rect","32"],["QFP",8,8,"roundRect","32"],["BGA",5,5,"round","25"],["SBGA",7,7,"round","25"],
  ];
  for (const [i,[key,columns,rows,shape,count]] of cases.entries())
  {
    await family.selectOption(key);
    const grid=key.endsWith("GA"), quad=key==="QFP" || key==="LCC";
    expect(await current()).toMatchObject({family:key,name:"IC_"+key+count,unit:"mm",columns,rows,shape,
      numbering:grid?"grid":"numeric",clockwise:false,drillWidth:i<5?0.8:0,drillLength:i<5?0.8:0,
      spanX:quad?8.5:0,spanY:quad?8.5:0});
    await expect(field("Drill width")).toHaveCount(i<5?1:0);
    if (grid)
    {
      await expect(field("Direction")).toHaveCount(0);
      await field("Numbering").selectOption("numeric");
    }
    await field("Direction").selectOption("reverse");
    expect(await current()).toMatchObject({numbering:"numeric",clockwise:true});
  }
  await dialog.getByRole("button",{name:"Cancel",exact:true}).click();
  await expect(dialog).toHaveCount(0);
  await expect(manager.getByLabel("Search parts")).toHaveValue("Other");
  expect(await writes()).toEqual([]);
});

test("convert dimensions including slots, reject errors, ignore out-of-date native previews",async ({page}) =>
{
  const {dialog,field,save,current,writes}=await open(page);
  await field("Pad shape").selectOption("octagon");
  await field("Pad size").fill("1.905");
  await field("Drill width").fill("0.762");
  await field("Drill length").fill("1.016");
  await field("Units").selectOption("mil");
  expect(await current()).toMatchObject({family:"DIP",unit:"mil",rows:4,columns:2,shape:"octagon",bodyWidth:250,bodyLength:400,
    pitchX:300,pitchY:100,padWidth:75,padLength:75,drillWidth:30,drillLength:40});
  await field("Units").selectOption("mm");
  expect(await current()).toMatchObject({unit:"mm",height:4,mark:1,padWidth:1.905,drillLength:1.016});
  await field("Body width").fill("");
  await expect(dialog.getByRole("alert")).toContainText("positive value");
  await expect(save).toBeDisabled();
  await field("Body width").fill("6.35");
  await field("Pins per side").fill("3000");
  await expect(dialog.getByRole("alert")).toContainText("4,096");
  await field("Pins per side").fill("5");
  expect(await current()).toMatchObject({rows:5,name:"IC_DIP10"});
  await field("Footprint name").fill("../Oops");
  await expect(save).toBeDisabled();
  await field("Footprint name").fill("Delayed");
  await expect.poll(() => page.evaluate(() => typeof Reflect.get(window,"finishOldPreview"))).toBe("function");
  await field("Footprint name").fill("Custom");
  await field("Pin pitch").fill("0.1");
  await expect(dialog.getByRole("alert")).toContainText("Pads overlap");
  await page.evaluate(() => Reflect.get(window,"finishOldPreview")());
  await expect(save).toBeDisabled();
  await field("Pin pitch").fill("2");
  expect(await current()).toMatchObject({name:"Custom",pitchY:2});
  await dialog.getByRole("button",{name:"Reset preset"}).click();
  expect(await current()).toMatchObject({name:"IC_DIP8",shape:"round",pitchY:2.54});
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  expect(await writes()).toEqual([]);
});

test("save only the verified IC footprint, keep cancelled drafts and select its normal editor",async ({page}) =>
{
  const {dialog,manager,field,save,current,writes}=await open(page);
  await field("Package family").selectOption("QFP");
  const spec = await current();
  expect(spec).toEqual({name:"IC_QFP32",family:"QFP",unit:"mm",bodyWidth:7,bodyLength:7,height:1.5,mark:0.5,
    columns:8,rows:8,pitchX:0.8,pitchY:0.8,spanX:8.5,spanY:8.5,shape:"roundRect",padWidth:1.5,padLength:0.45,
    drillWidth:0,drillLength:0,numbering:"numeric",clockwise:false});
  await expect(dialog.getByRole("status")).toHaveText("32 pads");
  const preview=dialog.getByRole("img",{name:"Pad locations"});
  await expect(preview.locator("[data-pad]")).toHaveCount(32);
  await expect(preview.locator('[data-pad="1"] text')).toHaveText("1");
  await expect(preview.locator('[data-pad="10"]')).toHaveAttribute("transform",/rotate\(-90\)/);
  const topBottomNumber = preview.locator('[data-pad="10"] text');
  await expect(topBottomNumber).not.toHaveAttribute("transform",/rotate/);
  expect(Number(await topBottomNumber.getAttribute("font-size"))).toBeCloseTo(0.85 * 0.45);
  const screenshots=process.env.TIARA_TEXT_SCREENSHOTS;
  if (screenshots) { await dialog.screenshot({path:join(screenshots,"ic-wizard.png")}); }
  await save.click();
  await expect.poll(writes).toHaveLength(1);
  await expect(field("Footprint name")).toHaveValue("IC_QFP32");
  await save.click();
  await expect(dialog.getByRole("alert")).toContainText("Choose a new filename");
  await save.click();
  await expect(dialog).toHaveCount(0);
  expect(await writes()).toEqual([spec,spec,spec]);
  await expect(manager.getByLabel("Search parts")).toHaveValue("");
  await expect(manager.getByRole("button",{name:/IC_QFP32/})).toHaveAttribute("aria-pressed","true");
  await expect(manager.getByRole("status")).toContainText("Custom.pretty/IC_QFP32.kicad_mod");
  await manager.getByRole("button",{name:"Edit footprint…"}).click();
  const editor=page.getByRole("dialog",{name:"Edit footprint"});
  await expect(editor.getByLabel("Width",{exact:true})).toHaveValue("1.5");
  await expect(editor.getByRole("img",{name:"Pad locations"}).locator("[data-pad]")).toHaveCount(32);
});
