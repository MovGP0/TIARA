import { expect,test,type Page } from "@playwright/test";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot } from "../src/types";
import type { Footprint, FootprintChange, Mesh } from "../src/parts/types";
import { mockTauri } from "./fixtures/tauri";

async function open(page: Page, files: string[])
{
  await mockTauri(page, ({ empty,analysis,files }) => {
    const row = { id:7, library:"Packages", name:"DIP-8", kind:"footprint" };
    const part: Footprint = { name:row.name,description:"Dual in-line package",tags:"",layer:"F.Cu",fields:[],models:[],
      pads:Array.from({length:8},(_,i) => ({
        number:String(i+1), kind:"thru_hole", shape:i ? "oval":"rect", size_mm:[2,1.65], drill_mm:[0.8,0.8],
        position_mm:[i<4 ? -3.81:3.81, ((i<4 ? i:7-i)-1.5)*2.54], angle:0,layers:["*.Cu","*.Mask"],
      })) };
    const records = [{index:10,tag:"model",text:'(model "Body.step" (offset (xyz 0 0 0.254)) (scale (xyz 1 1 1)) (rotate (xyz 0 0 0)))'}];
    function models(items: typeof records)
    {
      return items.map(({text}) => {
        const xyz = (key:string) => text.split("("+key+" (xyz ")[1].split(")")[0].split(" ").map(Number);
        return {path:text.split('"')[1],visible:true,opacity:1,offset_mm:xyz("offset"),scale:xyz("scale"),rotation_deg:xyz("rotate")};
      });
    }
    function assembly(model: Footprint["models"][number])
    {
      const surfaces:Mesh["surfaces"] = [];
      const [x,y,z] = model.offset_mm;
      function box(cx:number,cy:number,bottom:number,w:number,h:number,t:number,diffuse:number[])
      {
        if (model.path.endsWith(".stl")) { diffuse = [0.7,0.74,0.8]; }
        const a = x+cx-w/2, b = y+cy-h/2, c = z+bottom;
        surfaces.push({
          positions:[[a,b,c],[a+w,b,c],[a+w,b+h,c],[a,b+h,c],[a,b,c+t],[a+w,b,c+t],[a+w,b+h,c+t],[a,b+h,c+t]],
          normals:[],solid:false,triangles:[[0,2,1],[0,3,2],[4,5,6],[4,6,7],[0,1,5],[0,5,4],[1,2,6],[1,6,5],[2,3,7],[2,7,6],[3,0,4],[3,4,7]],
          material:{diffuse,emissive:[0,0,0],specular:[0.12,0.12,0.14],shininess:0.25,opacity:1},
        });
      }
      box(0,0,0.4,6.1,9.5,3,[0.13,0.19,0.27]);
      box(0,0,3.4,5.75,9.15,0.15,[0.17,0.23,0.32]);
      box(-2.1,3.7,3.55,0.65,0.65,0.05,[0.97,0.81,0.45]);
      for (const {position_mm:[px,py]} of part.pads)
      {
        const silver = [0.83,0.87,0.94];
        box(px,-py,-1.5,0.34,0.5,3.4,silver);
        box(Math.sign(px)*3.42,-py,1.6,1.12,0.82,0.3,silver);
      }
      for (const surface of surfaces)
      {
        surface.positions = surface.positions.map(point => point.map((n,i) =>
          (n-model.offset_mm[i])*model.scale[i]+model.offset_mm[i]));
      }
      return {visible:true,surfaces};
    }
    part.models = models(records);
    let revision = 2, next = 30;
    const staged = new Map<string,number>(), released:number[] = [], alignments:number[] = [];
    Object.assign(window,{released,alignments,isTauri:true,__TAURI_INTERNALS__:{
      invoke: async (command:string,args:Record<string,unknown> = {}) => {
        switch (command)
        {
          case "analysis_status": return analysis;
          case "library_snapshot": return {installed:false,totalModels:0,categories:[],groups:[]};
          case "symbol_libraries": return [];
          case "find_library_parts": return { rows:args.symbolsOnly ? []:[row],total:args.symbolsOnly ? 0:1 };
          case "library_part": return { library:row.library,asset:{kind:"footprint",data:structuredClone(part)},
            editableFootprint:true,links:[],resources:part.models.filter(m=>m.path.startsWith("kicad-embed://"))
              .map(m=>({name:m.path.split("/").at(-1),kind:"model",checksum:"a".repeat(64)})) };
          case "footprint_definition": return {revision,name:row.name,board:false,records:[
            ...part.pads.map((pad,i) => ({ index:i+2,tag:"pad",text:'(pad "'+pad.number+'" thru_hole '+pad.shape+
              ' (at '+pad.position_mm.join(" ")+') (size 2 1.65) (drill 0.8) (layers "*.Cu" "*.Mask"))' })),
            ...structuredClone(records)]};
          case "release_footprint_models": released.push(...args.tokens as number[]); return;
          case "preview_footprint_model": return assembly(part.models[Number(args.model)]);
          case "choose_footprint_model":
          case "preview_footprint_alignment":
          case "preview_footprint_edit":
          case "apply_footprint_edit": {
            if (args.id !== row.id || args.revision !== revision) { throw new Error("Stale model edit"); }
            if (command === "choose_footprint_model")
            {
              const file = files.shift();
              if (!file) { return null; }
              if (file === "broken") { throw new Error("Invalid model file"); }
              const token = next++;
              const path = "kicad-embed://TIARA-"+token+"-"+file;
              staged.set(path,token);
              return {path,token,bytes:12142};
            }
            const items = structuredClone(records);
            for (const change of args.changes as FootprintChange[])
            {
              if (change.index === null) { items.push({index:items.length+10,tag:"model",text:change.text}); }
              else {
                const index = items.findIndex(item => item.index === change.index);
                if (change.text) { items[index].text = change.text; }
                else { items.splice(index,1); }
              }
            }
            const draft = { ...part,models:models(items) };
            const expected = draft.models.flatMap(m => staged.has(m.path) ? [staged.get(m.path)] : []);
            if (JSON.stringify(args.attachments ?? []) !== JSON.stringify(expected)) { throw new Error("Wrong attachment tokens"); }
            if (command === "preview_footprint_edit") { return {footprint:draft}; }
            if (command === "preview_footprint_alignment")
            {
              alignments.push(Number(args.model));
              return assembly(draft.models[Number(args.model)]);
            }
            records.splice(0,records.length,...items);
            Object.assign(part,draft);
            Reflect.set(window,"applied",args);
            revision++;
            staged.clear();
            return row.id;
          }
        }
        return structuredClone(empty);
      },
    }});
  },{empty:emptySnapshot,analysis:emptyAnalysis,files});
  await page.goto("/");
  await page.getByLabel("Component library panel").getByRole("button",{name:"Library manager"}).click();
  const manager = page.getByRole("dialog",{name:"Library manager"});
  await manager.getByRole("button",{name:/DIP-8/}).click();
  await manager.getByText("Edit footprint…").click();
  const editor = page.getByRole("dialog",{name:"Edit footprint"});
  const click = (name:string) => editor.getByRole("button",{name,exact:true}).click();
  const field = (name:string) => editor.getByLabel(name,{exact:true});
  const image = editor.getByRole("img",{name:"Model and footprint pads"});
  const log = (key:string) => page.evaluate(key=>Reflect.get(window,key),key);
  await click("3D model · Body.step");
  return {manager,editor,click,field,image,log};
}

