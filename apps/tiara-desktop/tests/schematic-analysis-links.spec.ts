import { expect, test, type Page } from "@playwright/test";
import { defaultAc, defaultTransient, type AcTransferSettings } from "../src/analysis";
import type { EquationText } from "../src/formatted-text/types";
import { emptySnapshot, type SheetNote, type Snapshot } from "../src/types";
import { mockTauri } from "./fixtures/tauri";

const cases = [
  { route: "analysis.dc.transfer", command: "DCTransferCharacteristic", dialog: "DC Transfer Characteristic" },
  { route: "analysis.dc.temperature", command: "TemperatureAnalysis1", dialog: "Temperature Analysis" },
  { route: "analysis.ac.transfer", command: "ACTransferCharateristic", dialog: "AC Transfer Characteristic" },
  { route: "analysis.tr", command: "Transient", dialog: "Transient Analysis" },
  { route: "analysis.dig", command: "DigitalTransient", dialog: "Digital Timing Analysis", invoke: "open_digital_timing" },
  { route: "analysis.fourier.spectrum", command: "FourierSpectrum", dialog: "Frequency Spectrum" },
  { route: "analysis.noise", command: "Noise", dialog: "Noise Analysis", invoke: "open_noise_analysis" },
];

async function openLinkedCircuit(page: Page, format: "tsm" | "tsc")
{
  const notes: SheetNote[] = cases.map(({ route }, index) => ({
    id: index + 1, kind: "Text", textFormat: "Tina", text: `\\a(${route},tdl://${route})`, at: { x: 2, y: 1 + index * 2 },
  }));
  const formattedNotes = cases.map(({ route }, index) => ({ id: index + 1, content: {
    lines: [[{ type: "anchor", caption: [{ type: "text", value: route }], destination: `tdl://${route}` }]],
    fractionDistance: 0.5, lineHeight: 1, exponentSize: 0.75, exponentOverlap: 0.5, indexSize: 0.75, indexOverlap: 0.5, specialOverlap: 0.3,
  } as EquationText }));
  const snapshot: Snapshot = { ...emptySnapshot, format, documentId: "action-links", interactiveOwner: "action-links:[]", notes, formattedNotes,
    parts: [{ id: 20, kind: "R", label: "R1", value: "1k", at: { x: 24, y: 8 }, rotation: "None", mirrored: false, hidden: false, locked: false, pins: [] }] };
  const transient = { ...defaultTransient, endDisplay: "20u" };
  const transfer = { ...defaultAc, startFrequency: "10k" };
  await mockTauri(page, ({ snapshot, cases, transient, transfer }) =>
  {
    const calls: string[] = [];
    let acceptedTransfer = transfer;
    let runCount = 0;
    Object.assign(window, { analysisLinkCalls: calls, isTauri: true, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: { owner?: string; id?: number; destination?: string; request?: { type: string; settings?: AcTransferSettings } } = {}) =>
      {
        calls.push(command);
        if (command === "open_fourier_spectrum") {
          return {
            id: "spectrum", outputs: ["V(1)"],
            settings: {
              startTime: "0", endTime: "1u", minimumFrequency: "0", maximumFrequency: "",
              samples: "4096", window: "uniform", mode: "spectralDensity", scale: "linear",
              referenceVoltage: "1", phaseCorrection: true, diagrams: ["complexAmplitude"],
              output: "", startingPoint: "calculateOperatingPoint",
            },
          };
        }
        // A fallback snapshot here would enable HDL debugging.
        if (command === "analysis_switch") { return false; }
        if (command === "open_document") { return { ...snapshot, documentId: "other", interactiveOwner: "other:[]" }; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command === "analysis_status") { return { sources: [], result: null, canRepeat: false, helpAvailable: false,
          nativeTransient: { type: "ready", settings: transient }, nativeAcTransfer: { type: "ready", settings: acceptedTransfer } }; }
        if (command === "analysis_run" && args.request?.type === "acTransfer" && args.request.settings)
        {
          acceptedTransfer = args.request.settings;
          snapshot.modified = true;
          return { id: `transfer-${++runCount}`, title: "AC Transfer Characteristic", engine: "Built-in solver", summary: "Gain at Out", domain: "frequency",
            table: { columns: ["frequency", "H(Out)", "P(Out)"], rows: [[10000, 1, -3], [50000, 2, -48]] },
            plots: [{ title: "Bode amplitude", xLabel: "Frequency [Hz]", yLabel: "Gain [dB]", logarithmic: true,
              curves: [{ name: "H(Out)", points: [[10000, 0], [50000, 6]] }] }] };
        }
        if (command === "open_schematic_link")
        {
          if (args.owner !== snapshot.interactiveOwner || args.id === undefined) { throw new Error("Wrong schematic owner"); }
          const entry = cases[args.id - 1];
          if (args.destination !== `tdl://${entry.route}`) { throw new Error("Wrong action link"); }
          return entry.command;
        }
        if (command === "open_noise_analysis") { return { session: "noise", settings: { startFrequency: "20", endFrequency: "2k", points: "100",
          signalAmplitude: "1m", diagrams: ["output"] }, helpAvailable: false }; }
        if (command === "open_digital_timing") { return { endTime: "1m", owner: snapshot.interactiveOwner, repeatTiming: true }; }
        if (command === "digital_steps")
        {
          const { changes, startPs } = args as { changes: Record<number, { atPs: number; level: string }[]>; startPs: number };
          if (args.owner !== snapshot.interactiveOwner) { throw new Error("Wrong schematic owner"); }
          if (!Number.isSafeInteger(startPs)) { throw new Error("Missing start time"); }
          const playback = window as unknown as { pages?: number[]; failPage?: boolean };
          if (playback.pages)
          {
            playback.pages.push(startPs);
            if (startPs && playback.failPage) { throw new Error("Page failed"); }
            await new Promise((resolve) => setTimeout(resolve, 50));
            const level = changes[3]?.at(-1)?.level ?? (startPs > 0 ? "high" : "low");
            const edges = [{ atPs: startPs, level }];
            if (startPs && !changes[3]) { edges.push({ atPs: startPs + 1000, level: "low" }); }
            return { nodes: [{ net: 3, at: { x: 8, y: 8 }, name: "Input_A", input: true, edges }],
              nextPs: changes[3] ? null : startPs + 2000 };
          }
          const first = { atPs: 0, level: "low" };
          const input = changes[3] ?? [{ atPs: 200000000, level: "high" }];
          return { nodes: [
            { net: 3, at: { x: 8, y: 8 }, name: "Input_A", input: true, edges: [first, ...input] },
            { net: 2, at: { x: 24, y: 8 }, name: "Sum", input: false, edges: [first, ...input.map((edge) => ({ ...edge, atPs: edge.atPs + 42000 }))] },
          ], nextPs: null };
        }
        if (command === "run_digital_timing")
        {
          if (args.owner !== snapshot.interactiveOwner) { throw new Error("Wrong timing owner"); }
          const settings = args as { endTime: string; ideal: boolean };
          if (settings.endTime === "0") { throw new Error("End time must be greater than zero."); }
          if (settings.endTime !== "800u" || !settings.ideal) { throw new Error("Incorrect timing settings"); }
          const title = "Digital Timing Analysis";
          const result = { id: "timing-1", title, engine: "Built-in digital timing solver", summary: "2 signals", domain: "archive",
            table: { columns: [], rows: [] }, archive: { plots: [{ title, xLabel: "Time (s)", yLabel: "Logic state", logarithmic: false,
              xRange: [0, 0.0008], curves: [], digital: [
                { name: "Sum", members: [], events: [{ time: 0, value: "0" }, { time: 0.0002, value: "1" }] },
                { name: "Carry", members: [], events: [{ time: 0, value: "0" }, { time: 0.0004, value: "1" }] },
              ] }] } };
          return { sources: [], canRepeat: false, helpAvailable: false, result, pages: [{ id: result.id, title, name: title, summary: result.summary }] };
        }
        return structuredClone(snapshot);
      },
    } });
  }, { snapshot, cases, transient, transfer });
  await page.goto("/");
  return () => page.evaluate(() => (window as unknown as { analysisLinkCalls: string[] }).analysisLinkCalls);
}

