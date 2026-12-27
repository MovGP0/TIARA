import { expect, test, type Page } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

async function openSelection(page: Page, picture: boolean)
{
  await mockTauri(page, ({ empty, picture }) =>
  {
    const state = {
      ...empty, access: "edit", interactiveOwner: "document-1:[]", clipboardSource: "1234567890abcdef",
      selected: picture ? [1, 3] : [1], canPaste: false,
      wires: [
        { id: 1, kind: "Wire", from: { x: -3, y: 1 }, to: { x: 2, y: 1 } },
        { id: 2, kind: "Wire", from: { x: 30, y: 20 }, to: { x: 50, y: 20 } },
      ],
      netNames: [{ wire: 1, name: "OUT", at: { x: 2, y: 1 }, visible: true }],
      virtualLabels: [
        { id: 4, end: { id: 1 }, label: "SENSE", at: { x: 0, y: 0 }, offset: { x: 3, y: -1 } },
        { id: 5, end: { id: 2 }, label: "OTHER", at: { x: 30, y: 19 }, offset: { x: 0, y: -1 } },
      ],
      pictures: picture ? [{ id: 3, x: -1, y: 2, width: 3, height: 2, inset: 0, borderWidth: 0, media: "png" }] : [],
    };
    const copied: unknown[] = [];
    Object.assign(window, { isTauri: true, copied,
      __TAURI_INTERNALS__: { invoke: async (command: string, args: Uint8Array) =>
      {
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "analysis_status") { return { sources: [], result: null, canRepeat: false, helpAvailable: false }; }
        if (command === "schematic_picture_preview")
        {
          const image = document.createElement("canvas");
          image.width = image.height = 1;
          const context = image.getContext("2d");
          if (!context) { throw new Error("Missing test canvas"); }
          context.fillStyle = "#ff0000";
          context.fillRect(0, 0, 1, 1);
          const blob = await new Promise<Blob | null>((resolve) => image.toBlob(resolve));
          if (!blob) { throw new Error("Missing test picture"); }
          return blob.arrayBuffer();
        }
        if (command === "copy_schematic_artwork")
        {
          const view = new DataView(args.buffer, args.byteOffset, args.byteLength);
          const length = view.getUint32(0, true);
          const metadata = JSON.parse(new TextDecoder().decode(args.subarray(4, 4 + length)));
          const width = view.getUint32(4 + length, true);
          const height = view.getUint32(8 + length, true);
          const pixelAt = 12 + length;
          const artworkAt = pixelAt + width * height * 4;
          const pixels = args.subarray(pixelAt, artworkAt);
          const svg = new TextDecoder().decode(args.subarray(artworkAt));
          const hasRed = pixels.some((channel, index) => index % 4 === 0 && channel === 255 &&
            pixels[index + 1] === 0 && pixels[index + 2] === 0);
          copied.push({ metadata, width, height, svg, hasRed });
          if (metadata.cut)
          {
            state.wires = state.wires.filter((wire) => !state.selected.includes(wire.id));
            state.pictures = [];
            state.selected = [];
          }
          state.canPaste = true;
        }
        return structuredClone(state);
      } } });
  }, { empty: emptySnapshot, picture });
  await page.goto("/");
  await expect(page.locator('[data-wire-id="1"]')).toHaveClass(/selected/);
}

async function reads(page: Page)
{
  return page.evaluate(() => (window as unknown as {
    copied: { metadata: { cut: boolean; source: string }; width: number; height: number; svg: string; hasRed: boolean }[];
  }).copied);
}

test("schematic Copy sends the cropped selection and its visible wire ID as vector artwork", async ({ page }) =>
{
  await openSelection(page, false);
  await page.locator(".schematic").press("Control+c");
  await expect.poll(async () => (await reads(page)).length).toBe(1);
  const [copy] = await reads(page);
  expect(copy.metadata).toEqual({ cut: false, source: "1234567890abcdef" });
  expect(copy.width).toBeLessThan(260);
  expect(copy.svg).toContain('data-wire-id="1"');
  expect(copy.svg).toContain(">OUT</text>");
  expect(copy.svg).toContain(">SENSE</text>");
  expect(copy.svg).not.toContain("OTHER");
  expect(copy.svg).not.toContain('data-wire-id="2"');
  expect(copy.svg).not.toContain("wire-hit");
  await expect(page.locator('[data-wire-id="1"]')).toHaveClass(/selected/);
});

test("schematic Cut includes the embedded picture in the complete bitmap", async ({ page }) =>
{
  await openSelection(page, true);
  await expect(page.locator('[data-picture-id="3"] image')).toHaveAttribute("href", /^data:image\/png/);
  await page.locator(".schematic").press("Control+x");
  await expect.poll(async () => (await reads(page)).length).toBe(1);
  const [cut] = await reads(page);
  expect(cut.metadata.cut).toBe(true);
  expect(cut.svg).toBe("");
  expect(cut.hasRed).toBe(true);
  await expect(page.locator('[data-picture-id="3"], [data-wire-id="1"]')).toHaveCount(0);
  await expect(page.locator('[data-wire-id="2"]')).toHaveCount(1);
});