test("inspect STEP alignment and resize from the front using the measured height", async ({page}) => {
  const {editor,click,field,image} = await open(page,["DIP8.step"]);
  await click("Replace file…");
  await expect(image).toBeVisible();
  await expect(field("Model file")).toHaveValue("kicad-embed://TIARA-30-DIP8.step");
  await expect(editor.getByText("Min Z -1.246 mm")).toBeVisible();
  await click("Numbers");
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await editor.screenshot({path:process.env.TIARA_TEXT_SCREENSHOTS+"/model-alignment.png"});
  }
  await click("Front");
  await field("Distance units").selectOption("mil");
  await field("offset Z").fill("20");
  await expect(image).toBeVisible();
  await field("Size axis").selectOption("2");
  await field("Target size (mil)").fill("0");
  await expect(editor.getByRole("button",{name:"Scale uniformly"})).toBeDisabled();
  await field("Target size (mil)").fill("210");
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await editor.screenshot({path:process.env.TIARA_TEXT_SCREENSHOTS+"/model-height.png"});
  }
  await click("Scale uniformly");
  const ratio = 210*0.0254/5.1;
  for (const axis of ["X","Y","Z"]) { expect(Number(await field("scale "+axis).inputValue())).toBeCloseTo(ratio,10); }
  await expect(image).toBeVisible();
  await expect(editor.getByText(/ × 210 mil$/)).toBeVisible();
  await expect(field("offset Z")).toHaveValue("20");
});

