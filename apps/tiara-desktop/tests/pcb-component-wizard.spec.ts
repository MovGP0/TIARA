import { expect, test, type Page } from "@playwright/test";
import { join } from "node:path";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

async function start(page: Page, initial = true)
{
  await page.setViewportSize({ width: 1360, height: 980 });
  await mockTauri(page, ({ empty, analysis, initial }) =>
  {
    const calls: { command: string; args: Record<string,unknown> }[] = [];
    let loaded = initial;
    let saved = "";
    let attempts = 0;
    const library = "Connectors.ddb";
    const shapes = Array.from({length:101}, (_,i) => ({
      id: 1000000+i, library, kind:"symbol", name: ["Signal header","Partial drawing","No contacts","Ambiguous"][i] ?? "Header " + (i+1),
    }));
    const pins = ["VCC","DATA","GND"].map((name,i) => ({
      name, number:String(i+1), electrical:"unspecified", shape:"line", hidden:false, unit:1, style:1,
      position_nm:[-5080000,(1-i)*2540000], angle:0, length_nm:2540000, name_size_nm:1100000, number_size_nm:1000000,
    }));
    const symbol = (index:number) => ({
      name:shapes[index].name, body_styles:["Standard"],
      fields:index===1?[{name:"TINA Preview",value:"Some native artwork cannot be displayed."}]:[],
      pins:index===2?[]:index===3?[pins[0],{...pins[1],name:"vcc"}]:pins,
      artwork:{ graphics:[
        { unit:1, style:1, geometry:{kind:"rectangle",start:[-2540000,3810000],end:[2540000,-3810000]},
          stroke:{width_nm:180000,color:null,pattern:"solid"},fill:{kind:"none"} },
      ],show_names:true,show_numbers:true,name_offset_nm:700000 },
    });
    let footprints = ["Header 2","Header 3","Delayed"].map((name,id) => ({id,kind:"footprint",name,library:"Sockets"}));
    Object.assign(window,{ isTauri:true, __calls:calls, __TAURI_INTERNALS__: {
      invoke: async (command:string, args:Record<string,unknown>={}) =>
      {
        calls.push({command,args:structuredClone(args)});
        if (command==="analysis_status") { return analysis; }
        if (command==="library_snapshot") { return {installed:false,totalModels:0,categories:[],groups:[]}; }
        if (command==="symbol_libraries")
        {
          return [
            {name:"Local",revision:2000000,count:1,format:"kicad_sym"},
            {name:"Other.tld",revision:3000000,count:1,format:"tld"},
            ...(loaded ? [{name:library,revision:1000000,count:shapes.length,format:"ddb"}] : []),
            ...(saved && saved!=="Local"?[{name:saved,revision:4000000,count:1,format:"kicad_sym"}]:[]),
          ];
        }
        if (command==="add_part_library")
        {
          if (!loaded) { loaded=true; return 1000000; }
          footprints = [...footprints,{id:3,kind:"footprint",name:"Imported",library:"Sockets"}];
          return 3;
        }
        if (command==="find_library_parts")
        {
          const list = args.footprintsOnly ? footprints : (loaded && args.library===library ? shapes : []);
          const results = list.filter(row => row.name.toLowerCase().includes(String(args.query).toLowerCase()));
          return {total:results.length,rows:results.slice(Number(args.offset),Number(args.offset)+100)};
        }
        if (command==="library_part") { return {asset:{kind:"symbol",data:symbol(Number(args.id)-1000000)},links:[]}; }
        if (command==="compare_library_footprint")
        {
          const id=Number(args.footprint);
          if (id===2) { await new Promise<void>(resolve => Object.assign(window,{ __resolveCheck:resolve })); }
          return { ...footprints[id], check:{
            pin_numbers:3,copper_numbers:id===0?2:3,missing:id===0?["3"]:[],extra:[],ambiguous:[],
            mapping:id===0?null:pins.map((p,i) => ({number:p.number,indices:[i],reserved:false})),
          }};
        }
        if (command==="save_pcb_component")
        {
          const request=args.request as {group:string};
          if (initial && ++attempts===1) { return null; }
          if (initial && attempts===2) { throw new Error("The selected registry is read-only."); }
          saved=request.group;
          return {name:saved,id:4000000};
        }
        return structuredClone(empty);
      },
    }});
  },{empty:emptySnapshot,analysis:emptyAnalysis,initial});
  await page.goto("/");
  await page.getByRole("menuitem",{name:"Tools",exact:true}).click();
  await page.locator('[data-command-id="mnPCBTools"]').hover();
  const command = page.locator('[data-command-id="mnPCBOnlyCompWizard"]');
  await expect(command).toBeEnabled();
  await command.click();
  const dialog = page.getByRole("dialog",{name:"PCB Component Wizard"});
  await expect(dialog).toBeVisible();
  return dialog;
}

function calls(page:Page,name:string)
{
  return page.evaluate(command => (window as unknown as {__calls:{command:string;args:Record<string,unknown>}[]})
    .__calls.filter(call => call.command===command).map(call => call.args),name);
}

