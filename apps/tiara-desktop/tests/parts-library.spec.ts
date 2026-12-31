import { expect, test } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot } from "../src/types";

test("search, inspect model references and place one symbol unit from the library", async ({ page }) =>
{
  await mockTauri(page, ({ empty, analysis }) =>
  {
    let count = 0;
    const rows = [
      { id: 0, name: "Gate", library: "Logic", kind: "symbol" },
      { id: 1, name: "DIP", library: "Sockets", kind: "footprint" },
    ];
    const pin = { number: "2", name: "Y", electrical: "output", shape: "line", hidden: false, position_nm: [3000000,0], angle: 180, length_nm: 2000000, number_size_nm: 900000, name_size_nm: 900000, unit: 2, style: 0 };
    const stack = [
      { ...pin, name:"~{EN_{A}}B^{2}", number:"5", electrical:"passive", hidden:true },
      { ...pin, name:"~{EN_{A}}B^{2}", show_stack_numbers:true },
    ];
    const line = { stroke:{ width_nm:150000, pattern:"default", color:null }, fill:{kind:"none"}, unit:0 };
    const lettering = { value:"H", at:[0,3000000], angle:0, size_nm:[2000000,1000000],
      thickness_nm:120000, bold:false, italic:false, justify:[], face:null, color:null,
      box_size:null, margins:[0,0,0,0] };
    const artwork = { show_names:true, show_numbers:true, name_offset_nm:200000, graphics:[
      // Some CERN displays store their lit segments before the opaque case.
      { ...line, style:1, fill:{kind:"outline"}, geometry:{kind:"polyline",points:[[-400000,0],[400000,0],[0,200000],[-400000,0]]} },
      { ...line, style:3, fill:{kind:"outline"}, geometry:{kind:"polyline",points:[[-400000,0],[400000,0],[0,200000],[-400000,0]]} },
      { ...line, style:1, fill:{kind:"background"}, geometry:{ kind:"rectangle", start:[-1000000,1500000], end:[1000000,-1500000] } },
      { ...line, style:3, fill:{kind:"background"}, geometry:{ kind:"circle", center:[0,0], radius_nm:1000000 } },
      { ...line, style:2, geometry:{ kind:"rectangle", start:[-10000000,40000000], end:[10000000,-40000000] } },
      { ...line, style:2, geometry:{ kind:"arc", start:[0,1000000], mid:[1000000,0], end:[0,-1000000] } },
      { ...line, style:2, geometry:{ kind:"text", label:lettering } },
      { ...line, style:2, geometry:{ kind:"text", label:{...lettering, at:[0,0], size_nm:[1000000,2000000]} } },
      { ...line, style:2, geometry:{ kind:"text", label:{...lettering, at:[0,-3000000], value:"~{ENA}_{i}^{2}", bold:true, italic:true} } },
    ] };
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      if (command === "analysis_status") { return analysis; }
      if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
      if (command === "add_part_library") { return count++; }
      if (command === "find_library_parts")
      {
        const results = rows.slice(0, count).filter(row => row.name.includes(String(args.query)));
        return { rows: results, total: results.length };
      }
      if (command === "library_part" && args.id === 0)
      {
        return { asset: { kind: "symbol", data: { name: "Gate", artwork, body_styles:["Original","Inverted","IEC 60617"], fields: [{name:"Footprint",value:"Sockets:DIP"}], simulation: { pins:"2=OUT" }, pins: [
          ...stack,{...pin,unit:1,number:"1"},
          {...pin,unit:3,number:"8",hidden:true}, {...pin,unit:3,number:"7"},
          {...pin,unit:4,name:"",electrical:"passive",number:"1"},
          {...pin,unit:4,name:"",electrical:"passive",number:"4",hidden:true},
          {...pin,unit:5}, {...pin,unit:5,number:"4",hidden:true,shape:"inverted"},
          {...pin,unit:6}, {...pin,unit:6,number:"4",hidden:true,electrical:"input"},
          {...pin,unit:0,number:"9",name:"NIC",position_nm:[0,0],hidden:true,electrical:"free"},
          {...pin,unit:0,number:"3",name:"NC",hidden:true,electrical:"no_connect"},
          {...pin,unit:1,style:2,position_nm:[12000000,-40000000],number:"4",name:"V~{BAD",hidden:true,electrical:"input"},
        ] } },
          footprint_id: count === 2 ? 1 : null, links: [] };
      }
      if (command === "library_part")
      {
        return { asset: { kind: "footprint", data: { name: "DIP", pads: [], fields: [], models: [{ path: "body.step", offset_mm: [1,2,3], scale: [1,1,1], rotation_deg: [0,0,90], visible: true, opacity: 1 }] } },
          links: [{path:"body.step",status:"Unavailable"}], footprint_id: null };
      }
      if (command === "check_part_subcircuit") { return { name:"Gate", terminals:[["OUT","2"]], optionalTerminals:[["VDD","$G_DPWR"],["VSS","0"]], defaults:"gain=2" }; }
      if (command === "place_library_part")
      {
        Object.assign(window,{__placement:args});
        const drawing = { style:args.style, style_name:"IEC 60617", grid_nm:1000000, pins:stack,
          artwork:{ ...artwork, graphics:artwork.graphics.filter(g => g.style === args.style) } };
        return { ...empty, parts:[{id:1, kind:"Gate", at:args.at, rotation:"Quarter", mirrored:true,
          label:"U1", value:"Gate", hidden:false, locked:false, pins:stack.map(p => ({name:p.number,offset:{x:3,y:0}}))}],
          symbols:[{id:1,class:null,name:"Gate",available:true,notices:[],
            bounds:{left:-1,top:-1,right:3,bottom:1},primitives:[{type:"library",drawing}]}] };
      }
      return structuredClone(empty);
    } } });
  }, { empty:emptySnapshot, analysis:emptyAnalysis });
  await page.goto("/");
  await page.getByRole("button", {name:"Parts library",exact:true}).click();
  const dialog = page.getByRole("dialog",{name:"Library manager"});
  await dialog.getByText("Import file…").click();
  await expect(dialog.getByText("2=OUT")).toBeVisible();
  await expect(dialog.getByRole("button",{name:/Gate.*Logic/})).toHaveAttribute("aria-pressed","true");
  const preview = dialog.getByRole("img", {name:"Symbol preview"});
  await expect(dialog.getByText(/NIC · free · line · hidden/)).toBeVisible();
  await expect(preview.locator('[data-library-pin="9"]')).toHaveCount(0);
  await expect(dialog.getByText(/NC · no_connect · line · hidden/)).toBeVisible();
  await expect(preview.locator("title")).toHaveCount(1);
  await expect(dialog.getByText("Place on draft")).toBeEnabled();
  await expect(preview.locator("rect")).toHaveAttribute("width","20");
  await expect(preview.locator("rect")).toHaveCSS("fill","rgb(57, 53, 44)");
  // Open the serialized preview on its own, without any application CSS or theme variables.
  const standalone = await page.context().newPage();
  const markup = await preview.evaluate(svg => new XMLSerializer().serializeToString(svg));
  await standalone.goto("data:image/svg+xml;charset=utf-8," + encodeURIComponent(markup));
  await expect(standalone.locator("rect")).toHaveCSS("fill","rgb(255, 243, 199)");
  await expect(standalone.locator("[data-library-background] + polyline")).toBeVisible();
  await expect(standalone.locator("text").first()).toHaveCSS("fill","rgb(0, 0, 0)");
  await standalone.close();
  const name = preview.getByText("Y",{exact:true});
  await expect(name).toBeVisible();
  // Nanometre font sizes silently clamp in Chromium even on a visible element.
  expect(await name.evaluate(text => text.getBoundingClientRect().height)).toBeGreaterThan(8);
  expect(await preview.locator("text").first().evaluate(text => text.getBoundingClientRect().height)).toBeGreaterThan(8);
  await dialog.getByLabel("Body style").selectOption("2");
  await expect(dialog.getByText("Place on draft")).toBeDisabled();
  await expect(dialog.getByText(/Hidden pad 4 has no visible lead/)).toBeVisible();
  await expect(preview.locator("text").filter({hasText:"V~{BAD"})).toHaveCount(1);
  const letters = preview.locator("text").filter({hasText:/^H$/});
  await expect(letters).toHaveCount(2);
  const [tall,wide] = await letters.evaluateAll(rows => rows.map(t => {
    const {width,height} = t.getBoundingClientRect();
    return {width,height};
  }));
  expect(tall.height / wide.height).toBeCloseTo(2, 1);
  expect(wide.width / tall.width).toBeCloseTo(2, 1);
  await expect(letters.first()).toHaveAttribute("stroke-width","1.2");
  const marked = preview.locator("text").filter({hasText:"ENAi2"});
  await expect(marked).toHaveCSS("font-style","italic");
  await expect(marked.locator('[text-decoration="overline"]')).toHaveText("ENA");
  await expect(marked.locator('[baseline-shift="sub"]')).toHaveText("i");
  await expect(marked.locator('[baseline-shift="super"]')).toHaveText("2");
  // An 80 mm body and a lead at its lower edge used to clamp at 33.55 mm.
  const extent = await preview.evaluate(svg =>
  {
    const rect = svg.querySelector("rect")!.getBoundingClientRect();
    const lead = svg.querySelector('g[opacity="0.4"] line')!.getBoundingClientRect();
    return { ratio:rect.height/rect.width, gap:Math.hypot(rect.bottom-lead.bottom, rect.right-lead.left) };
  });
  expect(extent.ratio).toBeCloseTo(4,3);
  expect(extent.gap).toBeLessThan(0.01);
  await expect(preview.locator("path")).toHaveCSS("fill","none");
  await expect(preview.locator("path")).toHaveAttribute("d", / A 10 /);
  await dialog.getByLabel("Body style").selectOption("1");
  await dialog.getByText("Check SPICE subcircuit…").click();
  await expect(dialog.getByText("Pin 2", { exact:true })).toBeVisible();
  await expect(dialog.getByRole("heading", { name: "Optional terminal defaults" })).toBeVisible();
  await expect(dialog.getByText("$G_DPWR", { exact: true })).toBeVisible();
  await expect(dialog.getByText("Parameters gain=2")).toBeVisible();
  await dialog.getByText("Import folder…").click();
  await expect(dialog.getByText("0, 0, 90")).toBeVisible();
  await expect(dialog.getByText("Unavailable")).toBeVisible();
  await expect(dialog.getByText("Place on draft")).toBeDisabled();
  await dialog.getByRole("searchbox").fill("Gate");
  const gate = dialog.getByRole("button",{name:/Gate.*Logic/});
  await gate.click();
  await dialog.getByText("View linked footprint").click();
  await expect(dialog.getByRole("heading",{name:"DIP"})).toBeVisible();
  await gate.click();
  for (const [unit, title] of [["3","7, 8 Y"], ["4","1, 4"]])
  {
    await dialog.getByLabel("Unit").selectOption(unit);
    await expect(dialog.getByText("Place on draft")).toBeEnabled();
    await expect(dialog.getByText(/2 physical pins share 1 connection point/)).toBeVisible();
    await expect(preview.locator("title")).toHaveText(title);
    await expect(preview.locator("[data-library-pin]")).toHaveCount(1);
  }
  for (const unit of ["5","6"])
  {
    await dialog.getByLabel("Unit").selectOption(unit);
    await expect(dialog.getByText("Place on draft")).toBeDisabled();
    await expect(dialog.getByText(/Hidden pad 4 overlaps pad 2/)).toBeVisible();
  }
  await dialog.getByLabel("Unit").selectOption("2");
  await dialog.getByLabel("Body style").selectOption({label:"IEC 60617"});
  await dialog.getByLabel("Unit").selectOption("3");
  await expect(dialog.getByLabel("Body style")).toHaveValue("3");
  await dialog.getByLabel("Unit").selectOption("2");
  await expect(dialog.getByText(/2 physical pins share 1 connection point/)).toBeVisible();
  await expect(preview.locator("title")).toHaveText("2, 5 ~{EN_{A}}B^{2}");
  await expect(preview.locator("text").first().locator("tspan")).toHaveText(["2","5"]);
  await expect(preview.locator("text").last()).toHaveText("ENAB2");
  await expect(preview.locator('tspan[text-decoration="overline"]')).toHaveText("ENA");
  await expect(preview.locator('tspan[baseline-shift="sub"]')).toHaveText("A");
  await expect(preview.locator('tspan[baseline-shift="super"]')).toHaveText("2");
  await expect(preview.locator("circle[r='10']")).toBeVisible();
  await dialog.getByText("Place on draft").click();
  await expect(dialog).toHaveCount(0);
  await page.locator(".schematic").click({position:{x:140,y:150}});
  await expect.poll(() => page.evaluate(() => (window as unknown as {__placement: unknown}).__placement)).toMatchObject({id:0,unit:2,style:3});
  const body = page.locator(".schematic [data-library-unit='3']");
  await expect(body.locator("title")).toHaveText("2, 5 ~{EN_{A}}B^{2}");
  await expect(page.locator(".schematic [data-part-geometry] .pin")).toHaveCount(1);
  await expect(body.locator("text").first().locator("tspan")).toHaveText(["2","5"]);
  await expect(body.locator('tspan[text-decoration="overline"]')).toHaveText("ENA");
  await expect(body.locator("circle[r='10']")).toBeVisible();
  await expect(body.locator("rect")).toHaveCount(0);
  const position = await body.evaluate(node =>
  {
    const endpoint = node.querySelector("circle[r='1.8']")!.getBoundingClientRect();
    const pin = node.closest("[data-part-geometry]")!.querySelector(".pin")!.getBoundingClientRect();
    return Math.hypot(endpoint.x + endpoint.width / 2 - pin.x - pin.width / 2,
      endpoint.y + endpoint.height / 2 - pin.y - pin.height / 2);
  });
  expect(position).toBeLessThan(0.01);
  const background = body.locator("[data-library-background]");
  await expect(body.locator("[data-library-background] + polyline")).toBeVisible();
  await expect(background).toHaveCSS("fill","rgb(57, 53, 44)");
  await expect(body.locator("text").first()).toHaveCSS("fill","rgb(199, 203, 215)");
  await page.getByRole("button", { name: "Toggle theme" }).click();
  await expect(background).toHaveCSS("fill","rgb(255, 243, 199)");
  await expect(body.locator("text").first()).toHaveCSS("fill","rgb(68, 78, 101)");
});