for (const entry of cases)
{
  test(`the ${entry.route} link opens its regular Analysis command`, async ({ page }) =>
  {
    const calls = await openLinkedCircuit(page, "tsm");
    await page.getByRole("link", { name: entry.route, exact: true }).click();
    if (entry.dialog) { await expect(page.getByRole("dialog", { name: entry.dialog, exact: true })).toBeVisible(); }
    if (entry.invoke) { await expect.poll(calls).toContain(entry.invoke); }
  });
}

test("Digital Step-by-Step displays node levels, plays, resets and accepts input changes", async ({ page }) =>
{
  const calls = await openLinkedCircuit(page, "tsc");
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.getByText("Digital Step-by-Step", { exact: true }).click();
  const panel = page.getByRole("region", { name: "Digital Step-by-Step" });
  const time = panel.getByLabel("Simulation time");
  await expect(time).toHaveText("0 s");
  const sumLow = page.getByRole("img", { name: "Sum low" });
  const sumHigh = page.getByRole("img", { name: "Sum high" });
  await expect(sumLow.locator("rect")).toHaveAttribute("fill", "#1856b6");
  const step = panel.getByRole("button", { name: "Step Forward" });
  await step.click();
  await expect(time).toHaveText("200 µs");
  await expect(page.getByRole("img", { name: "Input_A high" })).toBeVisible();
  await expect(sumLow).toBeVisible();
  await step.click();
  await expect(time).toHaveText("200042 ns");
  await expect(sumHigh.locator("rect")).toHaveAttribute("fill", "#bd2334");
  await expect(step).toBeDisabled();
  await panel.getByRole("button", { name: "Reset" }).click();
  // Keep the first playback tick from racing the Pause click on slower machines.
  const now = new Date();
  await page.clock.install({ time: now });
  await page.clock.pauseAt(new Date(now.getTime() + 60_000));
  await panel.getByRole("button", { name: "Play" }).click();
  await panel.getByRole("button", { name: "Pause" }).click();
  await page.clock.runFor(1_000);
  await page.clock.resume();
  await expect(time).toHaveText("0 s");
  await panel.getByRole("button", { name: "Input_A 0" }).click();
  await expect(time).toHaveText("1 ps");
  await expect(sumLow).toBeVisible();
  await panel.getByRole("button", { name: "Play" }).click();
  await expect(time).toHaveText("42001 ps");
  await expect(sumHigh).toBeVisible();
  await panel.getByRole("button", { name: "Close Digital Step-by-Step" }).click();
  await expect(panel).toHaveCount(0);
  await expect(sumHigh).toHaveCount(0);
  expect((await calls()).filter((command) => command === "digital_steps")).toHaveLength(2);
});

