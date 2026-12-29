import { expect, test } from "@playwright/test";

test("image OCR separates references, values and net names while preserving the original scan", async ({ page }) =>
{
  await page.route("/ocr-test", route => route.fulfill({ contentType: "text/html", body: "<!doctype html>" }));
  await page.goto("/ocr-test");
  const samples = await page.evaluate(async () =>
  {
    const path = "/src/image-import/ocr.ts";
    const { readLabels }: typeof import("../src/image-import/ocr") = await import(path);
    const canvas = document.createElement("canvas");
    const width = canvas.width = 480;
    const height = canvas.height = 450;
    const ctx = canvas.getContext("2d", { willReadFrequently: true })!;
    return ["22px Consolas, monospace", "24px Arial, sans-serif", "30px monospace"].map(font =>
    {
      ctx.fillStyle = "white";
      ctx.fillRect(0, 0, width, height);
      ctx.fillStyle = "black";
      ctx.font = font;
      const lines = ["R1 10k", "R2 4.7k", "V1 10V", "C1 100n", "C2 22pF", "OUT", "-5V", ".5V", "2.2pF"];
      lines.forEach((text, i) => ctx.fillText(text, 20, 38 + i * 48));
      ctx.fillText("R9", 315, 80);
      ctx.fillRect(210, 261, 200, 3);

      const pixels = ctx.getImageData(0, 0, width, height).data;
      const ink = Uint8Array.from({ length: width * height }, (_, i) => Number(pixels[4 * i] < 150));
      const original = ink.slice();
      const raster = { width, height, ink, stroke: 3 };
      const labels = readLabels(raster, [
        { left: 300, top: 45, right: 410, bottom: 86 },
        { left: 210, top: 262, right: 409, bottom: 262 },
      ]);
      const covered = readLabels(raster, [{ left: 0, top: 0, right: width - 1, bottom: height - 1 }]);
      return {
        font, labels, covered,
        unchanged: original.every((value, i) => ink[i] === value),
        expected: lines.flatMap(line => line.split(" ")),
      };
    });
  });
  for (const { font, labels, covered, expected, unchanged } of samples) {
    expect(unchanged, font).toBe(true);
    expect(covered, font).toEqual([]);
    expect(labels.map(l => l.text), font).toEqual(expected);
    for (const { score, box } of labels) {
      expect(score).toBeGreaterThan(0.7);
      expect(score).toBeLessThanOrEqual(1);
      expect(box.right).toBeLessThan(200);
      expect(box.left).toBeGreaterThanOrEqual(20);
      expect(box.top).toBeLessThan(box.bottom);
    }
  }
});