test("pinless board hardware can be placed but drawings and empty electrical units stay preview only", async ({page}) =>
{
  await mockTauri(page, ({empty,analysis}) =>
  {
    const graphic = { unit:1, style:1, stroke:{width_nm:150000,pattern:"solid",color:null}, fill:{kind:"none"},
      geometry:{kind:"rectangle",start:[-1270000,1270000],end:[1270000,-1270000]} };
    const artwork = { show_names:false, show_numbers:false, name_offset_nm:0, graphics:[graphic,{...graphic,style:2}] };
    const base = { pins:[], fields:[], include_in_bom:true, on_board:true, exclude_from_sim:true,
      simulation:null, artwork, body_styles:["Standard","IEC 60617"] };
    const parts = [
      { ...base, name:"Core" },
      { ...base, name:"Graphic", include_in_bom:false },
      { ...base, name:"Offboard", on_board:false },
      { ...base, name:"Simulated", exclude_from_sim:false },
      { ...base, name:"Blank", artwork:{...artwork,graphics:[]} },
      { ...base, name:"Supply", power:"global" },
      { ...base, name:"Bonded", bonds:[["1","2"]] },
      { ...base, name:"Package", package_bonds:[[[1,"1"],[2,"2"]]] },
      { ...base, name:"Other unit", pins:[{unit:2,style:0,number:"1",name:"A",electrical:"input",
        shape:"line",hidden:false,angle:0,position_nm:[0,0],length_nm:1270000,name_size_nm:900000,number_size_nm:900000}] },
      { ...base, name:"Mounts", pins:[{unit:2,style:0,number:"1",name:"A",electrical:"passive",
        shape:"line",hidden:false,angle:0,position_nm:[0,0],length_nm:1270000,name_size_nm:900000,number_size_nm:900000}] },
      { ...base, name:"Other style", pins:[{unit:1,style:2,number:"1",name:"A",electrical:"passive",
        shape:"line",hidden:false,angle:0,position_nm:[0,0],length_nm:1270000,name_size_nm:900000,number_size_nm:900000}] },
    ];
    const rows = parts.map(({name},id) => ({id,name,library:"Hardware",kind:"symbol"}));
    Object.assign(window, {isTauri:true,__TAURI_INTERNALS__:{ invoke:async (command:string,args:Record<string,unknown> = {}) =>
    {
      if (command === "analysis_status") { return analysis; }
      if (command === "library_snapshot") { return {installed:false,totalModels:0,categories:[],groups:[]}; }
      if (command === "find_library_parts") { return {rows,total:rows.length}; }
      if (command === "library_part") { return {asset:{kind:"symbol",data:parts[Number(args.id)]},footprint_id:null,links:[]}; }
      if (command === "place_library_part") { Object.assign(window,{__placement:args}); }
      return empty;
    } } });
  }, {empty:emptySnapshot,analysis:emptyAnalysis});
  await page.goto("/");
  await page.getByRole("button",{name:"Parts library",exact:true}).click();
  const dialog = page.getByRole("dialog",{name:"Library manager"});
  const place = dialog.getByRole("button",{name:"Place on draft"});
  for (const name of ["Graphic","Offboard","Simulated","Blank","Supply","Bonded","Package","Other unit","Other style"])
  {
    await dialog.getByRole("button",{name:new RegExp(name + ".*Hardware")}).click();
    await expect(dialog.getByRole("heading",{name,exact:true})).toBeVisible();
    await expect(dialog.getByText(/Preview only/)).toBeVisible();
    await expect(place).toBeDisabled();
  }
  await dialog.getByRole("button",{name:/Mounts.*Hardware/}).click();
  await expect(dialog.getByText(/mechanical part has no electrical pins/)).toBeVisible();
  await expect(place).toBeEnabled();
  await dialog.getByRole("button",{name:/Core.*Hardware/}).click();
  await expect(dialog.getByText(/mechanical part has no electrical pins/)).toBeVisible();
  await expect(place).toBeEnabled();
  await dialog.getByLabel("Body style").selectOption("2");
  await place.click();
  await page.locator(".schematic").click({position:{x:140,y:150}});
  await expect.poll(() => page.evaluate(() => (window as unknown as {__placement:unknown}).__placement))
    .toMatchObject({id:0,unit:1,style:2});
});

test("artwork-only units preview first and changing units preserves only compatible choices", async ({page}) =>
{
  await mockTauri(page, ({empty,analysis}) =>
  {
    const functions = [{name:"D",electrical:"input",shape:"line"},{name:"Clock",electrical:"input",shape:"clock"},
      {name:"Reserved",electrical:"no_connect",shape:"line"}];
    const pin = { ...functions[0], functions, number:"1", hidden:false, angle:0, position_nm:[-3000000,0],
      length_nm:2000000, number_size_nm:900000, name_size_nm:900000, style:0 };
    const circle = { stroke:{ width_nm:150000, pattern:"default", color:null }, fill:{kind:"none"},
      geometry:{kind:"circle",center:[0,0],radius_nm:1000000} };
    const artwork = { show_names:true, show_numbers:true, name_offset_nm:200000,
      graphics:[{...circle,unit:2,style:2},{...circle,unit:9,style:1}] };
    const data = { name:"Display", pins:[{...pin,unit:4},{...pin,unit:5}], artwork, fields:[], body_styles:["Standard","IEC 60617"] };
    Object.assign(window, { isTauri:true, __TAURI_INTERNALS__:{ invoke:async (command:string) =>
    {
      if (command === "analysis_status") { return analysis; }
      if (command === "library_snapshot") { return {installed:false,totalModels:0,categories:[],groups:[]}; }
      if (command === "find_library_parts") { return {rows:[{id:0,name:data.name,library:"Optics",kind:"symbol"}],total:1}; }
      if (command === "library_part") { return {asset:{kind:"symbol",data},footprint_id:null,links:[]}; }
      return empty;
    } } });
  }, {empty:emptySnapshot,analysis:emptyAnalysis});
  await page.goto("/");
  await page.getByRole("button",{name:"Parts library",exact:true}).click();
  const dialog = page.getByRole("dialog",{name:"Library manager"});
  await dialog.getByRole("button",{name:/Display.*Optics/}).click();
  const unit = dialog.getByLabel("Unit");
  const style = dialog.getByLabel("Body style");
  await expect(unit).toHaveValue("2");
  await expect(style).toHaveValue("2");
  await expect(style.locator("option[value='1']")).toHaveJSProperty("disabled", true);
  await expect(dialog.getByText(/Preview only/)).toBeVisible();
  await expect(dialog.getByRole("img",{name:"Symbol preview"}).locator("circle")).toBeVisible();
  await expect(dialog.getByText("Place on draft")).toBeDisabled();
  await unit.selectOption("4");
  await expect(style).toHaveValue("2");
  await expect(dialog.getByText("Place on draft")).toBeEnabled();
  const role = dialog.getByLabel("Pin 1 function");
  const cross = dialog.locator('[data-library-pin="1"] [data-library-no-connect]');
  await expect(cross).toHaveCount(0);
  await role.selectOption("2");
  await expect(cross).toBeVisible();
  await role.selectOption("1");
  await expect(cross).toHaveCount(0);
  await unit.selectOption("5");
  await expect(style).toHaveValue("2");
  await expect(role).toHaveValue("0");
  await unit.selectOption("9");
  await expect(style).toHaveValue("1");
  await expect(style.locator("option[value='2']")).toHaveJSProperty("disabled", true);
  await expect(dialog.getByText("Place on draft")).toBeDisabled();
});

