import { expect, test, type Page } from "@playwright/test";
import type { Candidate } from "../src/image-import/types";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

type Request = { owner: string; name: string; circuit: Candidate };
async function open(page: Page, failFirst = false)
{
  await mockTauri(page, ({ empty, failFirst }) => {
    let snapshot = { ...empty, format: "tsm", access: "edit", name: "Original", documentId: "a", interactiveOwner: "a:[]",
      documents: [{ id: "a", name: "Original", modified: true }] };
    const requests: Request[] = [];
    Object.assign(window, { isTauri: true, imageRequests: requests, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Request) => {
        switch (command) {
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          case "analysis_status": return { sources: [], result: null, canRepeat: false };
          case "import_schematic_image":
            requests.push(args);
            if (failFirst && requests.length === 1) throw new Error("Check the connections and retry.");
            snapshot = { ...snapshot, name: args.name, documentId: "b", interactiveOwner: "b:[]",
              documents: [...snapshot.documents, { id: "b", name: args.name, modified: true }] };
            break;
        }
        return structuredClone(snapshot);
      },
    } });
  }, { empty: emptySnapshot, failFirst });
  await page.goto("/");
  await page.getByRole("menuitem", { name: "File", exact: true }).click();
  await page.locator('[data-command-id="Import"]').hover();
  await page.locator('[data-command-id="draft-import-image"]').click();
  const dialog = page.getByRole("dialog", { name: "Import Schematic Image" });
  await expect(dialog).toBeVisible();
  const button = (name: string | RegExp) => dialog.getByRole("button", { name, exact: true });
  return {
    dialog, button, review: dialog.getByLabel(/I checked/), create: button("Create draft"),
    requests: () => page.evaluate(() => (window as unknown as { imageRequests: Request[] }).imageRequests),
  };
}

test("divider recognition, polarity review and explicit confirmation before creating a separate draft", async ({ page }) => {
  const { dialog, button, create, review, requests } = await open(page, true);
  await expect(create).toBeDisabled();
  await button("Use divider example").click();
  await expect(button("Components (4)")).toBeVisible();
  await expect(button("Net labels (1)")).toBeVisible();
  await expect(dialog.locator('[data-overlay="parts"]')).toHaveCount(4);
  await expect(dialog.locator('[data-overlay="labels"]')).toContainText("OUT");
  await expect(dialog.getByLabel("Drawing name")).toHaveValue("Divider");
  await button(/^V1\b/).click();
  await expect(dialog.getByLabel("Value", { exact: true })).toHaveValue("10");
  await expect(review).not.toBeChecked();
  await expect(create).toBeDisabled();
  if (process.env.TIARA_IMAGE_SCREENSHOTS) {
    await page.mouse.move(1, 1);
    await dialog.screenshot({ path: process.env.TIARA_IMAGE_SCREENSHOTS + "/image-review.png" });
  }
  const positiveY = dialog.getByLabel("A (+) Y");
  const negativeY = dialog.getByLabel("B (−) Y");
  const before = Number(await positiveY.inputValue());
  expect(Number(await negativeY.inputValue())).toBeGreaterThan(before);
  await review.check();
  await button("Swap polarity").click();
  await expect(review).not.toBeChecked();
  await expect(negativeY).toHaveValue(String(before));
  await button(/^R1\b/).click();
  await dialog.getByLabel("Reference").fill("R2");
  await expect(review).toBeDisabled();
  await dialog.getByLabel("Reference").fill("R3");
  await dialog.getByLabel("Value", { exact: true }).fill("2k");
  await review.check();
  expect(await requests()).toEqual([]);
  await create.click();
  await expect(dialog.getByRole("alert")).toContainText("retry");
  await expect(review).not.toBeChecked();
  await expect(dialog.getByLabel("Value", { exact: true })).toHaveValue("2k");
  await review.check();
  await create.click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByRole("tab", { name: /Original/ })).toHaveAttribute("aria-selected", "false");
  await expect(page.getByRole("tab", { name: /Divider/ })).toHaveAttribute("aria-selected", "true");
  const sent = await requests();
  expect(sent).toHaveLength(2);
  expect(sent[1]).toEqual(sent[0]);
  expect(sent[1].owner).toBe("a:[]");
  expect(sent[1].name).toBe("Divider");
  const { parts, wires, labels } = sent[1].circuit;
  expect(parts.find(p => p.kind === "V")?.b.y).toBe(before);
  expect(parts.find(p => p.label === "R3")?.value).toBe("2k");
  expect(parts.find(p => p.label === "R2")?.value).toBe("1k");
  expect(parts.find(p => p.kind === "GND")?.label).toBe("GND");
  expect(labels[0].text).toBe("OUT");
  const allEnds = wires.flatMap(w => [w.a, w.b]);
  for (const point of [...parts.flatMap(p => [p.a, p.b]), labels[0].at]) expect(allEnds).toContainEqual(point);
});

