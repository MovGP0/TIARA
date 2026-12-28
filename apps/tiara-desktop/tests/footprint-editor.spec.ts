import { expect, test, type Page } from "@playwright/test";
import { emptyAnalysis } from "../src/analysis";
import type { Footprint, FootprintChange, Point } from "../src/parts/types";
import type { Geometry } from "../src/parts/FootprintPreview";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

async function open(page: Page, board = false)
{
  await mockTauri(page, ({ empty, analysis, board }) => {
    const name = board ? "J1 · Header_2x04" : "Header_2x04";
    const library = board ? "Controller.kicad_pcb" : "Connectors";
    let revision = 5;
    const footprint: Footprint = { name, description: "Dual row socket", tags: "header", layer: "F.Cu", fields: [], models: [],
      pads: Array.from({ length: 8 }, (_, i) => ({
        number: String(i + 1), kind: "thru_hole", shape: !i ? "rect" : "oval", size_mm: [1.8, 1.8],
        angle: 0, position_mm: [Math.floor(i / 2) * 2.54, (i % 2) * 2.54], drill_mm: [0.8, 0.8], layers: ["*.Cu", "*.Mask"],
      })) };
    const geometry: Geometry = { translate: [10, 20], rotate: 0, scale: [1, 1], warnings: [], groups: [], zones: [],
      graphics: [{ layer: "F.SilkS", drawing: { kind: "rect", points: [[-1.3, -1.3], [8.9, 3.8]], width: 0.13, fill: false, dash: "default" }}],
      texts: [{ value: board ? "J1" : "REF**", layer: "F.SilkS", at: [3.8, -2.35], angle: 0, size: [1, 1],
        hidden: false, bold: false, italic: false, justify: [] }],
      pads: footprint.pads.map(() => ({ delta: [0, 0], chamfer: [], chamfer_ratio: 0, mask: 0, paste: [0, 0], anchor: null, primitives: [], stacked: false })) };
    const records = [
      { index: 2, tag: "layer", text: '(layer "F.Cu")' },
      { index: 3, tag: "property", text: '(property "Reference" "' + (board ? "J1" : "REF**") + '" (at 3.8 -2.35 unlocked) (layer "F.SilkS"))' },
      { index: 4, tag: "fp_rect", text: '(fp_rect (start -1.3 -1.3) (end 8.9 3.8) (stroke (width 0.13) (type default)) (layer "F.SilkS"))' },
      ...footprint.pads.map((pad, i) => ({ index: 5 + i, tag: "pad", text: '(pad "' + pad.number + '" thru_hole ' + pad.shape +
        " (at " + pad.position_mm.join(" ") + ') (size 1.8 1.8) (drill 0.8' + (i ? "" : " (offset 0 0)") + ') (layers "*.Cu" "*.Mask")' +
        (board ? ' (net 2 "Vcc")' : "") + ' (uuid "p-' + pad.number + '") (vendor "x ") )' })),
      { index: 13, tag: "model", text: '(model "Socket.step" (offset (xyz 1 2 3)))' },
      ...(board ? [{ index: 14, tag: "at", text: "(at 10 20 0)" }, { index: 15, tag: "locked", text: "locked" }] : []),
    ];
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) => {
        switch (command)
        {
          case "analysis_status": return analysis;
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          case "symbol_libraries": return [];
          case "find_library_parts": return { rows: args.symbolsOnly ? [] : [{ id: 0, kind: "footprint", library, name }], total: args.symbolsOnly ? 0 : 1 };
          case "library_part": return { library, asset: { kind: "footprint", data: footprint }, geometry, links: [],
            editableFootprint: true, boardFootprint: board };
          case "footprint_definition": return { board, name, revision, records };
          case "preview_footprint_edit":
          case "apply_footprint_edit": {
            if (args.id !== 0 || args.revision !== revision) { throw new Error("Stale edit."); }
            const changes = args.changes as FootprintChange[];
            const origin = args.origin as Point | undefined;
            if (board && origin) { throw new Error("Cannot recenter a board footprint."); }
            if (origin?.[0] === 999) { throw new Error("Cannot move an unsupported graphic."); }
            if (changes.some(c => c.text.includes("invalid"))) { throw new Error("Invalid KiCad record"); }
            if (board && !changes.some(c => c.text === "(locked no)")) { throw new Error("Unlock the footprint"); }
            const draft = structuredClone(footprint);
            const first = changes.find(c => c.index === 5);
            if (first?.text.includes("(size 2.2 ")) { draft.pads[0].size_mm[0] = 2.2; }
            if (first?.text.includes("(offset 0.1 0)")) { draft.pads[0].offset_mm = [0.1, 0]; }
            if (first?.text.includes("(drill oval 0.8 0.95")) { draft.pads[0].drill_mm = [0.8, 0.95]; }
            const translate = ([x,y]: Point): Point => [x - (origin?.[0] ?? 0),y - (origin?.[1] ?? 0)];
            for (const pad of draft.pads) { pad.position_mm = translate(pad.position_mm); }
            if (command === "preview_footprint_edit")
            {
              if (Reflect.get(window, "holdPreview")) {
                await new Promise<void>(resolve => Reflect.set(window, "releasePreview", resolve));
              }
              const next = structuredClone(geometry);
              for (const graphic of next.graphics) { graphic.drawing.points = graphic.drawing.points.map(translate); }
              for (const text of next.texts) { text.at = translate(text.at); }
              if (changes.some(c => c.text === "(at 12 20 90)")) { next.translate = [12, 20]; next.rotate = 90; }
              for (const pad of draft.pads) { pad.angle += next.rotate; }
              next.texts[0].angle = next.rotate + (changes.some(c => c.text.includes("15 unlocked")) ? 15 : 0);
              if (first?.text.includes("(solder_mask_margin 0.05)")) { next.pads[0].mask = 0.05; }
              return { footprint: draft, geometry: next };
            }
            revision++;
            Object.assign(footprint, draft);
            Reflect.set(window, "appliedFootprint", changes);
            Reflect.set(window, "appliedOrigin", origin);
            return 0;
          }
          case "export_footprint":
            if (args.id !== 0 || args.revision !== 6) { throw new Error("Expected the applied revision"); }
            return board ? "Controller-new.kicad_pcb" : "Header-new.kicad_mod";
        }
        return structuredClone(empty);
      },
    } });
  }, { empty: emptySnapshot, analysis: emptyAnalysis, board });
  await page.goto("/");
  await page.getByLabel("Component library panel").getByRole("button", { name: "Library manager" }).click();
  const manager = page.getByRole("dialog", { name: "Library manager" });
  await manager.getByRole("button", { name: /Header_2x04/ }).click();
  await manager.getByText("Edit footprint…").click();
  const editor = page.getByRole("dialog", { name: "Edit footprint" });
  const button = (name: string) => editor.getByRole("button", { name, exact: true });
  const applied = () => page.evaluate(() => Reflect.get(window, "appliedFootprint") as FootprintChange[]);
  return { manager, editor, button, applied };
}