test("visible power pads stay wired and share a lead with a hidden thermal pad", async ({page}) =>
{
  await mockTauri(page, ({empty,analysis}) =>
  {
    const lead = { name:"GND", electrical:"power_in", shape:"line", hidden:false, unit:1, style:1,
      angle:90, position_nm:[0,-2540000], length_nm:2540000, number_size_nm:1000000, name_size_nm:1000000 };
    const pins = [{...lead, number:"2"}, {...lead, number:"3"}, {...lead, number:"9", electrical:"passive", hidden:true}];
    const artwork = { show_names:true, show_numbers:true, name_offset_nm:200000, graphics:[] };
    const rows = ["Ground","Mismatch","Unconnected"].map((name,id) => ({id,name,library:"Regulators",kind:"symbol"}));
    Object.assign(window, {isTauri:true, __TAURI_INTERNALS__:{ invoke:async (command:string,args:Record<string,unknown>={}) =>
    {
      if (command === "analysis_status") { return analysis; }
      if (command === "library_snapshot") { return {installed:false,totalModels:0,categories:[],groups:[]}; }
      if (command === "find_library_parts") { return {rows,total:rows.length}; }
      if (command === "library_part")
      {
        const id = Number(args.id);
        const pads = id === 1 ? [pins[0],{...pins[1],name:"VIN"}] :
          id === 2 ? pins.slice(0,2).map(p => ({...p,electrical:"no_connect"})) : pins;
        return {asset:{kind:"symbol",data:{name:rows[id].name,artwork,body_styles:["Standard"],fields:[],pins:pads}},
          footprint_id:null,links:[]};
      }
      if (command === "place_library_part")
      {
        const drawing = {style:1,style_name:"Standard",grid_nm:1270000,pins,artwork};
        return {...empty, parts:[{id:1,kind:"Ground",at:args.at,rotation:"Quarter",mirrored:true,
          label:"U1",value:"Ground",hidden:false,locked:false,pins:pins.map(p => ({name:p.number,offset:{x:0,y:2}}))}],
          symbols:[{id:1,class:null,name:"Ground",available:true,notices:[],
            bounds:{left:-1,top:-1,right:1,bottom:2},primitives:[{type:"library",drawing}]}]};
      }
      return structuredClone(empty);
    }}});
  },{empty:emptySnapshot,analysis:emptyAnalysis});
  await page.goto("/");
  await page.getByRole("button",{name:"Parts library",exact:true}).click();
  const dialog = page.getByRole("dialog",{name:"Library manager"});
  const place = dialog.getByText("Place on draft");
  for (const [part,reason] of [["Mismatch","pin names differ"],["Unconnected","no-connect pads"]])
  {
    await dialog.getByRole("button",{name:new RegExp(part+".*Regulators")}).click();
    await expect(place).toBeDisabled();
    await expect(dialog.getByText(new RegExp("Pads 2 and 3 overlap but "+reason))).toBeVisible();
  }
  await dialog.getByRole("button",{name:/Ground.*Regulators/}).click();
  await expect(dialog.getByText(/3 physical pins share 1 connection point/)).toBeVisible();
  await expect(dialog.getByText("Hidden power inputs")).toHaveCount(0);
  const preview=dialog.getByRole("img",{name:"Symbol preview"});
  await expect(preview.locator("title")).toHaveText("2, 3, 9 GND");
  await expect(preview.locator("tspan")).toHaveText(["2","3"]);
  await place.click();
  await page.locator(".schematic").click({position:{x:150,y:160}});
  const sheet = page.locator(".schematic [data-part-geometry]");
  await expect(sheet.locator(".pin")).toHaveCount(1);
  await expect(sheet.locator("[data-library-pin] title")).toHaveText("2, 3, 9 GND");
});

test("preview, place and reassign an alternate pin without changing the physical pad", async ({page}) =>
{
  await mockTauri(page, ({ empty, analysis }) =>
  {
    const artwork = { show_names:true, show_numbers:true, name_offset_nm:200000, graphics:[] };
    const pins = Array.from({length:8},(_,n) =>
    {
      const functions = [
        {name:"D"+n, electrical:"input", shape:"line"},
        {name:"CLK"+n, electrical:"output", shape:"clock"},
      ];
      return { ...functions[0], functions, number:String(n+1), hidden:false, position_nm:[-3000000,n*3000000],
        angle:0, length_nm:2000000, number_size_nm:900000, name_size_nm:900000, unit:1, style:0 };
    });
    let chosen = 0;
    Object.assign(window, { isTauri:true, __TAURI_INTERNALS__: { invoke: async (command:string,args:Record<string,unknown> = {}) =>
    {
      if (command === "analysis_status") { return analysis; }
      if (command === "library_snapshot") { return {installed:false,totalModels:0,categories:[],groups:[]}; }
      if (command === "add_part_library") { return 0; }
      if (command === "find_library_parts") { return {rows:[{id:0,name:"Mux",library:"Logic",kind:"symbol"}],total:1}; }
      if (command === "library_part") { return {asset:{kind:"symbol",data:{name:"Mux",pins,artwork,fields:[],body_styles:["A","B"]}},links:[],footprint_id:null}; }
      if (command === "place_library_part" || command === "edit")
      {
        if (command === "place_library_part")
        {
          Object.assign(window,{__placement:args});
          chosen=(args.functions as [string,number][])[0][1];
        }
        else
        {
          const edit=args.edit as {choice:number};
          Object.assign(window,{__assignment:edit});
          chosen=edit.choice;
        }
        const resolved=pins.map((pin,i) => i===3 ? {...pin,...pin.functions[chosen],function:chosen} : pin);
        const drawing={style:1,style_name:"A",grid_nm:1000000,artwork,pins:resolved};
        const catalogue={name:"Mux",category:"Logic",symbol:{Library:{unit:1,drawing,fields:[],numbers:[],pin_names:[]}}};
        return {...empty,interactiveOwner:"test:sheet", selected:[1], parts:[{id:1,catalogue,kind:"Mux",at:{x:12,y:26},
          label:"U1",value:"Mux",hidden:false,locked:false,rotation:"None",mirrored:false,
          pins:pins.map((p,n)=>({name:p.number,offset:{x:-3,y:-3*n}}))}],
          symbols:[{id:1,class:null,name:"Mux",available:true,notices:[],
            bounds:{left:-3,top:-21,right:3,bottom:0},primitives:[{type:"library",drawing}]}]};
      }
      return structuredClone(empty);
    } } });
  }, {empty:emptySnapshot,analysis:emptyAnalysis});
  await page.goto("/");
  await page.getByRole("button",{name:"Parts library",exact:true}).click();
  const dialog=page.getByRole("dialog",{name:"Library manager"});
  await dialog.getByText("Import file…").click();
  const preview=dialog.getByRole("img",{name:"Symbol preview"});
  const role=dialog.getByLabel("Pin 4 function");
  await dialog.getByLabel("Filter pin functions").fill("clk3");
  await expect(dialog.getByLabel("Pin 3 function")).toHaveCount(0);
  const bounds = () => preview.evaluate(svg => svg.getAttribute("viewBox")!.split(" ").map(Number));
  const whole = await bounds();
  async function expectWholeSymbol()
  {
    // Chromium rounds glyph bounds differently at each zoom level. Compare
    // geometry within one drawing unit and require every lead to fit.
    const current = await bounds();
    current.forEach((value,i) => expect(Math.abs(value-whole[i])).toBeLessThan(1));
    expect(await preview.evaluate(svg =>
    {
      const area = svg.getBoundingClientRect();
      return [...svg.querySelectorAll("line")].every(line =>
      {
        const rect = line.getBoundingClientRect();
        return rect.left >= area.left && rect.right <= area.right && rect.top >= area.top && rect.bottom <= area.bottom;
      });
    })).toBe(true);
  }
  const zoom = dialog.getByRole("button",{name:"Zoom to pin 4"});
  await zoom.click();
  await expect(zoom).toHaveAttribute("aria-pressed","true");
  await expect(role).toHaveValue("0");
  expect((await bounds())[3]).toBeLessThan(whole[3]/2);
  await role.selectOption("1");
  await expect(preview.getByText("CLK3",{exact:true})).toBeVisible();
  await expect(preview.locator("path")).toHaveCount(1);
  await dialog.getByLabel("Body style").selectOption("2");
  await expect(role).toHaveValue("0");
  await expectWholeSymbol();
  await zoom.click();
  await dialog.getByRole("button",{name:"Show whole symbol"}).click();
  await expectWholeSymbol();
  await expect(preview.locator("path")).toHaveCount(0);
  await dialog.getByLabel("Body style").selectOption("1");
  await role.selectOption("1");
  await dialog.getByText("Place on draft").click();
  await page.locator(".schematic").click({position:{x:140,y:150}});
  await expect.poll(()=>page.evaluate(()=>Reflect.get(window,"__placement"))).toMatchObject({functions:[["4",1]]});
  const panel=page.getByLabel("Properties panel");
  await expect(panel.getByLabel("Pin 4 function")).toHaveValue("1");
  await panel.getByLabel("Pin 4 function").selectOption("0");
  await expect.poll(()=>page.evaluate(()=>Reflect.get(window,"__assignment"))).toEqual({
    type:"pinFunction",owner:"test:sheet",id:1,number:"4",previous:1,choice:0,
  });
  await expect(panel.getByLabel("Pin 4 function")).toHaveValue("0");
  await expect(page.locator(".schematic [data-library-unit] title").filter({hasText:"4 D3"})).toHaveCount(1);
});