test("file input rejects invalid data, overlay edits stay local and Cancel discards them", async ({ page }) => {
  const { dialog, button, review, requests } = await open(page);
  const file = dialog.getByLabel("Schematic image file");
  await file.setInputFiles({ name: "bad.png", mimeType: "image/png", buffer: Buffer.from("invalid") });
  await expect(dialog.getByRole("alert")).toContainText("PNG");
  await file.setInputFiles("examples/image-import/Divider.png");
  await expect(button("Components (4)")).toBeVisible();
  const show = dialog.getByLabel("Show overlay");
  await show.uncheck();
  await expect(dialog.locator("svg image")).toBeVisible();
  await expect(dialog.locator(".image-mark")).toHaveCount(0);
  await show.check();
  await dialog.locator('[data-overlay="parts"]').filter({ hasText: "R2" }).first().click();
  await expect(dialog.getByLabel("Reference")).toHaveValue("R2");
  await button("Zoom in").click();
  await button("150%").click();
  await button("Add component").click();
  await dialog.getByLabel("Kind").selectOption("C");
  await expect(dialog.getByLabel("Reference")).toHaveValue("C1");
  await expect(review).toBeDisabled();
  await dialog.getByLabel("Value", { exact: true }).fill("100n");
  await expect(review).toBeEnabled();
  const handle = dialog.locator('[data-pin="0"]');
  const start = (await handle.boundingBox())!;
  const x = start.x + start.width / 2, y = start.y + start.height / 2;
  const coord = dialog.getByLabel("A X");
  const initial = Number(await coord.inputValue());
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x - 24, y);
  await page.mouse.up();
  expect(Number(await coord.inputValue())).toBeLessThan(initial);
  await button("Remove").click();
  await expect(button("Components (4)")).toBeVisible();
  await button("Use divider example").click();
  await button("Keep editing").click();
  await button("Cancel").click();
  await expect(dialog).toHaveCount(0);
  expect(await requests()).toEqual([]);
});

test("new wires and labels need exact endpoints and an explicit split for a junction", async ({ page }) => {
  const { dialog, button, review, create, requests } = await open(page);
  await button("Use divider example").click();
  await button("Add wire").click();
  await dialog.getByLabel("A X").fill("20");
  await dialog.getByLabel("A Y").fill("20");
  await expect(review).toBeDisabled();
  await dialog.getByLabel("B X").fill("100");
  await dialog.getByLabel("B Y").fill("20");
  await button("Add label").click();
  await dialog.getByLabel("Net name").fill("OUT");
  await expect(dialog).toContainText("Matching net labels electrically connect");
  await dialog.getByLabel("Net name").fill("SENSE");
  await dialog.getByLabel("A X").fill("60");
  await expect(review).toBeDisabled();
  await button(/Split the wire/).click();
  await button("Split at (60,20)").click();
  await review.check();
  await create.click();
  await expect(dialog).toHaveCount(0);
  const { circuit } = (await requests())[0];
  const mid = { x: 60, y: 20 };
  expect(circuit.wires).toContainEqual({ a: { x: 20, y: 20 }, b: mid });
  expect(circuit.wires).toContainEqual({ a: mid, b: { x: 100, y: 20 } });
  expect(circuit.labels).toContainEqual({ text: "SENSE", at: mid });
});

test("JPEG and WebP imports require manual correction when only a wire is visible", async ({ page }) => {
  const { dialog, button, review, requests } = await open(page);
  await page.setViewportSize({ width: 660, height: 900 });
  for (const type of ["jpeg", "webp"]) {
    const mimeType = "image/" + type;
    const encoded = await page.evaluate(mime => {
      const canvas = document.createElement("canvas");
      canvas.width = 300; canvas.height = 120;
      const context = canvas.getContext("2d")!;
      context.fillStyle = "white"; context.fillRect(0, 0, 300, 120);
      context.fillStyle = "black"; context.fillRect(20, 58, 260, 3);
      return canvas.toDataURL(mime).split(",")[1];
    }, mimeType);
    await dialog.getByLabel("Schematic image file").setInputFiles({
      name: `wire-${type}.${type}`, mimeType, buffer: Buffer.from(encoded, "base64"),
    });
    await expect(dialog.getByLabel("Drawing name")).toHaveValue("wire-" + type);
    await expect(button("Wires (1)")).toBeVisible();
    await expect(dialog).toContainText("Add a component");
    await expect(review).toBeDisabled();
    expect(await dialog.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
  }
  expect(await requests()).toEqual([]);
});