test("Digital Step-by-Step shows released and unknown inputs in color and text", async ({ page }) =>
{
  await openLinkedCircuit(page, "tsc");
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.getByText("Digital Step-by-Step", { exact: true }).click();
  const panel = page.getByRole("region", { name: "Digital Step-by-Step" });
  const drive = panel.getByRole("combobox", { name: "Drive Input_A" });
  await drive.selectOption("highImpedance");
  const released = page.getByRole("img", { name: "Input_A high impedance", exact: true });
  await expect(released.locator("rect")).toHaveAttribute("fill", "#13763b");
  await expect(released.locator("text")).toHaveText("Z");
  await expect(panel.getByRole("button", { name: "Input_A Z" })).toBeVisible();
  await drive.selectOption("dontCare");
  const unknown = page.getByRole("img", { name: "Input_A undefined" });
  await expect(unknown.locator("rect")).toHaveAttribute("fill", "#000000");
  await expect(unknown.locator("text")).toHaveText("X");
  await expect(panel.getByLabel("Simulation time")).toHaveText("2 ps");
  await panel.getByRole("button", { name: "Input_A X" }).click();
  await expect(drive).toHaveValue("high");
  await panel.getByRole("button", { name: "Reset" }).click();
  await expect(drive).toHaveValue("low");
  await expect(panel.getByLabel("Simulation time")).toHaveText("0 s");
});

