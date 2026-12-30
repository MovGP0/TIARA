import { expect, test, type Page } from "@playwright/test";
import type { DebugTrace } from "../src/hdl-debugger/types";
import { emptySnapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

// Two instances execute line 5 in different delta cycles. Both see net 2.
const recorded: DebugTrace = {
  endPs: 800_000, ideal: false, modules: [
    { path: "U1", name: "Invert", language: "vhdl",
      source: `entity Invert is port (A: in bit; Y: out bit);
end Invert;
architecture rtl of Invert is
begin
  Y <= not A;
end rtl;
`, signals: [{ name: "A", kind: "input", net: 1 }, { name: "Y", kind: "output", net: 2 }],
      statements: [{ line: 5, column: 3, net: 2 }] },
    { path: "U2", name: "Buffer", language: "verilog",
      source: `\`timescale 1ns/1ps
module Buffer(input A, output Y);
  /* Delay
     the edge */
  assign #2 Y = A;
endmodule
`, signals: [{ name: "A", kind: "input", net: 2 }, { name: "Y", kind: "output", net: 3 }],
      statements: [{ line: 5, column: 3, net: 3 }] },
  ],
  events: [
    { module: 0, statement: 0, timePs: 0, delta: 0, cursor: 1, value: "1", duePs: 0 },
    { module: 1, statement: 0, timePs: 0, delta: 1, cursor: 2, value: "1", duePs: 2000 },
    { module: 0, statement: 0, timePs: 500000, delta: 0, cursor: 4, value: "0", duePs: 500000 },
    { module: 1, statement: 0, timePs: 500000, delta: 1, cursor: 5, value: "0", duePs: 502000 },
  ],
  changes: [{ net: 1, value: "0" }, { net: 2, value: "1" }, { net: 3, value: "1" },
    { net: 1, value: "1" }, { net: 2, value: "0" }, { net: 3, value: "0" }],
};

async function open(page: Page, trace = recorded, interactive = false)
{
  await mockTauri(page, ({ empty, trace }) => {
    let enabled = false;
    let published = false;
    const snapshot = { ...empty, format: "tsm", access: "edit", interactiveOwner: "a:[]", documentId: "a",
      symbols: [{ id: 1, name: "Invert", hdlSource: "vhdl", class: null, available: false, notices: [],
        bounds: { left: -1, right: 1, top: -1, bottom: 1 }, primitives: [] }],
      parts: [{ id: 1, kind: "Macro", label: "U1", value: "Invert", at: { x: 8, y: 8 }, rotation: "None",
        mirrored: false, hidden: false, locked: false, pins: [] }] };
    const title = "Digital Timing Analysis";
    const result = { id: "timing", title, engine: "Built-in digital timing solver", summary: "1 signal", domain: "archive",
      table: { columns: [], rows: [] }, archive: { plots: [{ title, xLabel: "Time (s)", yLabel: "Logic state", logarithmic: false,
        xRange: [0, 0.0000008], curves: [], digital: [
          { name: "Y", members: [], events: [{ time: 0, value: "0" }, { time: 2e-9, value: "1" }] },
        ] }] } };
    const analysis = { sources: [], canRepeat: false, helpAvailable: false, result,
      pages: [{ id: result.id, title, name: title, summary: result.summary }] };
    Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) => {
        switch (command) {
          case "analysis_status": return published ? analysis : { sources: [], result: null, canRepeat: false };
          case "interactive_status": return { owner: snapshot.interactiveOwner, epoch: "1", mode: "digital", running: false,
            busy: false, session: null, page: null, notice: null,
            analysis: published ? analysis : { sources: [], result: null, canRepeat: false } };
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          case "analysis_switch":
            if (args.switch !== "hdlDebugger") return false;
            if (args.toggle) enabled = !enabled;
            return enabled;
          case "open_digital_timing": return { endTime: "800n", owner: snapshot.interactiveOwner, repeatTiming: false };
          case "debug_hdl":
            if (!enabled || args.owner !== snapshot.interactiveOwner || args.endTime !== "800n" || args.ideal !== false)
              throw new Error("Incorrect HDL debugger request.");
            published = true;
            return { analysis, trace };
        }
        return snapshot;
      },
    } });
  }, { empty: emptySnapshot, trace });
  await page.goto("/");
  const analysis = page.getByRole("menuitem", { name: "Analysis", exact: true });
  await analysis.click();
  await page.locator('[data-command-id="EnableHDLDebugger"]').click();
  if (interactive) await page.getByRole("button", { name: "Interactive mode On/Off" }).click();
  else {
    await analysis.click();
    await page.getByRole("menuitem", { name: /^Digital Timing Analysis/ }).click();
  }
  await page.getByRole("dialog", { name: "Digital Timing Analysis" }).getByRole("button", { name: "OK" }).click();
  const dialog = page.getByRole("dialog", { name: "HDL Debugger" });
  await expect(dialog).toBeVisible();
  return dialog;
}