test("separate library units only join an explicitly selected package", async ({ page }) =>
{
  await mockTauri(page, ({ empty, analysis }) =>
  {
    const artwork = { show_names: true, show_numbers: true, name_offset_nm: 200000, graphics: [] };
    const bonds = [[[3, "8"], [1, "1"], [2, "15"]]];
    const lead = { number: "1", name: "Cx", electrical: "passive", shape: "line", hidden: false,
      position_nm: [-5080000, 0], angle: 0, length_nm: 2540000, number_size_nm: 900000, name_size_nm: 900000, unit: 1, style: 0 };
    const pins = [lead, { ...lead, unit: 2, number: "15" }, { ...lead, unit: 3, number: "8", name: "VSS", electrical: "power_in" }];
    const drawing = { style: 1, style_name: "Standard", grid_nm: 1270000, artwork, pins: [lead], package: { instance: 11, bonds } };
    const catalogue = { name: "14538", category: "4xxx", symbol: { Library: { unit: 1, drawing, fields: [], numbers: ["1"], pin_names: ["Cx"] } } };
    const part = { id: 11, catalogue, kind: "14538", at: { x: 30, y: 30 }, label: "U7", value: "14538", hidden: false,
      locked: false, rotation: "None", mirrored: false, pins: [{ name: "1", offset: { x: -4, y: 0 } }] };
    const draft = { ...empty, interactiveOwner: "test:sheet", selected: [11], parts: [part] };
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      if (command === "analysis_status") { return analysis; }
      if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
      if (command === "find_library_parts") { return { rows: [{ id: 0, name: "14538", library: "4xxx", kind: "symbol" }], total: 1 }; }
      if (command === "library_part") { return { library: "4xxx", links: [], footprint_id: null, asset: { kind: "symbol",
        data: { name: "14538", pins, package_bonds: bonds, artwork, fields: [{ name: "TIARA_PackageBonds", value: "8,1,15" }], body_styles: ["Standard"] } } }; }
      if (command === "place_library_part") { Object.assign(window, { placedPackage: args }); }
      return structuredClone(draft);
    } } });
  }, { empty: emptySnapshot, analysis: emptyAnalysis });
  await page.goto("/");
  await page.getByRole("button", { name: "Parts library", exact: true }).click();
  const dialog = page.getByRole("dialog",{name:"Library manager" });
  await dialog.getByRole("button", { name: /14538.*4xxx/ }).click();
  const picker = dialog.getByRole("combobox", { name: "Package", exact: true });
  await expect(picker).toHaveValue("");
  await expect(picker.locator('option[value="11"]')).toHaveJSProperty("disabled", true);
  await dialog.getByRole("combobox", { name: "Unit", exact: true }).selectOption("2");
  await expect(picker.locator('option[value="11"]')).toHaveText("#11 · U7");
  await expect(dialog.getByText("TIARA_PackageBonds")).toHaveCount(0);
  await expect(dialog.getByRole("group", { name: "Package connections" })).toContainText("Unit 3 pad 8");
  await picker.selectOption("11");
  await dialog.getByText("Place on draft").click();
  await page.locator(".schematic").click({ position: { x: 140, y: 150 } });
  await expect.poll(() => page.evaluate(() => Reflect.get(window, "placedPackage"))).toMatchObject({ package: { instance: 11, owner: "test:sheet" }, unit: 2 });
  await expect(page.getByLabel("Properties panel").getByRole("group", { name: "Package connections" })).toContainText("Package #11");
});