test("replace a model, retain transforms, inspect alignment and reopen the embedded record", async ({page}) => {
  const {manager,editor,click,field,image,log} = await open(page,["DIP8.stl"]);
  await expect(field("offset Z")).toHaveValue("0.254");
  await expect(editor.getByRole("button",{name:"Preview alignment"})).toBeVisible();
  expect(await log("alignments")).toEqual([]);
  await click("Preview alignment");
  await expect(image).toBeVisible();
  await field("Model file").fill("Other.step");
  await expect(editor.getByRole("button",{name:"Preview alignment"})).toBeEnabled();
  await expect(image).toHaveCount(0);
  expect(await log("alignments")).toEqual([0]);
  await field("Distance units").selectOption("mil");
  await expect(field("offset Z")).toHaveValue("10");
  await field("offset Z").fill("20");
  await field("Distance units").selectOption("in");
  await expect(field("offset Z")).toHaveValue("0.02");
  await field("Distance units").selectOption("mm");
  await click("Replace file…");
  await expect(image).toBeVisible();
  await expect(field("offset Z")).toHaveValue("0.508");
  await expect(editor.getByText("Min Z -0.992 mm")).toBeVisible();
  await field("Source units").selectOption("25.4");
  await expect(field("scale Y")).toHaveValue("25.4");
  await field("Source units").selectOption("0.0254");
  await expect(field("scale X")).toHaveValue("0.0254");
  await field("Source units").selectOption("1");
  await field("rotate Z").fill("180");
  await click("Apply changes");
  await expect(editor).toHaveCount(0);
  expect(await log("applied")).toMatchObject({ attachments:[30],changes:[{index:10,
    text:'(model "kicad-embed://TIARA-30-DIP8.stl" (offset (xyz 0 0 0.508)) (scale (xyz 1 1 1)) (rotate (xyz 0 0 180)))'}] });
  await expect.poll(()=>log("released")).toEqual([30]);
  await expect(manager.getByRole("button",{name:"Save copy…"})).toBeVisible();
  await manager.getByRole("button",{name:"Preview 3D model 1"}).click();
  await expect(manager.getByRole("img",{name:"3D model 1"})).toBeVisible();
  await manager.getByText("Edit footprint…").click();
  await click("3D model · TIARA-30-DIP8.stl");
  await expect(field("rotate Z")).toHaveValue("180");
  await expect(field("offset Z")).toHaveValue("0.508");
  await expect(image).toBeVisible();
});

test("cancel picker, reject invalid files and discard an attachment without changing records", async ({page}) => {
  const {editor,click,field,image,log} = await open(page,["","broken","Cover.skp"]);
  await click("Attach 3D model…");
  await expect(field("Model file")).toHaveValue("Body.step");
  await click("Attach 3D model…");
  await expect(editor.getByRole("alert")).toContainText("Invalid model file");
  await click("Attach 3D model…");
  await expect(image).toBeVisible();
  expect(await log("alignments")).toEqual([1]);
  await expect(editor.getByText(/KiCad may not display/)).toBeVisible();
  await expect(field("Source units")).toHaveCount(0);
  await click("Cancel");
  await page.getByRole("button",{name:"Discard",exact:true}).click();
  await expect.poll(()=>log("released")).toEqual([30]);
  expect(await log("applied")).toBeUndefined();
});

test("reverting and removing attachments excludes stale tokens and renumbers remaining models", async ({page}) => {
  const {editor,click,field,image,log} = await open(page,["Revert.stp","Removed.step","Shell.wrl"]);
  await click("Replace file…");
  await expect(image).toBeVisible();
  await click("Revert item");
  await expect(field("Model file")).toHaveValue("Body.step");
  await expect.poll(()=>log("released")).toEqual([30]);
  await click("Attach 3D model…");
  await click("Remove item…");
  await page.getByRole("button",{name:"Remove",exact:true}).click();
  await expect.poll(()=>log("released")).toEqual([30,31]);
  await click("Attach 3D model…");
  await expect(image).toBeVisible();
  await expect(field("Source units")).toHaveValue("2.54");
  await field("scale X").fill("2");
  await field("Source units").selectOption("25.4");
  await expect(field("scale X")).toHaveValue("20");
  await expect(field("scale Y")).toHaveValue("10");
  await expect(image).toBeVisible();
  await field("Distance units").selectOption("mil");
  await field("Size axis").selectOption("1");
  await field("Target size (mil)").fill(String(190/0.0254));
  await click("Scale uniformly");
  await expect(field("scale X")).toHaveValue("40");
  await expect(field("scale Z")).toHaveValue("20");
  await click("3D model · Body.step");
  await click("Remove item…");
  await page.getByRole("button",{name:"Remove",exact:true}).click();
  await click("3D model · TIARA-32-Shell.wrl");
  await expect(image).toBeVisible();
  expect((await log("alignments")).at(-1)).toBe(0);
  await click("Apply changes");
  await expect(editor).toHaveCount(0);
  expect(await log("applied")).toMatchObject({attachments:[32],changes:[{index:10,text:""},
    {index:null,text:expect.stringContaining("(scale (xyz 40 20 20))")}]});
  await expect.poll(()=>log("released")).toEqual([30,31,32]);
});
