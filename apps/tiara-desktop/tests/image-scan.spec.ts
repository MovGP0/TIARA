import { expect, test } from "@playwright/test";
import divider from "../examples/image-import/Divider.json" with { type: "json" };

test("the PNG yields the exact graph used by the native solver tests, including on dark paper", async ({ page }) => {
  await page.route("/scan-test", route => route.fulfill({ contentType: "text/html", body: "<!doctype html>" }));
  await page.goto("/scan-test");
  const results = await page.evaluate(async () => {
    const path = "/src/image-import/scan.ts";
    const { scan }: typeof import("../src/image-import/scan") = await import(path);
    const file = await (await fetch("/examples/image-import/Divider.png")).blob();
    const image = await createImageBitmap(file);
    const canvas = document.createElement("canvas");
    canvas.width = image.width;
    canvas.height = image.height;
    const context = canvas.getContext("2d")!;
    context.filter = "invert(100%)";
    context.drawImage(image, 0, 0);
    image.close();
    const dark = await new Promise<Blob>(resolve => canvas.toBlob(b => resolve(b!)));
    const graphs = [];
    for (const blob of [file, dark]) {
      const { warnings, circuit } = await scan(blob);
      graphs.push({ warnings, circuit });
    }
    return graphs;
  });
  for (const result of results) expect(result).toEqual({ warnings: [], circuit: divider });
});