test("edit one pad, keeping drill offset, unknown attributes and IDs, then export the applied version", async ({ page }) => {
  const { manager, editor, button, applied } = await open(page);
  await expect(button("Apply changes")).toBeDisabled();
  await expect(button("Remove item…")).toHaveCount(0);
  await editor.getByLabel("Width", { exact: true }).fill("2.2");
  await editor.getByLabel("Drill offset X").fill("0.1");
  await editor.getByLabel("Mask expansion").fill("0.05");
  await expect(button("Apply changes")).toBeEnabled();
  await button("Numbers").click();
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await editor.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/footprint-editor.png" });
  }
  await editor.getByLabel("Hole shape").selectOption("Slot");
  await editor.getByLabel("Slot height").fill("0.95");
  await button("Apply changes").click();
  await expect(manager.getByText(/Through-hole · rect · 2.2 × 1.8 mm/)).toBeVisible();
  expect(await applied()).toEqual([{ index: 5, text: '(pad "1" thru_hole rect (at 0 0) (size 2.2 1.8) (drill oval 0.8 0.95 (offset 0.1 0)) (layers "*.Cu" "*.Mask") (uuid "p-1") (vendor "x ")  (solder_mask_margin 0.05))' }]);
  await manager.getByText("Export footprint…").click();
  await expect(manager.getByText("Exported to Header-new.kicad_mod")).toBeVisible();
});

test("board movement requires unlocking, leaves pad angle adjustments to native and exports a board", async ({ page }) => {
  const { manager, editor, button, applied } = await open(page, true);
  await expect(editor.getByLabel("Origin X")).toHaveCount(0);
  await expect(button("Attach 3D model…")).toHaveCount(0);
  await expect(editor.locator(".fp-origin")).toHaveCount(0);
  await expect(editor.getByText(/Tracks are not rerouted/)).toBeVisible();
  await editor.getByLabel("Board X").fill("12");
  await editor.getByLabel("Rotation (°)").fill("90");
  await expect(editor.getByRole("alert")).toContainText("Unlock the footprint");
  await expect(button("Apply changes")).toBeDisabled();
  await button("Lock").click();
  await editor.getByLabel("Locked").uncheck();
  await button("Property · Reference").click();
  await expect(button("Remove item…")).toHaveCount(0);
  await editor.getByLabel("Rotation (°)").fill("15");
  await button("Board position").click();
  await expect(button("Apply changes")).toBeEnabled();
  await button("Board").click();
  await expect(editor.getByText(/Origin 12, 20 mm · 90°/)).toBeVisible();
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await editor.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/footprint-board.png" });
  }
  await button("Apply changes").click();
  await manager.getByText("Export board…").click();
  await expect(manager.getByText("Exported to Controller-new.kicad_pcb")).toBeVisible();
  expect(await applied()).toEqual([
    { index: 3, text: '(property "Reference" "J1" (at 3.8 -2.35 15 unlocked) (layer "F.SilkS"))' },
    { index: 14, text: "(at 12 20 90)" }, { index: 15, text: "(locked no)" },
  ]);
});