test("internal connections follow the selected unit and survive placement in Properties", async ({page}) =>
{
  await mockTauri(page, ({ empty, analysis }) =>
  {
    const artwork={ show_names:true, show_numbers:true, name_offset_nm:200000, graphics:[] };
    const lead={number:"1",name:"A",electrical:"passive",shape:"line",hidden:false,position_nm:[-5080000,0],
      angle:0,length_nm:2540000,number_size_nm:900000,name_size_nm:900000,unit:1,style:0};
    const pads=[lead,{...lead, number:"3",name:"A_HS",position_nm:[-5080000,-2540000]}];
    const bonds=[["1","3"]];
    const rows=[{id:0,name:"LED",library:"Lights",kind:"symbol"}];
    Object.assign(window,{isTauri:true,__TAURI_INTERNALS__:{ invoke:async(command:string,args:Record<string,unknown>={}) =>
    {
      if (command==="analysis_status") { return analysis; }
      if (command==="library_snapshot") { return {installed:false,totalModels:0,categories:[],groups:[]}; }
      if (command==="add_part_library") { return 0; }
      if (command==="find_library_parts") { return {rows,total:1}; }
      if (command==="library_part") {
        const pins=[...pads,{...lead,unit:2,number:"4"}];
        return {asset:{kind:"symbol",data:{name:"LED",pins,bonds,artwork,fields:[{name:"TIARA_Bonds",value:"1,3"}],
          body_styles:["Standard","IEC 60617"]}},links:[],footprint_id:null};
      }
      if (command==="place_library_part") {
        const drawing={style:2,style_name:"IEC 60617",grid_nm:1270000,artwork,pins:pads,bonds};
        const catalogue={name:"LED",category:"Lights",symbol:{Library:{unit:1,drawing,fields:[],numbers:["1","3"],pin_names:["A","A_HS"]}}};
        return {...empty,interactiveOwner:"test:sheet", selected:[1], parts:[{id:1,catalogue,kind:"LED",at:args.at,
          label:"D1",value:"LED",hidden:false,locked:false,rotation:"None",mirrored:false,
          pins:[{name:"1",offset:{x:-4,y:0}},{name:"3",offset:{x:-4,y:2}}]}],
          symbols:[{id:1,class:null,name:"LED",available:true,notices:[],
            bounds:{left:-4,top:0,right:0,bottom:3},primitives:[{type:"library",drawing}]}]};
      }
      return structuredClone(empty);
    }}});
  },{empty:emptySnapshot,analysis:emptyAnalysis});
  await page.goto("/");
  await page.getByRole("button",{name:"Parts library",exact:true}).click();
  const dialog=page.getByRole("dialog",{name:"Library manager"});
  await dialog.getByText("Import file…").click();
  await dialog.getByRole("button",{name:/LED.*Lights/}).click();
  const group=dialog.getByRole("group",{name:"Internal connections"});
  await expect(group.getByRole("listitem")).toHaveText("1 (A) ↔ 3 (A_HS)");
  await expect(dialog.getByText("TIARA_Bonds")).toHaveCount(0);
  const unit=dialog.getByRole("combobox",{name:"Unit",exact:true});
  await unit.selectOption("2");
  await expect(group).toHaveCount(0);
  await unit.selectOption("1");
  await dialog.getByLabel("Body style").selectOption("2");
  await expect(group).toBeVisible();
  await dialog.getByText("Place on draft").click();
  await page.locator(".schematic").click({position:{x:140,y:150}});
  const saved=page.getByLabel("Properties panel").getByRole("group",{name:"Internal connections"});
  await expect(saved.getByRole("listitem")).toHaveText("1 (A) ↔ 3 (A_HS)");
  expect(await saved.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
  await expect(page.locator(".schematic [data-part-geometry] .pin")).toHaveCount(2);
});

test("hidden power uses a named pad outside the physical terminal list", async ({page}) =>
{
  await mockTauri(page, ({ empty, analysis }) =>
  {
    const artwork={ show_names:true,show_numbers:true,name_offset_nm:200000,graphics:[] };
    const input={number:"5",name:"1D",electrical:"input",shape:"line",hidden:false,position_nm:[-5080000,-10160000],
      angle:0,length_nm:2540000,number_size_nm:900000,name_size_nm:900000,unit:1,style:1};
    const supply={...input, unit:0, number:"14", name:"VCC", electrical:"power_in", hidden:true};
    const rows=["Gate","Ambiguous"].map((name,id)=>({id,name,library:"Logic",kind:"symbol"}));
    Object.assign(window,{isTauri:true,__TAURI_INTERNALS__:{ invoke:async(command:string,args:Record<string,unknown>={}) =>
    {
      if (command==="analysis_status") { return analysis; }
      if (command==="library_snapshot") { return {installed:false,totalModels:0,categories:[],groups:[]}; }
      if (command==="add_part_library") { return 0; }
      if (command==="find_library_parts") { return {rows,total:2}; }
      if (command==="library_part")
      {
        const name=rows[Number(args.id)].name;
        const pins=[{...supply,name:args.id===0?"VCC":"Mech"},input];
        return {asset:{kind:"symbol",data:{name,pins,artwork,fields:[],body_styles:["A"]}},links:[],footprint_id:null};
      }
      if (command==="place_library_part")
      {
        const drawing={style:1,style_name:"A",grid_nm:1270000,artwork,pins:[input],supplies:[supply]};
        const catalogue={name:"Gate",category:"Logic",symbol:{Library:{unit:1,drawing,fields:[],numbers:["5","14"],pin_names:["1D","VCC"]}}};
        return {...empty,interactiveOwner:"test:sheet", selected:[1], parts:[{id:1,catalogue,kind:"Gate",at:args.at,
          label:"U1",value:"Gate",hidden:false,locked:false,rotation:"None",mirrored:false,pins:[{name:"5",offset:{x:-4,y:8}}]}],
          symbols:[{id:1,class:null,name:"Gate",available:true,notices:[],
            bounds:{left:-4,top:0,right:0,bottom:9},primitives:[{type:"library",drawing}]}]};
      }
      return structuredClone(empty);
    }}});
  },{empty:emptySnapshot,analysis:emptyAnalysis});
  await page.goto("/");
  await page.getByRole("button",{name:"Parts library",exact:true}).click();
  const dialog=page.getByRole("dialog",{name:"Library manager"});
  await dialog.getByText("Import file…").click();
  const place=dialog.getByText("Place on draft");
  await dialog.getByRole("button",{name:/Ambiguous.*Logic/}).click();
  await expect(place).toBeDisabled();
  await expect(dialog.getByText(/Cannot safely identify/)).toBeVisible();
  await dialog.getByRole("button",{name:/Gate.*Logic/}).click();
  await expect(place).toBeEnabled();
  await expect(dialog.locator(".power-pins li")).toHaveText("Pad 14VCC");
  await expect(dialog.getByRole("img",{name:"Symbol preview"}).locator("title")).toHaveText("5 1D");
  await place.click();
  await page.locator(".schematic").click({position:{x:140,y:150}});
  await expect(page.getByLabel("Properties panel").locator(".power-pins li")).toHaveText("Pad 14VCC");
  await expect(page.locator(".schematic [data-part-geometry] .pin")).toHaveCount(1);
});

test("check a linked package and compare a candidate without changing the symbol", async ({ page }) =>
{
  await mockTauri(page, ({ empty, analysis }) =>
  {
    const rows = [
      { id: 0, name: "Display", library: "Modules", kind: "symbol" },
      { id: 1, name: "Unlinked", library: "Modules", kind: "symbol" },
      { id: 2, name: "Corners", library: "LCD", kind: "footprint" },
      { id: 3, name: "Header", library: "LCD", kind: "footprint" },
    ];
    const pin = { electrical:"passive", shape:"line", hidden:false, angle:0, length_nm:2000000,
      number_size_nm:900000, name_size_nm:900000, style:0 };
    const artwork = { show_names:true, show_numbers:true, name_offset_nm:200000, graphics:[] };
    const pins = [1,2].map(unit => ({ ...pin, unit, position_nm:[0,0], number:String(unit), name:"P"+unit }));
    const counts = { pin_numbers:2, copper_numbers:2, ambiguous:[], unnumbered_pins:0, unnumbered_copper:0, non_copper:[] };
    Object.assign(window, { isTauri:true, __TAURI_INTERNALS__:{ invoke:async (command:string, args:Record<string,unknown> = {}) =>
    {
      if (command === "analysis_status") { return analysis; }
      if (command === "library_snapshot") { return { installed:false, totalModels:0, categories:[], groups:[] }; }
      if (command === "add_part_library") { return 0; }
      if (command === "find_library_parts")
      {
        const results = rows.filter(row => (!args.footprintsOnly || row.kind === "footprint") && row.name.includes(String(args.query)));
        return { rows:results, total:results.length };
      }
      if (command === "library_part")
      {
        const row = rows[Number(args.id)];
        const linked = row.id === 0;
        return { asset:{ kind:"symbol", data:{ name:row.name, artwork, fields:[{ name:"Pin Count", value:linked ? "3" : "7" }], body_styles:["Original","IEC"], pins, on_board:true } },
          links:[], footprint_id:linked ? 2 : null, footprint_issue:null,
          footprint_check:linked ? { library:"LCD", name:"Corners", check:{ ...counts, missing:["2"], extra:["8"], mapping:null } } : null };
      }
      if (command === "compare_library_footprint" && args.footprint === 3 && (args.symbol === 0 || args.symbol === 1))
      {
        if (args.symbol === 1) {
          return { library:"LCD", name:"Header", check:{ ...counts, copper_numbers:1, missing:[], extra:[],
            external_pins:["2"], mapping:[{number:"1", indices:[0], reserved:false}] } };
        }
        return { library:"LCD", name:"Header", check:{ ...counts, missing:[], extra:[],
          mapping:[{number:"1", indices:[0,2], reserved:false},{number:"2", indices:[1], reserved:true}] } };
      }
      return structuredClone(empty);
    } } });
  }, { empty:emptySnapshot, analysis:emptyAnalysis });
  await page.goto("/");
  await page.getByRole("button",{name:"Parts library",exact:true}).click();
  const dialog = page.getByRole("dialog",{name:"Library manager"});
  const note = dialog.locator(".pad-result").getByRole("note");
  await dialog.getByText("Import file…").click();
  await expect(dialog.getByText("Missing pads · 2")).toBeVisible();
  await expect(note).toHaveText("Catalogue Pin Count 3 differs from the symbol. Pad mapping is incomplete.");
  await expect(dialog.getByText("Extra pads · 8")).toBeVisible();
  await expect(dialog.getByText("Place on draft")).toBeEnabled();
  await dialog.getByText("Compare footprint…").click();
  await expect(dialog.locator(".pad-options button")).toHaveCount(2);
  const search = dialog.getByLabel("Search footprints");
  await search.fill("Header");
  await search.press("Enter");
  await expect(dialog.locator(".pad-options button")).toHaveCount(1);
  await dialog.getByText("LCD:Header").click();
  await expect(dialog.getByText("Pin and pad numbers match")).toBeVisible();
  const repeated = "Catalogue Pin Count 3 matches the 3 copper lands across 2 pad numbers.";
  await expect(note).toHaveText(repeated);
  await dialog.getByLabel("Unit").selectOption("2");
  await dialog.getByLabel("Body style").selectOption("2");
  await expect(dialog.getByText("Reserved no-connects · 2")).toBeVisible();
  await expect(dialog.getByText("Multiple pads per number · 1")).toBeVisible();
  await expect(note).toHaveText(repeated);
  await dialog.getByText("Clear comparison").click();
  await expect(dialog.getByText("Missing pads · 2")).toBeVisible();
  await expect(note).toHaveText("Catalogue Pin Count 3 differs from the symbol. Pad mapping is incomplete.");
  await dialog.getByText("Unlinked").click();
  await expect(dialog.getByText("Missing pads · 2")).toHaveCount(0);
  await expect(note).toHaveCount(0);
  await dialog.getByText("Compare footprint…").click();
  await dialog.getByText("LCD:Header").click();
  await expect(dialog.getByText("PCB pin and pad numbers match")).toBeVisible();
  await expect(dialog.getByText("Wire separately off the PCB · 2")).toBeVisible();
  await expect(note).toContainText("Catalogue Pin Count 7 differs from the symbol.");
  await expect(note).toContainText("1 copper land and 1 off-board pin");
  await dialog.locator(".parts-index").getByText("Display").click();
  await expect(dialog.getByText("Wire separately off the PCB · 2")).toHaveCount(0);
  await expect(dialog.getByText("Missing pads · 2")).toBeVisible();
  await expect(note).toHaveText("Catalogue Pin Count 3 differs from the symbol. Pad mapping is incomplete.");
  await expect(dialog.getByText("View candidate")).toHaveCount(0);
});

test("inspects each footprint model separately and discards a stale retry", async ({ page }) =>
{
  await mockTauri(page, ({ empty, analysis }) =>
  {
    const rows = [
      { id: 0, name: "DIP", library: "Sockets", kind: "footprint" },
      { id: 1, name: "SOIC", library: "Packages", kind: "footprint" },
    ];
    const model = { offset_mm: [0,0,0], scale: [1,1,1], rotation_deg: [0,0,0], opacity: 1 };
    const calls: unknown[] = [];
    let failures = 0;
    Object.assign(window, { __calls: calls, isTauri: true, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      if (command === "analysis_status") { return analysis; }
      if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
      if (command === "add_part_library") { return 0; }
      if (command === "find_library_parts") { return { rows, total: rows.length }; }
      if (command === "library_part")
      {
        const models = args.id === 0
          ? [{ ...model, path: "hidden.step", visible: false }, { ...model, path: "body.step", visible: true }]
          : [];
        return { asset: { kind: "footprint", data: { name: rows[Number(args.id)].name, description: "", layer: "F.Cu", tags: "",
          pads: [], fields: [], models } },
          links: models.map(m => ({ path: m.path, status: "Available" })), footprint_id: null };
      }
      if (command === "inspect_footprint_model")
      {
        calls.push(structuredClone(args));
        const success = { format: "STEP", bytes: 512, counts: [["Entities", 4]] };
        if (args.model === 0) { return success; }
        if (failures++ === 0) { throw "body.step could not be read"; }
        return new Promise(resolve => Object.assign(window, { __release: () => resolve(success) }));
      }
      return structuredClone(empty);
    } } });
  }, { empty: emptySnapshot, analysis: emptyAnalysis });

  await page.goto("/");
  await page.getByRole("button", { name: "Parts library", exact: true }).click();
  const dialog = page.getByRole("dialog",{name:"Library manager" });
  await dialog.getByRole("button", { name: "Import file…" }).click();
  const dip = dialog.getByRole("navigation", { name: "Library results" }).getByRole("button", { name: /DIP.*Sockets/ });
  const soic = dialog.getByRole("navigation", { name: "Library results" }).getByRole("button", { name: /SOIC.*Packages/ });
  await expect(dip).toHaveAttribute("aria-pressed", "true");
  await expect(dialog.getByRole("heading", { name: "3D model 1" })).toBeVisible();
  await expect(dialog.getByText("Hidden", { exact: true })).toBeVisible();

  const first = dialog.getByRole("button", { name: "Inspect 3D model 1", exact: true });
  const second = dialog.getByRole("button", { name: "Inspect 3D model 2", exact: true });

  await expect.poll(() => page.evaluate(() => Reflect.get(window, "__calls"))).toEqual([]);
  // A hidden model is still a local reference and can be inspected.
  await first.click();
  await expect(dialog.getByText("Entities", { exact: true })).toHaveCount(1);
  await expect(dialog.getByText("STEP", { exact: true })).toHaveCount(1);

  // A failure in model 2 stays with model 2 and leaves model 1's result alone.
  await second.click();
  await expect(dialog.getByText("body.step could not be read")).toBeVisible();
  await expect(dialog.getByText("Entities", { exact: true })).toHaveCount(1);
  await expect(dialog.getByText("STEP", { exact: true })).toHaveCount(1);
  await expect(first).toBeEnabled();
  await expect(second).toBeEnabled();

  // Retry model 2, then move to another footprint while the reply is pending.
  await second.click();
  await expect.poll(() => page.evaluate(() => Reflect.get(window, "__calls"))).toEqual([
    { footprint: 0, model: 0 },
    { footprint: 0, model: 1 },
    { footprint: 0, model: 1 },
  ]);
  await soic.click();
  await expect(soic).toHaveAttribute("aria-pressed", "true");
  await expect(dialog.getByRole("heading", { name: "SOIC" })).toBeVisible();
  await expect(dialog.getByText("body.step could not be read")).toHaveCount(0);

  await page.evaluate(async () =>
  {
    (Reflect.get(window, "__release") as () => void)();
    await new Promise(requestAnimationFrame);
    await new Promise(requestAnimationFrame);
  });
  await expect(dialog.getByRole("heading", { name: "SOIC" })).toBeVisible();
  await expect(dialog.getByText("Entities", { exact: true })).toHaveCount(0);
  await expect(dialog.getByText("STEP", { exact: true })).toHaveCount(0);
  await expect(dialog.getByRole("button", { name: /^Inspect 3D model/ })).toHaveCount(0);
  expect(await page.evaluate(() => Reflect.get(window, "__calls"))).toHaveLength(3);
});