test("instance breakpoints, run, navigation and restart preserve the exact statement cursor", async ({ page }) => {
  const dialog = await open(page);
  const status = dialog.getByRole("status");
  const run = dialog.getByRole("button", { name: "Run", exact: true });
  const toggle = dialog.getByRole("button", { name: "Toggle Breakpoint", exact: true });
  const gutter = dialog.getByRole("button", { name: "Toggle breakpoint at line 5" });
  await expect(dialog.getByRole("button", { name: "Toggle breakpoint at line 3" })).toBeDisabled();
  await expect(status).toContainText("U1 · Line 5, col 3");
  await gutter.click();
  await run.click();
  await expect(status).toContainText("Breakpoint");
  await expect(dialog).toContainText("Statement 1 of 4");
  await page.keyboard.press("F5");
  await expect(status).toContainText("500 ns · Δ 0");
  await dialog.getByRole("button", { name: /U2 · Buffer/ }).click();
  await expect(gutter).toHaveAttribute("aria-pressed", "false");
  await toggle.click();
  await dialog.getByRole("button", { name: "Breakpoints (2)" }).click();
  await dialog.getByRole("button", { name: "U1 · Line 5", exact: true }).click();
  await expect(dialog.locator('pre[data-language="vhdl"]')).toBeVisible();
  await dialog.getByLabel("Remove breakpoint at U1 line 5").click();
  await expect(gutter).toHaveAttribute("aria-pressed", "false");
  await run.click();
  await expect(status).toContainText("500 ns · Δ 1");
  await expect(status).toContainText("Scheduled at 502 ns");
  await expect(dialog.locator("pre [data-token=comment]")).toContainText("the edge");
  await dialog.getByRole("button", { name: "Restart" }).click();
  await run.click();
  await expect(status).toContainText("0 ps · Δ 1");
  await page.keyboard.press("F9");
  await expect(dialog).toContainText("Click a circle");
  await run.click();
  await expect(run).toBeDisabled();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(page.getByRole("img", { name: "Digital waveforms", exact: true }).first()).toBeVisible();
});

test("watches follow changes before execution, across instances and after the last scheduled edge", async ({ page }) => {
  const dialog = await open(page, recorded, true);
  const output = dialog.getByRole("row").filter({ hasText: "Y" });
  await expect(output.getByRole("cell", { name: "X" })).toBeVisible();
  await dialog.getByLabel("Watch U1 · Y").click();
  await dialog.getByRole("button", { name: "Watches (1)" }).click();
  await dialog.getByLabel("Signal to watch").selectOption({ label: "U2 · Y" });
  await dialog.getByRole("button", { name: "Add watch" }).click();
  const values = dialog.locator("td strong");
  await page.keyboard.press("F11");
  await expect(values).toHaveText(["1", "X"]);
  await dialog.getByRole("button", { name: "Step Over" }).click();
  await expect(values).toHaveText(["1", "1"]);
  await page.keyboard.press("F10");
  await expect(values).toHaveText(["0", "1"]);
  await dialog.getByRole("button", { name: "Step", exact: true }).click();
  await expect(values).toHaveText(["0", "0"]);
  await expect(dialog.getByRole("status")).toContainText("800 ns");
  await page.keyboard.press("Shift+F5");
  await expect(values).toHaveText(["X", "X"]);
  await dialog.getByLabel("Remove watch U1 · Y").click();
  await expect(values).toHaveCount(1);
});

test("source navigation reveals distant statements and the gutter follows scrolling", async ({ page }) => {
  const trace = structuredClone(recorded);
  trace.modules[0].source = "\n".repeat(3000) + trace.modules[0].source;
  trace.modules[0].statements[0].line += 3000;
  trace.events[0].duePs = null;
  const dialog = await open(page, trace);
  const source = dialog.getByRole("region", { name: "Source code" });
  const active = source.getByLabel("Toggle breakpoint at line 3005", { exact: true });
  await expect(active).toBeInViewport();
  await expect(dialog.getByRole("status")).toContainText("No new edge");
  await source.evaluate(pane => pane.scrollTop = 0);
  await expect(active).toHaveCount(0);
  await dialog.getByRole("button", { name: "U1 · Line 3005, col 3" }).click();
  await expect(active).toBeInViewport();
  await source.press("ArrowUp");
  await expect(dialog.getByRole("button", { name: "Toggle Breakpoint", exact: true })).toBeDisabled();
  await source.press("ArrowDown");
  await page.keyboard.press("F9");
  await expect(active).toHaveAttribute("aria-pressed", "true");
  const header = dialog.locator("header");
  const before = (await header.boundingBox())!;
  await page.mouse.move(before.x + 30, before.y + 16);
  await page.mouse.down();
  await page.mouse.move(before.x + 80, before.y + 56);
  await page.mouse.up();
  expect((await header.boundingBox())?.x).toBeCloseTo(before.x + 50, 0);
});