test("local origin uses original coordinates after dragging, preserves field edits and applies once", async ({ page }) => {
  const { manager, editor, button, applied } = await open(page);
  const x = editor.getByLabel("Origin X");
  const y = editor.getByLabel("Origin Y");
  const marker = editor.locator(".fp-origin");
  const pad = editor.locator('[data-pad="1"]');
  const width = editor.getByLabel("Width", { exact: true });
  const apply = button("Apply changes");
  await expect(marker).toBeVisible();
  await expect(button("Reset origin")).toBeDisabled();
  await width.fill("2.2");
  await x.fill("1.27");
  await y.fill("0.635");
  await expect(apply).toBeEnabled();
  await expect(pad).toHaveAttribute("transform", /translate\(-1.27 -0.635\)/);
  await expect(marker).toHaveAttribute("transform", /translate\(0 0\)/);
  const start = await marker.evaluate(node =>
  {
    const box = node.getBoundingClientRect();
    const scale = (node as SVGGraphicsElement).ownerSVGElement!.getScreenCTM()!.a;
    return { x:box.x + box.width/2, y:box.y + box.height/2, scale };
  });
  await page.mouse.move(start.x,start.y);
  await page.mouse.down();
  await page.mouse.move(start.x + start.scale*2.54,start.y + start.scale*0.635,{steps:5});
  await page.mouse.up();
  await expect(apply).toBeEnabled();
  expect(Number(await x.inputValue())).toBeCloseTo(3.81,1);
  expect(Number(await y.inputValue())).toBeCloseTo(1.27,1);
  await button("Reset origin").click();
  await expect(x).toHaveValue("0");
  await expect(y).toHaveValue("0");
  await expect(width).toHaveValue("2.2");
  await expect(apply).toBeEnabled();
  await expect(pad).toHaveAttribute("transform", /translate\(0 0\)/);
  await x.fill("3.81");
  await y.fill("1.27");
  await expect(apply).toBeEnabled();
  await expect(pad).toHaveAttribute("transform", /translate\(-3.81 -1.27\)/);
  await button("Numbers").click();
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await editor.screenshot({path:process.env.TIARA_TEXT_SCREENSHOTS + "/move-origin.png"});
  }
  await apply.click();
  await expect(editor).toHaveCount(0);
  expect(await page.evaluate(() => Reflect.get(window,"appliedOrigin"))).toEqual([3.81,1.27]);
  expect(await applied()).toEqual([{index:5,text:expect.stringContaining("(size 2.2 1.8)")}]);
  await expect(manager.locator("dd").filter({hasText:"X -3.81 mm, Y -1.27 mm"})).toContainText("2.2 × 1.8 mm");
});

test("origin drag survives an in-flight refit, cancels cleanly and fits distant positions", async ({ page }) => {
  const { editor, button } = await open(page);
  const x = editor.getByLabel("Origin X");
  const marker = editor.locator(".fp-origin");
  const apply = button("Apply changes");
  await page.evaluate(() => Reflect.set(window, "holdPreview", true));
  await x.fill("3.81");
  await page.waitForFunction(() => !!Reflect.get(window, "releasePreview"));
  await expect(apply).toBeDisabled();
  await marker.hover();
  await page.mouse.down();
  await page.evaluate(() => {
    Reflect.set(window, "holdPreview", false);
    Reflect.get(window, "releasePreview")();
  });
  await expect(apply).toBeEnabled();
  await expect(marker).toHaveAttribute("transform", /translate\(0 0\)/);
  await page.mouse.up();
  await expect(x).toHaveValue("3.81");
  await marker.hover();
  await page.mouse.down();
  const box = await marker.boundingBox();
  await page.mouse.move(box!.x + 50,box!.y + 20);
  await expect(marker).not.toHaveAttribute("transform", /translate\(0 0\)/);
  await marker.dispatchEvent("pointercancel");
  await page.mouse.up();
  await expect(x).toHaveValue("3.81");
  await expect(marker).toHaveAttribute("transform", /translate\(0 0\)/);
  await x.fill("-200");
  await expect(apply).toBeEnabled();
  await expect(marker).toBeInViewport({ratio:1});
  await expect(editor.locator('[data-pad="8"]')).toBeInViewport({ratio:1});
});

