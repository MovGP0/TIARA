import { expect, test } from "@playwright/test";
import { calls, openBoard, setup } from "./fixtures/pcb";

test("forward annotation reviews net and route changes and requires explicit acceptance", async ({ page }) =>
{
  const wizard = await setup(page, "annotation");
  await page.keyboard.press("Control+Shift+p");
  await wizard.getByLabel("Modify existing project").check();
  const compare = wizard.getByRole("button", { name: "Compare schematic…" });
  await wizard.getByLabel("Show all projects").check();
  await wizard.getByLabel("Existing project", { exact: true }).selectOption("0");
  await expect(compare).toHaveCount(0);
  await wizard.getByLabel("Existing project", { exact: true }).selectOption("1");
  await wizard.getByRole("button", { name: "Choose footprints…" }).click();
  await expect(wizard.getByRole("button", { name: "Choose footprint Passive:R_1206" })).toBeVisible();
  await compare.click();
  const review = page.getByRole("dialog", { name: "Update PCB from schematic" });
  await expect(review).toContainText("J2.1 VIN → SENSE");
  await expect(review).toContainText("R1 6.8k → 10k");
  await expect(review).toContainText("#3 · VIN front · 0.25 mm");
  if (process.env.TIARA_PCB_SCREENSHOTS)
  {
    await review.screenshot({ path: process.env.TIARA_PCB_SCREENSHOTS + "/pcb-forward.png" });
  }
  await page.keyboard.press("Escape");
  await expect(compare).toBeVisible();
  expect((await calls(page)).at(-1)?.kind).toBe("discardForward");
  await compare.click();
  await review.getByRole("button", { name: "Open updated copy" }).click();
  await expect(wizard.locator(".pcb-svg")).toBeVisible();
  await expect(wizard.getByText(/Unsaved/)).toBeVisible();
  expect((await calls(page)).map(a => a.kind)).toEqual(["open", "previewForward", "discardForward", "previewForward", "applyForward"]);
});

test("back annotation preserves drafts on cancel, rejects collisions and exports only changed names", async ({ page }) =>
{
  const { button } = await openBoard(page, "annotation");
  await button("Back-annotate…").click();
  const dialog = page.getByRole("dialog", { name: "Back-annotate references" });
  const save = dialog.getByRole("button", { name: "Export pair…" });
  const first = dialog.getByLabel("New reference for R1");
  await expect(save).toBeDisabled();
  await first.fill("r2");
  await expect(dialog.getByRole("alert")).toContainText("already in use");
  await expect(save).toBeDisabled();
  await first.fill("R10");
  await dialog.getByLabel("New reference for R2").fill("r10");
  await expect(save).toBeDisabled();
  await dialog.getByRole("button", { name: "Reset R2" }).click();
  await expect(save).toBeEnabled();
  if (process.env.TIARA_PCB_SCREENSHOTS)
  {
    await dialog.screenshot({ path: process.env.TIARA_PCB_SCREENSHOTS + "/pcb-back-annotation.png" });
  }
  await dialog.getByRole("searchbox").fill("Output");
  await expect(first).toHaveCount(0);
  await expect(dialog).toContainText("R1 → R10");
  await save.click();
  await expect(save).toBeVisible();
  await save.click();
  await expect(page.getByRole("status").filter({ hasText: "Sensor-renamed.ban" })).toBeVisible();
  await page.getByRole("button", { name: "Done", exact: true }).click();
  await expect(button("Back-annotate…")).toBeVisible();
  const sent = (await calls(page)).filter(a => a.kind === "backAnnotate");
  expect(sent).toHaveLength(2);
  expect(sent[1].changes).toEqual({ R1: "R10" });
});