test("previews only requested STEP and Web3D models and supports rotation, zoom and hidden files", async ({ page }) =>
{
  await mockTauri(page, ({ empty, analysis }) =>
  {
    const rows = ["Housing", "Socket"].map((name, id) => ({ id, name, library: "Cases", kind: "footprint" }));
    const calls: unknown[] = [];
    let retry = false;
    Object.assign(window, { __calls: calls, isTauri: true, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      if (command === "analysis_status") { return analysis; }
      if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
      if (command === "add_part_library") { return 0; }
      if (command === "find_library_parts") { return { rows, total: rows.length }; }
      if (command === "library_part")
      {
        const models = (args.id === 0 ? ["Shell.WRL", "Clip.x3d", "Case.step", "Case.STP", "Case.obj"] : []).map((path, i) =>
          ({ path, visible: i !== 1, offset_mm: [0,0,0], scale: [1,1,1], rotation_deg: [0,0,0], opacity: 1 }));
        return { asset: { kind: "footprint", data: { name: rows[Number(args.id)].name, description: "", layer: "F.Cu",
          tags: "", pads: [], fields: [], models } }, links: [], footprint_id: null };
      }
      if (command === "preview_footprint_model")
      {
        calls.push(structuredClone(args));
        if (args.model === 1 && !retry) { retry = true; throw "Unsupported geometry"; }
        return { visible: args.model !== 1, surfaces: [{
          positions: [[0,0,0],[4,0,0],[4,2,0],[0,2,0],[0,0,1],[4,0,1],[4,2,1],[0,2,1]],
          normals: [], solid: false,
          triangles: [[0,2,1],[0,3,2],[4,5,6],[4,6,7],[0,1,5],[0,5,4],[1,2,6],[1,6,5],[2,3,7],[2,7,6],[3,0,4],[3,4,7]],
          material: { diffuse: [0.2,0.5,0.9], emissive: [0,0,0], specular: [0,0,0], shininess: 0, opacity: 1 },
        }] };
      }
      return structuredClone(empty);
    } } });
  }, { empty: emptySnapshot, analysis: emptyAnalysis });
  await page.goto("/");
  await page.getByRole("button", { name: "Parts library", exact: true }).click();
  const dialog = page.getByRole("dialog",{name:"Library manager" });
  const button = (name: string) => dialog.getByRole("button", { name, exact: true });
  await button("Import file…").click();
  await expect(button("Inspect 3D model 3")).toBeVisible();
  await expect(button("Preview 3D model 3")).toBeVisible();
  await expect(button("Preview 3D model 4")).toBeVisible();
  await expect(button("Preview 3D model 5")).toHaveCount(0);
  expect(await page.evaluate(() => Reflect.get(window, "__calls"))).toEqual([]);

  await button("Preview 3D model 3").click();
  await expect(dialog.getByRole("img", { name: "3D model 3" })).toBeVisible();
  await button("Close preview 3").click();
  await button("Preview 3D model 1").click();
  const canvas = dialog.getByRole("img", { name: "3D model 1" });
  await expect(canvas).toBeVisible();
  await expect(dialog.getByText(/12 triangles/)).toBeVisible();
  const before = await canvas.screenshot();
  const bounds = (await canvas.boundingBox())!;
  await page.mouse.move(bounds.x + 70, bounds.y + 75);
  await page.mouse.down();
  await page.mouse.move(bounds.x + 145, bounds.y + 100);
  await page.mouse.up();
  expect((await canvas.screenshot()).equals(before)).toBe(false);
  await canvas.press("+");
  await expect(dialog.getByText("125%", { exact: true })).toBeVisible();
  await canvas.press("Home");
  await expect(dialog.getByText("100%", { exact: true })).toBeVisible();
  await button("Top").click();
  const top = await canvas.screenshot();
  await button("Front").click();
  expect((await canvas.screenshot()).equals(top)).toBe(false);

  await button("Preview 3D model 2").click();
  await expect(dialog.getByText("Unsupported geometry")).toBeVisible();
  await expect(canvas).toBeVisible();
  await button("Preview 3D model 2").click();
  await expect(dialog.getByText("Unsupported geometry")).toHaveCount(0);
  await expect(dialog.locator("canvas")).toHaveCount(1);
  await button("Show hidden model").click();
  await expect(dialog.locator("canvas")).toHaveCount(2);
  await button("Close preview 1").click();
  await expect(canvas).toHaveCount(0);
  await page.evaluate(() => { HTMLCanvasElement.prototype.getContext = () => null; });
  await button("Preview 3D model 1").click();
  await expect(dialog.getByText(/needs WebGL 2/)).toBeVisible();
  await expect(button("Preview 3D model 1")).toBeEnabled();
  await expect(button("Inspect 3D model 1")).toBeEnabled();
  await dialog.getByRole("button", { name: /Socket.*Cases/ }).click();
  await expect(dialog.locator("canvas")).toHaveCount(0);
  expect(await page.evaluate(() => Reflect.get(window, "__calls"))).toEqual([
    { footprint: 0, model: 2 }, { footprint: 0, model: 0 }, { footprint: 0, model: 1 },
    { footprint: 0, model: 1 }, { footprint: 0, model: 0 },
  ]);
});

test("WebGL uses corner colours and alpha for indexed and flat triangles", async ({ page }) =>
{
  await page.goto("/");
  const samples = await page.evaluate(async () =>
  {
    const path = "/src/parts/modelRenderer.ts";
    const { createRenderer, hasVisibleFaces }: typeof import("../src/parts/modelRenderer") = await import(path);
    const canvas = document.createElement("canvas");
    canvas.width = canvas.height = 101;
    const base = {
      positions: [[-1,0,-1],[1,0,-1],[0,0,1]], triangles: [[0,1,2]], solid: true,
      material: { diffuse: [0,1,0], emissive: [0,0,0], specular: [0,0,0], shininess: 0, opacity: 1 },
    };
    const draw = (smooth: boolean, colors?: number[][]) =>
    {
      const surface = { ...base, normals: smooth ? Array(3).fill([0,-1,0]) : [], colors };
      if (!hasVisibleFaces(surface)) { return null; }
      const renderer = createRenderer(canvas, { visible: true, surfaces: [surface] });
      renderer.draw(0,0,1);
      const gl = canvas.getContext("webgl2")!;
      const pixel = new Uint8Array(4);
      gl.readPixels(50,50,1,1,gl.RGBA,gl.UNSIGNED_BYTE,pixel);
      renderer.dispose();
      return Array.from(pixel);
    };
    return {
      indexed: draw(true, [[1,0,0,1],[0,1,0,1],[0,0,1,1]]),
      flat: draw(false, Array(3).fill([1,0,0,0.5])),
      clear: draw(true, Array(3).fill([1,0,0,0])),
      plain: draw(false),
    };
  });
  const [r,g,b,a] = samples.indexed!;
  expect(a).toBe(255);
  expect(r).toBeGreaterThan(20);
  expect(Math.abs(r-g)).toBeLessThanOrEqual(1);
  expect(Math.abs(2*r-b)).toBeLessThanOrEqual(2);
  expect(samples.flat![0]).toBeGreaterThan(60);
  expect(samples.flat!.slice(1,3)).toEqual([0,0]);
  expect(Math.abs(samples.flat![3]-128)).toBeLessThanOrEqual(1);
  expect(samples.clear).toBeNull();
  expect(samples.plain![0]).toBe(0);
  expect(samples.plain![1]).toBeGreaterThan(120);
});

test("assembly keeps one camera for pads and models, retries errors and ignores stale loads", async ({ page }) =>
{
  await mockTauri(page, ({ empty, analysis }) =>
  {
    const rows = ["Switch", "Spare"].map((name,id) => ({ id, name, library: "Samples", kind: "footprint" }));
    const calls: unknown[] = [];
    let retry = false;
    Object.assign(window, { __calls: calls, isTauri: true, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      if (command === "analysis_status") { return analysis; }
      if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
      if (command === "add_part_library") { return 0; }
      if (command === "find_library_parts") { return { rows, total: rows.length }; }
      if (command === "library_part")
      {
        const models = (args.id === 0 ? ["body.step","clip.wrl","cover.x3d","slow.stp"] : []).map((path,i) =>
          ({ path, visible: i !== 2 && i !== 3, offset_mm: [i,0,0], scale: [1,1,1], rotation_deg: [0,0,0], opacity: 1 }));
        const pads = [{ number: "1", kind: "thru_hole", shape: "rect", size_mm: [2,3], position_mm: [-3,1],
          layers: ["*.Cu"], angle: 90, drill_mm: [1,1], offset_mm: [0.2,0] }];
        return { asset: { kind: "footprint", data: { name: rows[Number(args.id)].name, description: "", layer: "F.Cu",
          tags: "", pads, fields: [], models } }, links: [], footprint_id: null };
      }
      if (command === "preview_footprint_model")
      {
        calls.push(structuredClone(args));
        if (args.model === 1 && !retry) { retry = true; throw "Clip is missing"; }
        if (args.model === 3)
        {
          await new Promise<void>(resolve => Object.assign(window, { __finishModel: resolve }));
          throw "Stale assembly error";
        }
        const x = Number(args.model);
        return { visible: x !== 2, surfaces: [{
          positions: [[x,0,0],[x+1,0,0],[x+1,2,0],[x,2,0]], normals: [], solid: false,
          triangles: [[0,1,2],[0,2,3]], material: { diffuse: [0.2,0.5,0.9], emissive: [0,0,0], specular: [0,0,0], shininess: 0, opacity: 1 },
        }] };
      }
      return structuredClone(empty);
    } } });
  }, { empty: emptySnapshot, analysis: emptyAnalysis });
  await page.goto("/");
  await page.getByRole("button", { name: "Parts library", exact: true }).click();
  const dialog = page.getByRole("dialog",{name:"Library manager" });
  const button = (name: string) => dialog.getByRole("button", { name, exact: true });
  const calls = () => page.evaluate(() => Reflect.get(window, "__calls"));
  await button("Import file…").click();
  expect(await calls()).toEqual([]);
  await button("Preview assembly").click();
  const assembly = dialog.getByRole("group", { name: "Footprint assembly" });
  const canvas = assembly.getByRole("img", { name: "Assembled footprint" });
  await expect(canvas).toBeVisible();
  await expect(assembly.getByRole("alert")).toContainText("Clip is missing");
  expect(await calls()).toEqual([{footprint:0,model:0},{footprint:0,model:1}]);
  await button("Retry model 2").click();
  await expect(assembly.getByRole("alert")).toHaveCount(0);
  await expect(assembly.getByText("Loading…")).toHaveCount(0);
  const cover = assembly.getByRole("checkbox", { name: /cover.x3d/ });
  await expect(cover).not.toBeChecked();
  await cover.check();
  await expect(assembly.getByText("Loading…")).toHaveCount(0);
  await button("Top").click();
  await button("Zoom in").click();
  const assembled = await canvas.screenshot();
  const pads = assembly.getByRole("checkbox", { name: "Pads" });
  await pads.uncheck();
  expect((await canvas.screenshot()).equals(assembled)).toBe(false);
  await pads.check();
  expect((await canvas.screenshot()).equals(assembled)).toBe(true);
  await cover.uncheck();
  expect((await canvas.screenshot()).equals(assembled)).toBe(false);
  await cover.check();
  await expect(assembly.getByText("125%")).toBeVisible();
  expect(await calls()).toHaveLength(4);
  await button("Bottom").click();
  expect((await canvas.screenshot()).equals(assembled)).toBe(false);
  const pending = assembly.getByRole("checkbox", { name: /slow.stp/ });
  await pending.check();
  await expect.poll(calls).toHaveLength(5);
  await pending.uncheck();
  await pending.check();
  await expect(assembly.getByText("Loading…")).toBeVisible();
  expect(await calls()).toHaveLength(5);
  await dialog.getByRole("button", { name: /Spare.*Samples/ }).click();
  await page.evaluate(() => Reflect.get(window, "__finishModel")());
  await expect(canvas).toHaveCount(0);
  await button("Preview assembly").click();
  await expect(canvas).toBeVisible();
  await expect(dialog.getByText("Stale assembly error")).toHaveCount(0);
  await button("Close assembly").click();
  await expect(canvas).toHaveCount(0);
  await expect(dialog.getByRole("img",{name:"Pad locations"})).toBeVisible();
  expect(await calls()).toHaveLength(5);
});