test("origin-only preview rejects invalid or unsupported moves and supports discard", async ({ page }) => {
  const { editor, button, applied } = await open(page);
  const x = editor.getByLabel("Origin X");
  const apply = button("Apply changes");
  await x.fill("");
  await expect(editor.getByRole("alert")).toContainText("both origin coordinates");
  await expect(apply).toBeDisabled();
  await x.fill("0.1234567");
  await expect(editor.getByRole("alert")).toContainText("six decimal places");
  await x.fill("999");
  await expect(editor.getByRole("alert")).toContainText("unsupported graphic");
  await expect(apply).toBeDisabled();
  await button("Reset origin").click();
  await expect(editor.getByRole("alert")).toHaveCount(0);
  await expect(apply).toBeDisabled();
  await x.fill("-0.123456");
  await expect(apply).toBeEnabled();
  await page.keyboard.press("Escape");
  await page.getByText("Keep editing").click();
  await expect(x).toHaveValue("-0.123456");
  await button("Cancel").click();
  await page.getByRole("button",{name:"Discard",exact:true}).click();
  await expect(editor).toHaveCount(0);
  expect(await applied()).toBeUndefined();
});

test("custom primitives, layers, model vectors, zone and group records use sparse changes", async ({ page }) => {
  const { editor, button, applied } = await open(page);
  await editor.getByLabel("Shape", { exact: true }).selectOption("roundrect");
  await editor.getByLabel("Shape", { exact: true }).selectOption("custom");
  await editor.getByLabel("Layers", { exact: true }).fill("*.Cu F.Mask");
  await editor.getByLabel("Primitive", { exact: true }).selectOption("circle");
  await button("Add primitive").click();
  await editor.getByText("2 · Circle").click();
  await editor.getByLabel("Center X").fill("0.7");
  await button("Pad 2").click();
  await editor.getByLabel("Drill offset X").fill("0.2");
  await expect(editor.getByLabel("Drill offset Y")).toHaveValue("0");
  await button("Revert item").click();
  await button("3D model · Socket.step").click();
  await editor.getByLabel("scale Y").fill("2");
  await button("Rectangle").click();
  await editor.getByLabel("Stroke width").fill("0.2");
  for (const tag of ["zone", "group", "pad"])
  {
    await editor.getByLabel("New item").selectOption(tag);
    await button("Add").click();
    if (tag === "zone") { await editor.getByLabel("tracks").selectOption("allowed"); }
    if (tag === "group") { await editor.getByLabel("Group name").fill("Mechanical"); }
  }
  await button("Remove item…").click();
  await page.getByRole("button", { name: "Remove", exact: true }).click();
  await button("Apply changes").click();
  await expect(editor).toHaveCount(0);
  const changes = await applied();
  expect(changes.map(c => c.index)).toEqual([4, 5, 13, null, null]);
  expect(changes[0].text).toContain("(width 0.2)");
  expect(changes[1].text).toContain('(layers "*.Cu" "F.Mask")');
  expect(changes[1].text).not.toContain("roundrect_rratio");
  expect(changes[1].text).toContain("(gr_circle (center 0.7 0)");
  expect(changes[2].text).toContain("(scale (xyz 1 2 1))");
  expect(changes[3].text).toContain("(tracks allowed)");
  expect(changes[4].text).toContain('(group "Mechanical"');
  expect(changes[4].text).toContain('(members "p-1")');
});

test("invalid and empty source cannot apply, Escape offers explicit discard", async ({ page }) => {
  const { editor, button, applied } = await open(page);
  await button("KiCad source").click();
  await editor.getByLabel("KiCad record").fill("invalid");
  await expect(editor.getByRole("alert")).toContainText("Invalid KiCad record");
  await editor.getByLabel("KiCad record").fill("");
  await expect(editor.getByRole("alert")).toContainText("Enter a record");
  await expect(button("Apply changes")).toBeDisabled();
  await button("Revert item").click();
  await editor.getByLabel("KiCad record").fill('(pad "1" thru_hole rect)');
  await page.keyboard.press("Escape");
  await page.getByText("Keep editing").click();
  await expect(editor.getByLabel("KiCad record")).toHaveValue('(pad "1" thru_hole rect)');
  await button("Cancel").click();
  await page.getByRole("button", { name: "Discard", exact: true }).click();
  await expect(editor).toHaveCount(0);
  expect(await applied()).toBeUndefined();
});
