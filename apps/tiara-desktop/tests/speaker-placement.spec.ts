import { expect, test, type Page } from "@playwright/test";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot, type ComponentProperties, type Edit, type Part, type PartSymbol, type Point, type Snapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

async function open(page: Page, installed: boolean)
{
  await mockTauri(page, ({ empty, analysis, installed }) => {
    const sheet: Snapshot = { ...empty, name: "Audio.tsc", format: "tsc", interactiveOwner: "Audio:[]" };
    const part: Part = { id: 1, kind: "Speaker", label: "SP1", value: "8", at: { x: 0, y: 0 }, rotation: "None", mirrored: false,
      hidden: false, locked: false, pins: [{ name: "+", offset: { x: 0, y: 0 } }, { name: "-", offset: { x: 0, y: 5 } }] };
    const symbol: PartSymbol = { id: part.id, class: 0x23d, name: "Speaker", available: true, notices: [],
      bounds: { left: -0.5, right: 2, top: 0, bottom: 5 }, primitives: [
        { type: "polyline", points: [{ x: 0, y: 0 }, { x: 0, y: 1.5 }, { x: 0.5, y: 1.5 }, { x: 2, y: 0.5 },
          { x: 2, y: 4.5 }, { x: 0.5, y: 3.5 }, { x: 0, y: 3.5 }, { x: 0, y: 5 }] },
        { type: "polyline", points: [{ x: 0, y: 1.5 }, { x: -0.5, y: 1.5 }, { x: -0.5, y: 3.5 }, { x: 0, y: 3.5 }] },
        { type: "line", from: { x: 0.5, y: 1.5 }, to: { x: 0.5, y: 3.5 } },
      ] };
    type State = { part: Part; io: ComponentProperties["speaker_io"] };
    let io: State["io"] = "none";
    let undo: State | undefined;
    let saved: State | undefined;
    const calls: { command: string; args: Record<string, unknown> }[] = [];
    function place(at: Point)
    {
      sheet.parts = [{ ...part, at }];
      sheet.symbols = [symbol];
      sheet.selected = [1];
    }
    Object.assign(window, { isTauri: true, speakerCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) => {
        calls.push({ command, args });
        switch (command)
        {
          case "analysis_status": return analysis;
          case "library_snapshot": return { installed, totalModels: 0, categories: [], groups: installed ? [
            { id: "basic", name: "Basic", entries: [] },
            { id: "meters", name: "Meters", entries: [
              { id: "id_component_speaker", name: "Speaker", key: "synthetic-60", kind: null, nativeKind: "Speaker", category: null },
            ] },
          ] : [] };
          case "component_preview": return { part, symbol };
          case "place_component":
            if (!installed || args.id !== "synthetic-60") { throw new Error("Missing registered speaker"); }
            place(args.at as Point);
            break;
          case "edit": {
            const edit = args.edit as Edit;
            if (edit.type === "place" && !installed && edit.kind === "Speaker") { place(edit.at); }
            if (edit.type === "componentPlacement") { sheet.parts[0].rotation = edit.rotation; }
            if (edit.type === "undo" && undo) { sheet.parts = [undo.part]; io = undo.io; sheet.canUndo = false; }
            break;
          }
          case "component_properties": return { session: "speaker-1", part: structuredClone(sheet.parts[0]), speaker_io: io, value_editor: { kind: "plain" } };
          case "apply_component_properties":
            if (!(Number(args.value) > 0)) { throw new Error("Speaker resistance must be positive."); }
            undo = { part: structuredClone(sheet.parts[0]), io };
            sheet.canUndo = true;
            sheet.modified = true;
            Object.assign(sheet.parts[0], { label: args.label, value: args.value });
            io = args.speakerIo as State["io"];
            break;
          case "save_document":
            saved = { part: structuredClone(sheet.parts[0]), io };
            sheet.modified = false;
            break;
          case "open_document":
            if (!saved) { throw new Error("Save first."); }
            sheet.parts = [saved.part]; io = saved.io;
            break;
        }
        return structuredClone(sheet);
      },
    } });
  }, { empty: emptySnapshot, analysis: emptyAnalysis, installed });
  await page.goto("/");
  await page.getByLabel("Component group").selectOption({ label: "Meters" });
  await page.getByLabel("Find components").fill("speaker");
  await page.getByRole("button", { name: /^Speaker/ }).click();
  if (installed)
  {
    await expect(page.getByLabel("Component symbol preview")).toBeVisible();
    await page.getByRole("button", { name: "Place component", exact: true }).click();
  }
  else { await expect(page.locator(".status-bar")).toContainText("Place speaker"); }
  const sheet = page.getByRole("application", { name: "Schematic sheet" });
  await sheet.click({ position: { x: 240, y: 175 } });
  await expect(sheet.locator(".pin")).toHaveCount(2);
  const edit = page.getByRole("button", { name: "Edit component properties" });
  const dialog = page.getByRole("dialog", { name: "Properties of Speaker" });
  const channel = dialog.getByLabel("Speaker I/O");
  const resistance = dialog.getByLabel("Resistance (Ω)");
  const calls = (command: string) => page.evaluate(cmd => (window as unknown as {
    speakerCalls: { command: string; args: unknown }[];
  }).speakerCalls.filter(call => call.command === cmd).map(call => call.args), command);
  return { edit, dialog, channel, resistance, calls, sheet };
}