test("FPL records show pad locations, unverified bounds and catalogue-only reasons without confusing duplicates", async ({page}) =>
{
  await mockTauri(page, ({ empty, analysis }) =>
  {
    const rows = [
      { id:0, library:"Parts.FPL", name:"Pair", kind:"footprint", record:0 },
      { id:1, library:"Parts.FPL", name:"Pair", kind:"footprint", record:7, unavailable:true },
      { id:2, library:"Logic", name:"Gate", kind:"symbol" },
    ];
    const pins = ["1","2"].map((number,i) => ({ number,name:"P"+number,electrical:"input",shape:"line",
      hidden:false,position_nm:[i*5000000,0],angle:0,length_nm:2000000,name_size_nm:500000,number_size_nm:500000,unit:1,style:1 }));
    let opened = false;
    Object.assign(window, { isTauri:true, __TAURI_INTERNALS__:{ invoke:async (command:string, args:Record<string,unknown> = {}) =>
    {
      if (command === "analysis_status") { return analysis; }
      if (command === "library_snapshot") { return { installed:false,totalModels:0,categories:[],groups:[] }; }
      if (command === "add_part_library") { opened = true; return 0; }
      if (command === "find_library_parts")
      {
        const results = opened ? rows.filter(row => (!args.footprintsOnly || row.id===0)
          && (row.name + " #" + row.record).includes(String(args.query))) : [];
        return { rows:results,total:results.length };
      }
      if (command === "library_part")
      {
        const row = rows[Number(args.id)];
        const common = { record:row.record, links:[], footprint_id:null, footprint_check:null, footprint_issue:null };
        if (row.id===2)
        {
          return { ...common,asset:{kind:"symbol",data:{ name:"Gate", fields:[],body_styles:["Original"],pins,
            artwork:{ graphics:[], show_names:true, show_numbers:true, name_offset_nm:0 },on_board:true } } };
        }
        const data = { name:"Pair",description:"Two terminals",tags:"Dual row" };
        if (row.unavailable)
        {
          return { ...common,asset:{kind:"unavailableFootprint",data:{ ...data,pad_count:2,reason:"Conflicting FPL bore and drill layer dimensions" } } };
        }
        return { ...common,asset:{kind:"footprint",data:{ ...data,fields:[],layer:"",models:[],pads:[
          { number:"1",kind:"thru_hole",shape:"circle",position_mm:[-1.27,0],size_mm:[1.5,1.5],angle:0,drill_mm:[0.8,0.8],layers:["F.Cu","B.Cu"] },
          { number:"2",kind:"smd",shape:"custom",position_mm:[1.27,0],size_mm:[1,2],angle:0,drill_mm:null,layers:["F.Cu"],has_shape_overrides:true },
        ] } } };
      }
      if (command === "compare_library_footprint" && args.symbol===2 && args.footprint===0)
      {
        return { name:"Pair", library:"Parts.FPL",record:0,check:{ pin_numbers:2,copper_numbers:2,missing:[],extra:[],
          ambiguous:[],unnumbered_pins:0,unnumbered_copper:0,non_copper:[],mapping:pins.map((p,i)=>({ number:p.number,indices:[i],reserved:false })) } };
      }
      return structuredClone(empty);
    } } });
  }, { empty:emptySnapshot, analysis:emptyAnalysis });
  await page.goto("/");
  await page.getByRole("button",{ name:"Parts library",exact:true }).click();
  const dialog = page.getByRole("dialog",{name:"Library manager" });
  await expect(dialog.getByText(/TINA footprint library .*fpl/)).toBeVisible();
  await dialog.getByText("Import file…").click();
  const index = dialog.getByRole("navigation",{ name:"Library results" });
  await expect(index.getByRole("button",{ name:/Pair/ })).toHaveCount(2);
  await expect(dialog.getByText("TINA footprint library · Record #0")).toBeVisible();
  const layout = dialog.getByRole("img",{ name:"Pad locations" });
  await expect(layout.locator("rect[stroke-dasharray]")).toHaveCount(1);
  await expect(dialog.getByText(/The dashed box marks a pad/)).toBeVisible();
  await expect(dialog.locator("dd").filter({hasText:"Surface-mount"})).toContainText("outline unverified");
  await expect(dialog.locator("dd").filter({hasText:"Through-hole"})).toContainText("1.5 × 1.5 mm");
  await expect(dialog.locator("dd").filter({hasText:"X -1.27 mm, Y 0 mm"})).toContainText("Drill Ø0.8 mm");
  await expect(dialog.getByText("Place on draft")).toBeDisabled();
  await index.getByRole("button",{ name:/catalogue only.*#7/ }).click();
  await expect(dialog.getByRole("status")).toContainText("Conflicting FPL bore and drill layer dimensions");
  await expect(dialog.getByText("TINA footprint library · Record #7")).toBeVisible();
  await expect(layout).toHaveCount(0);
  await expect(dialog.getByText("Preview assembly")).toHaveCount(0);
  await index.getByRole("button",{ name:/Gate/ }).click();
  await dialog.getByText("Compare footprint…").click();
  await expect(dialog.locator(".pad-options button")).toHaveCount(1);
  await dialog.getByText("Parts.FPL:Pair · #0").click();
  await expect(dialog.getByText("Pin and pad numbers match")).toBeVisible();
  await dialog.getByText("View candidate").click();
  await expect(layout).toBeVisible();
  await expect(dialog.getByText("TINA footprint library · Record #0")).toBeVisible();
});

test("KiCad polarity and clock marks survive preview and placement", async ({page}) =>
{
  await mockTauri(page, ({empty,analysis}) =>
  {
    const shapes = ["input_low","output_low","clock_low","edge_clock_high","inverted_clock","non_logic"];
    const pins = shapes.map((shape,i) => ({
      number:String(i+1), name:shape, electrical:i===1?"output":"input", shape, hidden:false, unit:1, style:1,
      angle:[0,180,270,90,0,180][i], position_nm:[0, i*5080000], length_nm:2540000, number_size_nm:1000000, name_size_nm:1000000,
    }));
    const artwork = { show_names:true, show_numbers:true, name_offset_nm:2000000, graphics:[] };
    const rows = [{id:0,name:"Decoder",library:"Digital",kind:"symbol"}];
    Object.assign(window, {isTauri:true, __TAURI_INTERNALS__:{ invoke:async (command:string,args:Record<string,unknown>={}) =>
    {
      if (command === "analysis_status") { return analysis; }
      if (command === "library_snapshot") { return {installed:false,totalModels:0,categories:[],groups:[]}; }
      if (command === "find_library_parts") { return {rows,total:1}; }
      if (command === "library_part") {
        return {asset:{kind:"symbol",data:{name:"Decoder",artwork,body_styles:["Standard"],fields:[],pins}},
          footprint_id:null,links:[]};
      }
      if (command === "place_library_part") {
        const drawing = {style:1,style_name:"Standard",grid_nm:1270000,pins,artwork};
        return {...empty, parts:[{id:1,kind:"Decoder",at:args.at,rotation:"Quarter",mirrored:true,
          label:"U1",value:"Decoder",hidden:false,locked:false,pins:pins.map((p,i) => ({name:p.number,offset:{x:0,y:-4*i}}))}],
          symbols:[{id:1,class:null,name:"Decoder",available:true,notices:[],
            bounds:{left:-5,top:-22,right:5,bottom:3},primitives:[{type:"library",drawing}]}]};
      }
      return structuredClone(empty);
    }}});
  },{empty:emptySnapshot,analysis:emptyAnalysis});
  await page.goto("/");
  await page.getByRole("button",{name:"Parts library",exact:true}).click();
  const dialog = page.getByRole("dialog",{name:"Library manager"});
  await dialog.getByRole("button",{name:/Decoder.*Digital/}).click();
  for (const root of [dialog.getByRole("img",{name:"Symbol preview"}),page.locator(".schematic [data-part-geometry]")]) {
    const lead = (shape:string) => root.locator(`[data-lead-shape="${shape}"]`);
    await expect(lead("input_low").locator("path")).toHaveAttribute("d","M 12.7 0 v -12.7 L 25.4 0");
    await expect(lead("output_low").locator("path")).toHaveAttribute("d","M 25.4 12.7 L 12.7 0");
    await expect(lead("clock_low").locator("path")).toHaveCount(2);
    await expect(lead("clock_low").locator("path").last()).toHaveAttribute("d",/v 12\.7/);
    await expect(root.locator('[data-library-pin="3"]')).toHaveAttribute("transform",/rotate\(-270\)/);
    await expect(lead("edge_clock_high").locator("path")).toHaveAttribute("d",/L -12\.7 0/);
    await expect(lead("inverted_clock").locator("circle")).toHaveAttribute("r","6.35");
    await expect(lead("inverted_clock").locator("path")).toHaveAttribute("d",/L 12\.7 0/);
    await expect(lead("non_logic").locator("path")).toHaveAttribute("d",/M .* L .* M .* L/);
    if (await dialog.isVisible()) {
      await dialog.getByText("Place on draft").click();
      await page.locator(".schematic").click({position:{x:150,y:160}});
    }
  }
});

for (const device of ["D","SUBCKT"])
{
test(`a local ${device} model is optional and belongs only to the chosen placement`, async ({page}) =>
{
  const model = device === "D" ? {name:"Example",family:"D",values:{CJO:25e-12}}
    : {name:"Example",definition:".subckt Example K A\nR1 K A 1k\n.ends"};
  await mockTauri(page, ({empty,analysis,device,model}) =>
  {
    let calls = 0;
    const pins = ["K","A"].map((name,i) => ({
      number:String(i+1), name, electrical:"passive", shape:"line", hidden:false, unit:1, style:1,
      angle:i*180, position_nm:[i*5080000,0], length_nm:1270000, number_size_nm:900000, name_size_nm:900000,
    }));
    const rows = [{id:4,name:"Diode",library:"Local",kind:"symbol"}];
    Object.assign(window, {isTauri:true, __TAURI_INTERNALS__:{ invoke:async (command:string,args:Record<string,unknown>={}) =>
    {
      if (command === "analysis_status") { return analysis; }
      if (command === "library_snapshot") { return {installed:false,totalModels:0,categories:[],groups:[]}; }
      if (command === "find_library_parts") { return {rows,total:1}; }
      if (command === "library_part") {
        const artwork = { show_names:true, show_numbers:true, name_offset_nm:200000, graphics:[] };
        return {asset:{kind:"symbol",data:{name:"Diode",artwork,body_styles:["Standard"],fields:[],pins,
          simulation:{device,pins:"1=K 2=A",library:"unavailable.lib"}}},footprint_id:null,links:[]};
      }
      if (command === "select_part_model") {
        if (args.name!=="Example" || args.unit!==1 || args.style!==1 || args.id!==4) { throw new Error("Wrong selection"); }
        if (++calls===1) { return null; }
        return model;
      }
      if (command === "place_library_part") { Object.assign(window,{placement:args}); }
      return structuredClone(empty);
    }}});
  },{empty:emptySnapshot,analysis:emptyAnalysis,device,model});
  await page.goto("/");
  await page.getByRole("button",{name:"Parts library",exact:true}).click();
  const dialog = page.getByRole("dialog",{name:"Library manager"});
  const part = dialog.getByRole("button",{name:/Diode.*Local/});
  await part.click();
  const name = dialog.getByLabel("SPICE model name");
  const bind = dialog.getByText("Bind local model…");
  await name.fill("Example");
  await bind.click();
  await expect(name).toHaveValue("Example");
  await bind.click();
  await expect(dialog.getByText(`Selected model · Example (${device})`)).toBeVisible();
  if (device === "SUBCKT") {
    await dialog.getByText("Subcircuit definitions saved in the draft").click();
    await expect(dialog.locator("pre")).toContainText("R1 K A 1k");
  }
  await dialog.getByText("Remove model").click();
  await bind.click();
  await part.click();
  await expect(name).toHaveValue("");
  await name.fill("Example");
  await bind.click();
  await dialog.getByText("Place on draft").click();
  await page.locator(".schematic").click({position:{x:150,y:160}});
  await expect.poll(() => page.evaluate(() => Reflect.get(window,"placement"))).toMatchObject({
    id:4,model,
  });
});
}

test("database profile inspection stays offline and confirmation can be cancelled", async ({ page }) =>
{
  await mockTauri(page, ({ empty, analysis }) =>
  {
    let count = 0, requests = 0;
    const rows = [
      { id: 0, name: "Inventory", library: "Stock", kind: "database" },
      { id: 1, name: "Logic/A1", library: "Stock", kind: "symbol" },
    ];
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: { invoke: async (command: string, args: Record<string, unknown> = {}) =>
    {
      if (command === "analysis_status") { return analysis; }
      if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
      if (command === "add_part_library")
      {
        if (args.source == null) { count = 1; return 0; }
        if (args.source !== 0 || args.folder) { throw new Error("Wrong profile"); }
        if (++requests === 1) { return null; }
        count = 2; return 1;
      }
      if (command === "find_library_parts") { return { rows: rows.slice(0,count), total: count }; }
      if (command === "library_part" && args.id === 0)
      {
        return { asset: { kind:"database", data: { name:"Inventory", description:"Factory parts", global_keys:false, timeout_seconds:2, tables:[
          { prefix:"Logic", table:"Gates", key:"SKU", symbol:"Base", fields:[
            { field:"MPN",column:"Product",display:{chooser:true,inherit:true,placed:false,show_name:false} }
          ],exclude_bom:"NoBom",exclude_board:"",exclude_sim:"" }
        ] } }, links:[], footprint_id:null };
      }
      if (command === "library_part")
      {
        return { asset: { kind:"symbol", data: { name:"Logic/A1", fields:[{ name:"MPN",value:"L01" }], pins:[], body_styles:["Default"],
          artwork:{show_numbers:true,show_names:true,name_offset_nm:0,graphics:[]} } }, links:[], footprint_id:null };
      }
      return structuredClone(empty);
    } } });
  }, { empty:emptySnapshot, analysis:emptyAnalysis });
  await page.goto("/");
  await page.getByRole("button", {name:"Parts library",exact:true}).click();
  const dialog = page.getByRole("dialog",{name:"Library manager"});
  await dialog.getByText("Import file…").click();
  await expect(dialog.getByText("Product · chooser · inherit display")).toBeVisible();
  await expect(dialog.getByText("NoBom")).toBeVisible();
  await expect(dialog.getByText("Place on draft")).toBeDisabled();
  const connect = dialog.getByRole("button",{name:"Connect and import…"});
  await connect.click();
  await expect(dialog.getByText("1–1 of 1")).toBeVisible();
  await connect.click();
  await expect(dialog.getByText("L01")).toBeVisible();
  await expect(dialog.getByRole("heading",{name:"Logic/A1"})).toBeVisible();
});

