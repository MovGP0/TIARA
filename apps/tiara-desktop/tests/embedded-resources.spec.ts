import { expect, test, type Page } from "@playwright/test";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

async function open(page: Page)
{
  await mockTauri(page, ({ empty, analysis }) =>
  {
    const revision = 2_500_000;
    const rows = [
      { id: 0, name: "Header 2×3", library: "Connectors", kind: "footprint" },
      { id: 1, name: "Socket 2×3", library: "Connectors", kind: "footprint" },
      { id: revision, name: "Header", library: "Headers", kind: "symbol" },
      { id: revision + 1, name: "Pin strip", library: "Headers", kind: "symbol" },
    ];
    const file = (name: string, kind: string, checksum = "92670c65ca96db7988deafe8c2ac5694") => ({ name, kind, checksum });
    const pdf = file("Header.pdf", "datasheet", "7ad68d9128f0019c970677b67a0b02d992385f10b11734250bb41e5575c13428");
    const model = file("Header.step", "model", "bd58d072a67474f5a2448945f00ecc61");
    const resources = [
      [pdf, model, file("Labels.otf", "font")], [],
      [pdf, file("Labels.TTF", "font")],
      [file("Housing.STP", "model"), file("Shell.wrl", "model"), file("Clip.x3d", "model"),
        file("Assembly.step", "datasheet"), file("Notes.pdf", "other"), file("Font.otf.txt", "font"), file("Drawing.pdf", "model")],
    ];
    const pins = ["A", "B"].map((name, i) => ({ number: String(i + 1), name, electrical: "passive", shape: "line",
      hidden: false, position_nm: [i ? 4000000 : -4000000, 0], angle: i ? 180 : 0,
      length_nm: 2000000, name_size_nm: 700000, number_size_nm: 700000, unit: 1, style: 1 }));
    const pads = Array.from({ length: 6 }, (_, index) => ({ number: String(index + 1), kind: "thru_hole",
      shape: index ? "circle" : "rect", size_mm: [1.7, 1.7], drill_mm: [1, 1], angle: 0,
      position_mm: [Math.floor(index / 2) * 2.54, (index % 2) * 2.54], layers: ["*.Cu", "*.Mask"] }));
    const calls: unknown[] = [];
    let saves = 0;
    Object.assign(window, { isTauri: true, resourceCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        switch (command)
        {
          case "analysis_status": return analysis;
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          case "symbol_libraries": return [{ name: "Headers", revision, count: 2, edited: false }];
          case "find_library_parts": {
            const found = rows.filter(row => (!args.symbolsOnly || row.kind === "symbol") &&
              (!args.footprintsOnly || row.kind === "footprint") && (!args.library || row.library === args.library));
            return { rows: found, total: found.length };
          }
          case "library_part": {
            const n = rows.findIndex(row => row.id === args.id);
            const { name, kind, library } = rows[n];
            const path = "kicad-embed://" + (n === 0 ? model : pdf).name;
            const data = kind === "symbol" ? { name, fields: [{ name: "Datasheet", value: path }], pins,
              artwork: { graphics: [], show_names: true, show_numbers: true, name_offset_nm: 180000 },
              body_styles: ["Default"], include_in_bom: true, on_board: true }
              : { name, description: "Dual row header", layer: "F.Cu", tags: "2.54 mm pitch", fields: [], pads,
                models: n ? [] : [{ path, visible: true, offset_mm: [0,0,0], rotation_deg: [0,0,0], scale: [1,1,1], opacity: 1 }] };
            const links = n === 0 || n === 2 ? [{ path, status: "Embedded" }] : [];
            return { library, asset: { kind, data }, footprint_id: null, links, resources: resources[n] };
          }
          case "verify_part_resource":
            calls.push({ command, args });
            if (Reflect.get(window, "delayVerify"))
            {
              return new Promise(resolve => Reflect.set(window, "finishVerify", () => resolve({ bytes: 123, legacy: false })));
            }
            if (args.id === revision && args.index === 0) { throw new Error("Checksum mismatch for Header.pdf"); }
            if (args.id === revision && args.index === 1) { throw new Error("Embedded file exceeds the size limit."); }
            return args.index === 1 ? { bytes: 18432, legacy: true } : { bytes: 896, legacy: false };
          case "save_part_resource":
            calls.push({ command, args });
            if (args.id === revision) { throw new Error("Could not read the embedded font."); }
            return ++saves > 1;
          case "inspect_footprint_model":
            calls.push({ command, args });
            return { format: "STEP", bytes: 18432, counts: [["Entities", 16]] };
          case "preview_footprint_model":
            calls.push({ command, args });
            return { visible: true, surfaces: [{ positions: [[0,0,0], [1,0,0], [0,1,0]], normals: [], triangles: [[0,1,2]],
              solid: false, material: { diffuse: [0.2,0.5,0.9], emissive: [0,0,0], specular: [0,0,0], shininess: 0, opacity: 1 } }] };
        }
        return structuredClone(empty);
      },
    } });
  }, { empty: emptySnapshot, analysis: emptyAnalysis });
  await page.goto("/");
  await page.getByLabel("Component library panel").getByRole("button", { name: "Library manager" }).click();
  const manager = page.getByRole("dialog", { name: "Library manager" });
  const select = (name: RegExp) => manager.getByRole("navigation", { name: "Library results" }).getByRole("button", { name }).click();
  const file = (name: string) => manager.getByRole("group", { name, exact: true });
  const calls = () => page.evaluate(() => Reflect.get(window, "resourceCalls"));
  return { manager, select, file, calls };
}