test("PCB Component Wizard imports DDB on an empty sheet and creates an editable group without editing the circuit", async ({page}) =>
{
  const dialog=await start(page,false);
  const save=dialog.getByRole("button",{name:"Save…"});
  await expect(save).toBeDisabled();
  await expect(dialog.getByText("Import a .ddb file to choose a shape.")).toBeVisible();
  await dialog.getByRole("button",{name:"Import DDB…"}).click();
  await expect(dialog.getByLabel("DDB library")).toHaveValue("Connectors.ddb");
  await dialog.getByRole("listbox",{name:"DDB shapes"}).selectOption("1000000");
  await expect(dialog.getByRole("img",{name:"Symbol preview"})).toBeVisible();
  await expect(dialog.getByRole("listitem")).toHaveText(["1 VCC","2 DATA","3 GND"]);
  const group=dialog.getByLabel("New group name");
  await group.fill("Local");
  await expect(dialog.getByRole("alert")).toContainText("already exists");
  await group.fill("Headers");
  const name=dialog.getByLabel("Component name");
  for (const bad of ["!invalid","$bad","A;B","Näme","part.tsm.","path/name"]) {
    await name.fill(bad);
    await expect(save).toBeDisabled();
  }
  await name.fill("Signal connector");
  await expect(dialog.getByLabel("Add to existing registry")).not.toBeChecked();
  await expect(dialog.getByText(/matching .tcr/)).toBeVisible();
  await save.click();
  await expect(dialog).toHaveCount(0);
  expect(await calls(page,"save_pcb_component")).toEqual([{request:{
    shape:1000000,name:"Signal connector",group:"Headers",appendRegistry:false,
  }}]);
  await expect(page.getByText("Saved Signal connector in Components → Headers.")).toBeVisible();
  await expect(page.getByLabel("Component group").locator("option").filter({hasText:"Headers"})).toHaveCount(1);
  expect(await calls(page,"edit")).toEqual([]);
  expect(await calls(page,"place_library_part")).toEqual([]);
});

test("DDB page and search selection, pad checks and registry retries keep current IDs", async ({page}) =>
{
  const dialog=await start(page);
  const group=dialog.getByRole("combobox",{name:"Group",exact:true});
  await expect(group.locator("option")).toHaveText(["New group","Local"]);
  await group.selectOption("Local");
  await dialog.getByLabel("Component name").fill("Signal connector");
  const save=dialog.getByRole("button",{name:"Save…"});
  await dialog.getByRole("button",{name:"Next shapes"}).click();
  const shapes=dialog.getByRole("listbox",{name:"DDB shapes"});
  await expect(shapes.locator('option[value="1000100"]')).toHaveText("Header 101");
  await shapes.selectOption("1000100");
  await expect(save).toBeEnabled();
  await dialog.getByLabel("Search shapes").fill("signal");
  await expect(save).toBeDisabled();
  await shapes.selectOption("1000000");
  expect(await calls(page,"find_library_parts")).toContainEqual({
    query:"signal",offset:0,footprintsOnly:false,symbolsOnly:true,library:"Connectors.ddb",
  });
  await dialog.getByLabel("Assign a footprint in TIARA only").check();
  await expect(save).toBeDisabled();
  const footprints=dialog.getByRole("listbox",{name:"Session footprints"});
  await footprints.selectOption("2");
  await expect.poll(() => page.evaluate(() => typeof Reflect.get(window,"__resolveCheck"))).toBe("function");
  await footprints.selectOption("0");
  await expect(dialog.getByRole("alert")).toContainText("Missing pads: 3");
  await page.evaluate(() => Reflect.get(window,"__resolveCheck")());
  await expect(save).toBeDisabled();
  await dialog.getByRole("button",{name:"Import footprint…"}).click();
  await expect(footprints.locator('option[value="3"]')).toHaveText("Sockets:Imported");
  await dialog.getByLabel("Search footprints").fill("Header");
  await footprints.selectOption("1");
  await expect(dialog.getByText("Pin and pad numbers match")).toBeVisible();
  await dialog.getByLabel("Add to existing registry").check();
  await expect(dialog.getByText(/registry to update/)).toBeVisible();
  const screenshots=process.env.TIARA_TEXT_SCREENSHOTS;
  if (screenshots) { await dialog.screenshot({path:join(screenshots,"pcb-component-wizard.png")}); }
  await save.click();
  await expect.poll(() => calls(page,"save_pcb_component")).toHaveLength(1);
  await expect(dialog).toBeVisible();
  await expect(footprints).toHaveValue("1");
  await save.click();
  await expect(dialog.getByRole("alert")).toContainText("registry is read-only");
  await expect(dialog.getByLabel("Component name")).toHaveValue("Signal connector");
  await save.click();
  await expect(dialog).toHaveCount(0);
  expect(await calls(page,"save_pcb_component")).toEqual(Array(3).fill({request:{
    shape:1000000,footprint:1,name:"Signal connector",group:"Local",revision:2000000,appendRegistry:true,
  }}));
  expect(await calls(page,"compare_library_footprint")).toEqual([2,0,1].map(footprint => ({symbol:1000000,footprint})));
});

test("incomplete drawings and ambiguous DDB contacts block saving, Escape cancels", async ({page}) =>
{
  const dialog=await start(page);
  await dialog.getByLabel("Component name").fill("Socket");
  await dialog.getByLabel("New group name").fill("Board");
  const shapes=dialog.getByRole("listbox",{name:"DDB shapes"});
  for (const [id,message] of [["1000001","fully displayable"],["1000002","no contacts"],["1000003","distinct"]])
  {
    await shapes.selectOption(id);
    await expect(dialog.getByRole("alert")).toContainText(message);
    await expect(dialog.getByRole("button",{name:"Save…"})).toBeDisabled();
  }
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  expect(await calls(page,"save_pcb_component")).toEqual([]);
});