test("HTTP library waits for consent, filters a category, imports one part and disconnects", async ({ page }) =>
{
  await mockTauri(page, ({ empty, analysis }) =>
  {
    let count = 0, connected = false, prompts = 0;
    const rows = [
      { id: 0, name:"Warehouse", library:"Inventory", kind:"http" },
      { id: 1, name:"P-123", library:"Inventory", kind:"symbol" },
    ];
    const categories = [{id:"16",name:"Gates",description:"Logic devices",fields:[]}];
    const parts = [
      {id:"x",name:"P-000",description:"Old part",fields:[]},
      {id:"y",name:"P-123",description:"New part",fields:[{name:"MPN",value:"H900"}]},
    ];
    Object.assign(window, { isTauri:true, __TAURI_INTERNALS__: { invoke: async (command:string, args:Record<string,unknown> = {}) =>
    {
      if (command === "analysis_status") { return analysis; }
      if (command === "library_snapshot") { return { installed:false, totalModels:0, categories:[], groups:[] }; }
      if (command === "add_part_library") { count = 1; return 0; }
      if (command === "find_library_parts") { return {rows:rows.slice(0,count),total:count}; }
      if (command === "library_part" && args.id === 0)
      {
        return {asset:{kind:"http",data:{name:"Warehouse",description:"ERP",origin:"https://stock.example",categories_seconds:600,parts_seconds:60}},links:[],footprint_id:null};
      }
      if (command === "http_library")
      {
        const action = args.action as {kind:string; category?:string; part?:string};
        if (args.id !== 0 || Object.keys(args).length !== 2) { throw new Error("Unexpected profile request"); }
        if (action.kind === "connect") { connected = ++prompts > 1; }
        if (action.kind === "disconnect") { connected = false; }
        if (!connected) { return null; }
        if (action.kind === "category" && action.category !== "16") { throw new Error("Wrong category"); }
        if (action.kind === "import")
        {
          if (action.category !== "16" || action.part !== "y") { throw new Error("Wrong part"); }
          count = 2;
          return { categories,category:"16",parts,imported:1 };
        }
        return action.kind === "category" ? {categories,category:"16",parts,imported:null} : {categories,category:null,parts:[],imported:null};
      }
      if (command === "library_part")
      {
        return {asset:{kind:"symbol",data:{name:"P-123",fields:[{name:"MPN",value:"H900"}],pins:[],body_styles:["Default"],
          artwork:{show_numbers:true,show_names:true,name_offset_nm:0,graphics:[]}}},links:[],footprint_id:null};
      }
      return structuredClone(empty);
    } } });
  }, { empty:emptySnapshot, analysis:emptyAnalysis });
  await page.goto("/");
  await page.getByRole("button",{name:"Parts library",exact:true}).click();
  const dialog = page.getByRole("dialog",{name:"Library manager"});
  await dialog.getByText("Import file…").click();
  await expect(dialog.getByText("https://stock.example")).toBeVisible();
  const connect = dialog.getByRole("button",{name:"Connect to library…"});
  await connect.click();
  await expect(connect).toBeEnabled();
  await connect.click();
  await expect(dialog.getByText("Logic devices")).toBeVisible();
  await dialog.getByText("Browse parts").click();
  await expect(dialog.getByText("Old part")).toBeVisible();
  await dialog.getByRole("searchbox",{name:"Filter HTTP parts"}).fill("H900");
  await expect(dialog.getByText("New part")).toBeVisible();
  await dialog.getByText("Import part",{exact:true}).click();
  await expect(dialog.getByRole("heading",{name:"P-123"})).toBeVisible();
  await dialog.getByRole("button",{name:/Warehouse.*Inventory/}).click();
  await dialog.getByRole("button",{name:"Disconnect"}).click();
  await expect(connect).toBeEnabled();
});