test("footprint resources are lazy and verified by index, with cancellable save and embedded STEP preview", async ({ page }) =>
{
  const { manager, select, file, calls } = await open(page);
  await select(/Header 2×3/);
  await expect(manager.getByRole("heading", { name: "Embedded files (3)" })).toBeVisible();
  const pdf = file("Header.pdf");
  const model = file("Header.step");
  await expect(pdf).toContainText("datasheet");
  await expect(pdf.locator("code")).toHaveText(/^[0-9a-f]{64}$/);
  await expect(model.locator("code")).toHaveText("bd58d072a67474f5a2448945f00ecc61");
  await expect(file("Labels.otf").getByText("Save copy…")).toBeEnabled();
  expect(await calls()).toEqual([]);
  await model.getByText("Verify").click();
  await expect(model.getByRole("status")).toHaveText(/Legacy KiCad checksum matched · limited integrity check · 18\D?432 bytes/);
  await expect(model.getByRole("status")).not.toContainText("Verified");
  await expect(pdf.getByRole("status")).toHaveCount(0);
  await pdf.getByText("Verify").click();
  await expect(pdf.getByRole("status")).toHaveText("Verified · 896 bytes");
  if (process.env.TIARA_TEXT_SCREENSHOTS)
  {
    await manager.screenshot({ path: process.env.TIARA_TEXT_SCREENSHOTS + "/embedded.png" });
  }
  await pdf.getByText("Save copy…").click();
  await expect(pdf.getByRole("status")).toHaveText("Verified · 896 bytes · Save cancelled.");
  await pdf.getByText("Save copy…").click();
  await expect(pdf.getByRole("status")).toHaveText("Verified · 896 bytes · Copy saved.");
  await manager.getByRole("button", { name: "Inspect 3D model 1" }).click();
  await expect(manager.getByText("Entities")).toBeVisible();
  await manager.getByRole("button", { name: "Preview 3D model 1" }).click();
  await expect(manager.getByRole("img", { name: "3D model 1" })).toBeVisible();
  expect(await calls()).toEqual([
    { command: "verify_part_resource", args: { id: 0, index: 1 } },
    { command: "verify_part_resource", args: { id: 0, index: 0 } },
    { command: "save_part_resource", args: { id: 0, index: 0 } },
    { command: "save_part_resource", args: { id: 0, index: 0 } },
    { command: "inspect_footprint_model", args: { footprint: 0, model: 0 } },
    { command: "preview_footprint_model", args: { footprint: 0, model: 0 } },
  ]);
});

test("symbol resource errors stay on their row and stale verification cannot follow a new selection", async ({ page }) =>
{
  const { manager, select, file, calls } = await open(page);
  await select(/Header.*Headers/);
  const pdf = file("Header.pdf");
  const font = file("Labels.TTF");
  await pdf.getByText("Verify").click();
  await font.getByText("Verify").click();
  await expect(pdf.getByRole("alert")).toContainText("Checksum mismatch");
  await expect(font.getByRole("alert")).toContainText("size limit");
  await font.getByText("Save copy…").click();
  await expect(font.getByRole("alert")).toContainText("Could not read");
  expect(await calls()).toEqual([
    { command: "verify_part_resource", args: { id: 2_500_000, index: 0 } },
    { command: "verify_part_resource", args: { id: 2_500_000, index: 1 } },
    { command: "save_part_resource", args: { id: 2_500_000, index: 1 } },
  ]);
  await page.evaluate(() => Reflect.set(window, "delayVerify", true));
  await pdf.getByText("Verify").click();
  await expect(pdf.getByRole("status")).toHaveText("Verifying…");
  await expect(pdf.getByText("Save copy…")).toBeDisabled();
  await expect(font.getByText("Verify")).toBeEnabled();
  await select(/Header 2×3/);
  await expect(file("Header.step")).toBeVisible();
  await page.evaluate(async () =>
  {
    Reflect.get(window, "finishVerify")();
    await new Promise(requestAnimationFrame);
  });
  await expect(pdf.getByRole("status")).toHaveCount(0);
  await expect(manager.getByRole("alert")).toHaveCount(0);
  await select(/Socket 2×3/);
  await expect(manager.getByRole("heading", { name: /Embedded files/ })).toHaveCount(0);
});

test("Save copy requires both a supported kind and the corresponding file extension", async ({ page }) =>
{
  const { select, file, calls } = await open(page);
  await select(/Pin strip/);
  for (const name of ["Housing.STP", "Shell.wrl", "Clip.x3d"])
  {
    await expect(file(name).getByText("Save copy…")).toBeEnabled();
  }
  for (const name of ["Assembly.step", "Notes.pdf", "Font.otf.txt", "Drawing.pdf"])
  {
    await expect(file(name).getByText("Verify")).toBeEnabled();
    await expect(file(name).getByText("Save copy…")).toHaveCount(0);
  }
  expect(await calls()).toEqual([]);
});