test("offline native Meters speaker exposes four I/O states, validates edits and keeps transformed pins through undo and reopen", async ({ page }) => {
  const { edit, dialog, channel, resistance, calls, sheet } = await open(page, false);
  await page.getByLabel("Rotation", { exact: true }).selectOption("Quarter");
  await page.getByRole("button", { name: "Apply placement" }).click();
  const geometry = sheet.locator("[data-part-geometry]");
  const transformedPins = () => geometry.locator(".pin").evaluateAll(pins => pins.map(pin => {
    const circle = pin as SVGCircleElement;
    const transform = new DOMMatrix(getComputedStyle(circle.parentElement!).transform);
    const offset = new DOMPoint(circle.cx.baseVal.value, circle.cy.baseVal.value).matrixTransform(transform);
    return [Math.round(offset.x), Math.round(offset.y)];
  }));
  await expect(geometry).toHaveAttribute("transform", /rotate\(90\)/);
  expect(await transformedPins()).toEqual([[0, 0], [-60, 0]]);
  await edit.click();
  await expect(channel.locator("option")).toHaveText(["None", "Mono", "Left", "Right"]);
  await expect(channel).toHaveValue("none");
  await expect(resistance).toHaveValue("8");
  await channel.selectOption("mono");
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  expect(await calls("apply_component_properties")).toEqual([]);
  await edit.click();
  await expect(channel).toHaveValue("none");
  await dialog.getByLabel("Label", { exact: true }).fill("SP2");
  await resistance.fill("0");
  await channel.selectOption("left");
  const ok = dialog.getByRole("button", { name: "OK", exact: true });
  await ok.click();
  await expect(dialog.getByRole("alert")).toContainText("must be positive");
  await expect(channel).toHaveValue("left");
  await resistance.fill("16");
  await expect(dialog.getByRole("alert")).toHaveCount(0);
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await dialog.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/speaker-properties.png" });
  }
  await ok.click();
  await expect(dialog).toHaveCount(0);
  expect((await calls("apply_component_properties")).at(-1)).toEqual({ session: "speaker-1", label: "SP2", value: "16", speakerIo: "left" });
  await sheet.focus();
  await page.keyboard.press("Control+s");
  await expect.poll(() => calls("save_document")).toHaveLength(1);
  await page.keyboard.press("Control+z");
  await expect(page.getByLabel("Component value")).toHaveValue("8");
  expect(await transformedPins()).toEqual([[0, 0], [-60, 0]]);
  await edit.click();
  await expect(channel).toHaveValue("none");
  await page.keyboard.press("Escape");
  await sheet.focus();
  await page.keyboard.press("Control+o");
  await expect(page.getByLabel("Component value")).toHaveValue("16");
  expect(await transformedPins()).toEqual([[0, 0], [-60, 0]]);
  await edit.click();
  await expect(channel).toHaveValue("left");
  await expect(dialog.getByLabel("Label", { exact: true })).toHaveValue("SP2");
});

test("registered Meters speaker uses its native key and can explicitly turn audio off", async ({ page }) => {
  const { edit, dialog, channel, resistance, calls } = await open(page, true);
  expect(await calls("place_component")).toEqual([{ id: "synthetic-60", at: expect.any(Object) }]);
  for (const io of ["right", "mono", "none"])
  {
    await edit.click();
    await expect(resistance).toHaveValue("8");
    await channel.selectOption(io);
    await dialog.getByRole("button", { name: "OK", exact: true }).click();
    await expect(dialog).toHaveCount(0);
    expect((await calls("apply_component_properties")).at(-1)).toEqual({ session: "speaker-1", label: "SP1", value: "8", speakerIo: io });
  }
});
