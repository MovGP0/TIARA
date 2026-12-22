import { expect, test } from "@playwright/test";
import { emptyAnalysis } from "../src/analysis";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

for (const [command, mode, progress] of [
  ["Re-compile Library", "recompile", "Recompiling SPICE libraries…"],
  ["Re-build Library", "rebuild", "Rebuilding SPICE libraries…"],
] as const)
{
  test(`${command} sends the indexing mode, shows progress and reports the outcome`, async function indexesLibraryFromTools({ page })
  {
    await mockTauri(page, ({ document, analysis }) =>
    {
      const library = { revision: "initial", installed: false, totalModels: 0, categories: [], groups: [] };
      Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: {
        invoke: async (name: string, args: Record<string, unknown> = {}) =>
        {
          if (name === "analysis_status") { return analysis; }
          if (name === "library_snapshot") { return library; }
          if (name !== "reload_library") { return document; }
          await new Promise<void>((finish) => Object.assign(window, { finishIndex: finish }));
          if (args.mode === "rebuild") { throw new Error("locked.lib requires an external index"); }
          return { library: { ...library, revision: "updated" }, document, message: `${args.mode} reused 2 indexes` };
        },
      } });
    }, { document: emptySnapshot, analysis: emptyAnalysis });
    await page.goto("/");
    await page.getByRole("menuitem", { name: "Tools", exact: true }).click();
    await page.getByRole("menuitem", { name: command, exact: true }).click();
    const status = page.locator(".status-bar [role=status]");
    await expect(status).toHaveText(progress);
    await page.evaluate(() => (window as unknown as { finishIndex: () => void }).finishIndex());
    if (mode === "rebuild")
    {
      await expect(page.getByRole("alert")).toContainText("locked.lib requires an external index");
      await expect(status).toHaveText("Ready");
    }
    else { await expect(status).toHaveText("recompile reused 2 indexes"); }
  });
}