test("Digital Step-by-Step continues through pages, retries failed reads and resets after manual input", async ({ page }) =>
{
  await openLinkedCircuit(page, "tsc");
  await page.evaluate(() => { Object.assign(window, { pages: [], failPage: true }); });
  const pages = () => page.evaluate(() => (window as unknown as { pages: number[] }).pages);
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.getByText("Digital Step-by-Step", { exact: true }).click();
  const panel = page.getByRole("region", { name: "Digital Step-by-Step" });
  const time = panel.getByLabel("Simulation time");
  const action = (name: string) => panel.getByRole("button", { name, exact: true });
  await action("Play").click();
  await expect(page.getByText(/Page failed/)).toBeVisible();
  await expect(action("Play")).toBeEnabled();
  await expect(time).toHaveText("0 s");
  await page.evaluate(() => { Object.assign(window, { failPage: false }); });
  await action("Step Forward").click();
  await expect(time).toHaveText("2 ns");
  await expect(action("Input_A 1")).toBeVisible();
  await action("Input_A 1").click();
  await expect(time).toHaveText("2001 ps");
  await expect(action("Step Forward")).toBeDisabled();
  await expect(action("Input_A 0")).toBeVisible();
  expect(await pages()).toEqual([0, 2000, 2000, 2001]);
  await action("Reset").click();
  await expect(time).toHaveText("0 s");
  // Drive one playback tick at a time. A busy runner may otherwise advance
  // to the next page between observing 3 ns and clicking Pause.
  const now = new Date();
  await page.clock.install({ time: now });
  await page.clock.pauseAt(new Date(now.getTime() + 60_000));
  await action("Play").click();
  // The page request itself takes 50 ms in this fixture.
  await page.clock.runFor(550);
  await expect(time).toHaveText("2 ns");
  await page.clock.runFor(500);
  await expect(time).toHaveText("3 ns");
  await action("Pause").click();
  await page.clock.runFor(1_000);
  await expect(time).toHaveText("3 ns");
  await page.clock.resume();
  expect(await pages()).toEqual([0, 2000, 2000, 2001, 2000]);
  await action("Step Forward").click();
  await expect(time).toHaveText("4 ns");
  await expect(action("Input_A 1")).toBeVisible();
  expect(await pages()).toEqual([0, 2000, 2000, 2001, 2000, 4000]);
});

test("changing the active sheet ends digital playback and removes its node levels", async ({ page }) =>
{
  const calls = await openLinkedCircuit(page, "tsc");
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.getByText("Digital Step-by-Step", { exact: true }).click();
  const panel = page.getByRole("region", { name: "Digital Step-by-Step" });
  await panel.getByRole("button", { name: "Play" }).click();
  await page.keyboard.press("Control+o");
  await expect.poll(calls).toContain("open_document");
  await expect(panel).toHaveCount(0);
  await expect(page.getByRole("img", { name: /^Sum (high|low)$/ })).toHaveCount(0);
});

test("the timing shortcut loads the native setup and an invalid submission still allows Cancel", async ({ page }) =>
{
  const calls = await openLinkedCircuit(page, "tsc");
  await page.getByRole("link", { name: "analysis.dig", exact: true }).focus();
  await page.keyboard.press("Control+Alt+i");
  const dialog = page.getByRole("dialog", { name: "Digital Timing Analysis", exact: true });
  await expect(dialog.getByLabel("Ideal components")).not.toBeChecked();
  await dialog.getByLabel("End time [s]").fill("0");
  await dialog.getByRole("button", { name: "OK" }).click();
  await expect(dialog.getByRole("alert")).toBeVisible();
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(dialog).toHaveCount(0);
  expect((await calls()).filter((command) => command === "run_digital_timing")).toHaveLength(1);
});

test("Digital Timing Analysis cancels cleanly and publishes the selected run as lanes", async ({ page }) =>
{
  const calls = await openLinkedCircuit(page, "tsc");
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.getByRole("menuitem", { name: /^Digital Timing Analysis/ }).click();
  const dialog = page.getByRole("dialog", { name: "Digital Timing Analysis", exact: true });
  const end = dialog.getByLabel("End time [s]");
  await expect(end).toBeFocused();
  await end.fill("900u");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  expect(await calls()).not.toContain("run_digital_timing");
  await page.getByRole("menuitem", { name: "Analysis", exact: true }).click();
  await page.locator('[data-command-id="RunLastSimulation"]').click();
  await expect(end).toHaveValue("1m");
  await end.fill("0");
  await end.press("Enter");
  await expect(dialog.getByRole("alert")).toContainText("greater than zero");
  await end.fill("800u");
  await dialog.getByLabel("Ideal components").check();
  await end.press("Enter");
  await expect(dialog).toHaveCount(0);
  const waves = page.getByRole("img", { name: "Digital waveforms", exact: true });
  await expect(waves.first()).toBeVisible();
  await expect(waves.first()).toContainText("Sum");
  await expect(waves.first()).toContainText("Carry");
  expect((await calls()).filter((command) => command === "run_digital_timing")).toHaveLength(2);
  expect(await calls()).not.toContain("debug_hdl");
  expect(await calls()).not.toContain("digital_timing");
});

test("native Noise can be cancelled before the Transient link loads its saved setup", async ({ page }) =>
{
  const calls = await openLinkedCircuit(page, "tsc");
  await page.getByRole("link", { name: "analysis.noise", exact: true }).click();
  const noise = page.getByRole("dialog", { name: "Noise Analysis", exact: true });
  await expect(noise).toBeVisible();
  await noise.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(noise).toHaveCount(0);
  expect((await calls()).filter((name) => name.endsWith("_noise_analysis")))
    .toEqual(["open_noise_analysis", "cancel_noise_analysis"]);
  await page.getByRole("link", { name: "analysis.tr", exact: true }).press("Enter");
  const dialog = page.getByRole("dialog", { name: "Transient Analysis", exact: true });
  await expect(dialog.getByLabel("End display [s]")).toHaveValue("20u");
  expect(await calls()).not.toContain("analysis_run");
});

test("the native AC Transfer link runs the dialog and restores the accepted setup", async ({ page }) =>
{
  const calls = await openLinkedCircuit(page, "tsc");
  const link = page.getByRole("link", { name: "analysis.ac.transfer", exact: true });
  const dialog = page.getByRole("dialog", { name: "AC Transfer Characteristic", exact: true });
  await link.click();
  await expect(dialog.getByLabel("Start frequency [Hz]")).toHaveValue("10k");
  await dialog.getByLabel("End frequency [Hz]").fill("50k");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(page.getByText("Gain [dB]", { exact: true })).toBeVisible();
  const invoked = await calls();
  expect(invoked).toContain("analysis_run");
  expect(invoked.slice(invoked.indexOf("analysis_run") + 1)).toContain("snapshot");
  await link.click();
  await expect(dialog.getByLabel("End frequency [Hz]")).toHaveValue("50k");
});
