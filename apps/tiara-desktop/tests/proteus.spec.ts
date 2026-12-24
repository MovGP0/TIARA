import { test, expect, type Page } from "@playwright/test";
import { mockTauri } from "./fixtures/tauri";
import { emptySnapshot } from "../src/types";
import { emptyAnalysis } from "../src/analysis";
import type { Report } from "../src/proteus/Proteus";

async function start(page: Page, missing = false, gates: Report["gates"] = [], logic = false, dc = false, meterLoad?: string, pot = false)
{
  const report: Report = {
    gates, session: "p1", name: "Divider.pdsprj", sheet: "CCT000", version: 814, issues: [], nets: ["", "", "GND"],
    devices: [
      { reference: "BAT1", device: "BATTERY", value: "9V", model: "VS", issue: null,
        pins: [{ name: "-", number: "2", net: 2 }, { name: "+", number: "1", net: 0 }] },
      { reference: "R1", device: "RES", value: "1k", model: "R", issue: null,
        pins: [{ name: "1", number: "1", net: 0 }, { name: "2", number: "2", net: 1 }] },
      { reference: "R2", device: missing ? "CUSTOM" : "RES", value: "2k", model: missing ? null : "R",
        issue: missing ? "No verified native model" : null, pins: [{ name: "1", number: "1", net: 1 }, { name: "2", number: "2", net: 2 }] },
      { reference: "GND", device: "$TERGROUND", value: "", model: "GND", issue: null,
        pins: [{ name: "port", number: "", net: 2 }] },
    ],
  };
  if (meterLoad !== undefined)
  {
    report.version = 830;
    report.devices[1].value = report.devices[2].value = "100M";
    report.devices.splice(3, 0, {
      reference: "", device: "$IDC VOLTMETER", model: "Voltmeter", issue: null, value: "",
      meter: { name: "VM1", shunt: meterLoad ? ["RVM1", meterLoad] : null },
      pins: [{ name: "-", number: "", net: 2 }, { name: "+", number: "", net: 1 }],
    });
  }
  if (gates.length)
  {
    report.name = "Gates.pdsprj";
    report.issues = [];
    report.nets = ["", "", ""];
    const gate = { model: "SN7486", issue: null };
    report.devices = [
      { ...gate, reference: "U1", device: "XOR", value: "XOR", pins: ["D0", "D1", "Q"].map((name, net) => ({ name, net, number: "" })) },
      ...["LOGICSTATE", "LOGICSTATE", "LOGICPROBE"].map((device, net) => ({ ...gate, reference: "", device, value: "", model: net === 2 ? "Logic indicator" : "High/low switch",
        pins: [{ name: net === 2 ? "D0" : "Q0", number: "", net }] })),
    ];
  }
  if (logic)
  {
    report.name = "Indicator.pdsprj";
    report.version = 847;
    report.nets = ["", "GND"];
    const custom = { model: null, issue: "Custom properties or subcircuit require review" };
    report.devices = [
      { ...custom, reference: "", device: "LOGICTOGGLE", value: "", pins: [{ name: "Q0", number: "", net: 0 }] },
      { ...custom, reference: "D1", device: "LED-RED", value: "LED-RED", pins: [{ name: "A", number: "", net: 0 }, { name: "K", number: "", net: 1 }] },
      { reference: "GND", device: "$TERGROUND", value: "", issue: null, model: "GND", pins: [{ name: "port", number: "", net: 1 }] },
    ];
    report.drawing = [
      { device: 1, name: "D1", model: "Logic indicator", high: null, omitted: "VF=2.2V · IMAX=10mA · BV=4V · RS=3 · ROFF=100k · TLITMIN=0.1ms" },
      { device: 0, name: "SW11", model: "High/low switch", high: false, omitted: null },
    ];
  }
  if (dc)
  {
    report.version = 830;
    report.devices.shift();
    report.devices.push({ reference: "M00000004", device: "$DCGEN", value: "0.003", model: null,
      issue: "Choose a DC source type and confirm its connections", pins: [{ name: "port", number: "", net: 0 }] });
    report.dc = [{ device: 3, label: "24V", output: 0, ground: 2, inline: true }];
  }
  if (pot)
  {
    report.version = 830;
    const device = dc ? 0 : 1;
    const nets: [number, number, number] = [2, 1, missing ? 1 : 0];
    const arms: [string, string | null] = ["RV1_12", missing ? null : "RV1_23"];
    report.devices.splice(device, missing ? 1 : 2, {
      reference: "RV1", device: "3059Y-1-103LF", value: "10K", model: null, issue: "Confirm the fixed wiper position",
      pins: [3, 1, 2].map(n => ({ name: String(n), number: "", net: nets[n - 1] })),
    });
    report.wipers = [{ device, state: "5", ohms: 10000, nets, arms }];
    if (report.dc) { report.dc[0].device = report.devices.length - 1; }
  }
  return openReport(page, report);
}

async function openReport(page: Page, report: Report)
{
  await mockTauri(page, ({ report, snapshot, analysis }) =>
  {
    const calls: unknown[] = [];
    let conversions = 0;
    let choices = 0;
    let solves = 0;
    Object.assign(window, { isTauri: true, proteusCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        if (command === "snapshot") { return snapshot; }
        if (command === "analysis_status") { return analysis; }
        if (command === "interactive_status") { return { owner: snapshot.interactiveOwner, epoch: "1", mode: "dc", running: false, busy: false, analysis }; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command.endsWith("_proteus") || command.endsWith("_proteus_model")) { calls.push({ command, args }); }
        if (command === "proteus_transient")
        {
          calls.push({ command, args });
          const timing = args.timing as { stop: number; intervals: number; zeroStorage: boolean };
          const rows = [[0, 0, 0], [1e-4, 0, 0], [2e-4, 5, 2], [5e-4, 5, 3], [1e-3, 0, 1]];
          if (timing.intervals === 4)
          {
            return new Promise(resolve => Object.assign(window, { finishTime: () => resolve(rows) }));
          }
          if (timing.intervals === 5) { throw new Error("Too many pulse edges."); }
          if (timing.intervals === 6) { return [[0, 0, 0], [0, 0, 0]]; }
          if (timing.zeroStorage) { return [[5e-4, 0.001, -1], [1e-3, 0.001, -1]]; }
          return rows;
        }
        if (command === "proteus_ac_sweep")
        {
          calls.push({ command, args });
          const sweep = args.sweep as { start: number; stop: number; points: number };
          if (sweep.points === 4)
          {
            return new Promise((resolve, reject) => Object.assign(window, {
              finishSweep: () => resolve([[10, 7, 0], [20, 7, 0], [30, 7, 0], [1000, 7, 0]]),
              failSweep: () => reject(new Error("Obsolete sweep")),
            }));
          }
          if (sweep.points === 5) { throw new Error("Singular circuit at node 3"); }
          if (sweep.points === 6) { return [[sweep.start, 0, 0]]; }
          return [[sweep.start, 1, 0], [100, 0.5, -0.5], [sweep.stop, 0, 0]];
        }
        if (command === "proteus_operating_point")
        {
          calls.push({ command, args });
          if (report.session === "mixed") { return [9, 4.304947422967453, 0, 0.7367253421937914]; }
          if (report.dc && ++solves === 1)
          {
            return new Promise(resolve => Object.assign(window, { finishBias: () => resolve([9, 3, 0]) }));
          }
          if ((args.models as string[])[0] === "diode-2") { throw new Error("Unsupported diode parameter."); }
          return [9, 0.554770220701, 0];
        }
        if (command === "preview_proteus_model")
        {
          if (report.session === "mixed" && args.group === 0)
          {
            return { token: "npn", file: "Local.lib", line: 7, name: "2N2222", family: "NPN",
              positional: false, differentLibrary: false, terminals: [["C", "C"], ["B", "B"], ["E", "E"]] };
          }
          if (report.session === "mixed" || report.requirements?.[0]?.name === "1N4001")
          {
            return { token: "diode-" + ++choices, file: "Diodes.lib", line: 3, name: "1N4001", family: "D",
              positional: false, differentLibrary: false, terminals: [["A", "A"], ["K", "K"]] };
          }
          if (args.group !== 1) { throw new Error("No public declaration named 2N2222."); }
          if (++choices === 2) { return null; }
          return { token: "choice-" + choices, file: "Local.lib", line: 7, name: "LM358/NS", family: "SUBCKT",
            positional: true, differentLibrary: true, terminals: [["+IP", "1"], ["-IP", "2"], ["V+", "99"], ["V-", "50"], ["OP", "28"]] };
        }
        if (command === "set_proteus_model" && args.token === "choice-4") { throw new Error("Library changed."); }
        if (command === "open_proteus") { return report; }
        if (command === "convert_proteus")
        {
          if (!report.wipers && !report.dc && !report.drawing && ++conversions === 1) { throw new Error("Missing VS symbol"); }
          return { ...snapshot, name: "Noname2.tsc", documentId: "2" };
        }
        return null;
      },
    } });
  }, { report, snapshot: { ...emptySnapshot, interactiveOwner: "active", name: "Working.tsm", modified: true }, analysis: emptyAnalysis });
  await page.goto("/");
  await page.getByRole("menuitem", { name: "File", exact: true }).click();
  await page.locator('[data-command-id="draft-import-proteus"]').click();
  return page.getByRole("dialog", { name: "Import Proteus project" });
}

function calls(page: Page)
{
  return page.evaluate(() => (window as unknown as { proteusCalls: unknown[] }).proteusCalls);
}


test("trace distinct unnamed nets and keep unresolved devices out of TSC", async ({ page }) =>
{
  const dialog = await start(page, true);
  await expect(dialog.getByRole("button", { name: "Open as TSC" })).toBeDisabled();
  await dialog.getByLabel("Unresolved (1)").check();
  await expect(dialog.getByText("No verified native model")).toBeVisible();
  await expect(dialog.getByRole("row")).toHaveCount(2);
  await dialog.getByRole("button", { name: "#2 · Unnamed" }).click();
  await expect(dialog.getByRole("row")).toHaveCount(3);
  await expect(dialog.getByRole("table", { name: "Proteus connections" }).getByText("BAT1")).toHaveCount(0);
  await dialog.getByLabel("Trace net").selectOption("0");
  await expect(dialog.getByRole("table", { name: "Proteus connections" }).getByText("BAT1")).toBeVisible();
  await expect(dialog.getByText("R2")).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect.poll(() => calls(page)).toEqual([
    { command: "open_proteus", args: { owner: "active" } },
    { command: "close_proteus", args: { session: "p1" } },
  ]);
});

test("convert only the inspected session and preserve review after missing symbol errors", async ({ page }) =>
{
  const dialog = await start(page);
  await dialog.getByRole("searchbox").fill("BAT1");
  await dialog.getByRole("searchbox").press("Enter");
  await expect(dialog.getByText("- (2)")).toBeVisible();
  const open = dialog.getByRole("button", { name: "Open as TSC" });
  await open.click();
  await expect(dialog.getByRole("alert")).toContainText("Missing VS symbol");
  await open.click();
  await expect(dialog).toHaveCount(0);
  expect(await calls(page)).toEqual([
    { command: "open_proteus", args: { owner: "active" } },
    ...Array(2).fill({ command: "convert_proteus", args: { session: "p1" } }),
  ]);
});

test("trace computed Q and distinguish a saved probe mismatch", async ({ page }) =>
{
  const dialog = await start(page, false, [
    { device: 0, inputs: [true, false], nets: [0, 1, 2], table: [false, true, true, false], probe: false },
  ]);
  const table = dialog.getByRole("table", { name: "Gate truth tables" });
  await expect(table.getByRole("rowheader")).toHaveText("U1 · XOR");
  await expect(table.getByText("Saved probe differs from Q 1")).toBeVisible();
  await expect(table.locator("td[aria-current]")).toHaveText("1");
  await expect(table.locator("td").nth(6)).toHaveAttribute("aria-current", "true");
  await expect(dialog.getByRole("button", { name: "Open as TSC" })).toBeEnabled();
  await expect(dialog.getByText(/5 V high\/low switches/)).toBeVisible();
  await dialog.getByRole("searchbox").fill("LOGICSTATE");
  const button = table.getByRole("button", { name: "Trace U1 Q net 3" });
  await expect(button).toHaveText("#3 · 1");
  await button.click();
  const connections = dialog.getByRole("table", { name: "Proteus connections" });
  await expect(connections.getByRole("row")).toHaveCount(3);
  await expect(connections.getByText("LOGICPROBE")).toBeVisible();
  await table.getByRole("button", { name: "Trace U1 D0 net 1" }).click();
  await expect(connections.getByText("LOGICSTATE")).toBeVisible();
  await expect(connections.getByText("LOGICPROBE")).toHaveCount(0);
});

test("logic-only copy requires explicit selection and explains LED substitutions", async ({ page }) =>
{
  const dialog = await start(page, false, [], true);
  const open = dialog.getByRole("button", { name: "Open logic copy" });
  await expect(open).toBeDisabled();
  await expect(dialog.getByText("High/low switch · Low")).toBeVisible();
  await expect(dialog.getByText(/Momentary toggles become switches/)).toBeVisible();
  await expect(dialog.getByText("Ground return omitted")).toBeVisible();
  await dialog.getByText("LED parameters excluded from simulation").click();
  await expect(dialog.getByText(/VF=2.2V · IMAX=10mA/)).toBeVisible();
  await dialog.getByRole("searchbox").fill("SW11");
  await expect(dialog.getByText("LOGICTOGGLE")).toBeVisible();
  await dialog.getByRole("button", { name: "#1 · Unnamed" }).click();
  await expect(dialog.getByText("Logic indicator", { exact: true })).toBeVisible();
  const consent = dialog.getByLabel("Create an editable logic-only TSC");
  await consent.check();
  await expect(open).toBeEnabled();
  await consent.uncheck();
  await expect(open).toBeDisabled();
  await consent.check();
  await open.click();
  await expect(dialog).toHaveCount(0);
  expect(await calls(page)).toEqual([
    { command: "open_proteus", args: { owner: "active" } },
    { command: "convert_proteus", args: { session: "p1", logicOnly: true } },
  ]);
});

test("DC assignment keeps the stored level separate from the display label and traces both nets", async ({ page }) =>
{
  const dialog = await start(page, false, [], false, true);
  const review = dialog.getByRole("region", { name: "DC generators" });
  await expect(review.getByText("Label “24V”")).toBeVisible();
  await expect(review.getByText("Value 0.003")).toBeVisible();
  await expect(review.getByText(/Both wire segments/)).toBeVisible();
  const open = dialog.getByRole("button", { name: "Open as TSC" });
  const choice = review.getByRole("combobox", { name: "DC source for M00000004" });
  await expect(choice).toHaveValue("");
  await expect(open).toBeDisabled();
  await review.getByRole("button", { name: "GND #3" }).click();
  await expect(dialog.getByText("R2", { exact: true })).toBeVisible();
  await expect(dialog.getByText("R1", { exact: true })).toHaveCount(0);
  await review.getByRole("button", { name: "Output #1" }).click();
  await expect(dialog.getByText("R1", { exact: true })).toBeVisible();
  await choice.selectOption("voltage");
  const source = dialog.getByRole("row").filter({ hasText: "$DCGEN" });
  await expect(source.getByText("3 mV")).toBeVisible();
  await expect(source.getByText("VS", { exact: true })).toBeVisible();
  await choice.selectOption("");
  await expect(open).toBeDisabled();
  await choice.selectOption("inject");
  await expect(source.getByText("3 mA")).toBeVisible();
  await expect(source.getByText("IS", { exact: true })).toBeVisible();
  await open.click();
  await expect(dialog).toHaveCount(0);
  expect(await calls(page)).toEqual([
    { command: "open_proteus", args: { owner: "active" } },
    { command: "convert_proteus", args: { session: "p1", dcSources: [{ device: 3, drive: "inject" }] } },
  ]);
});

test("assigning a DC source never clears an unrelated model error", async ({ page }) =>
{
  const dialog = await start(page, true, [], false, true);
  await dialog.getByLabel("Unresolved (2)").check();
  await dialog.getByLabel("DC source for M00000004").selectOption("sink");
  await expect(dialog.getByLabel("Unresolved (1)")).not.toBeChecked();
  await expect(dialog.getByText("No verified native model")).toBeVisible();
  await expect(dialog.getByRole("button", { name: "Open as TSC" })).toBeDisabled();
});

for (const [load, expected] of [["100M", "100 MΩ"], ["100m", "100 mΩ"], ["", "No input load"]])
{
  test("DC meter review shows " + expected + " and both contacts", async ({ page }) =>
  {
    const dialog = await start(page, false, [], false, false, load);
    const meter = dialog.getByRole("row").filter({ hasText: "$IDC VOLTMETER" });
    await expect(meter.getByText("VM1", { exact: true })).toBeVisible();
    await expect(meter.getByText(load ? "Parallel load RVM1 · " + expected : expected)).toBeVisible();
    await expect(dialog.getByRole("button", { name: "Open as TSC" })).toBeEnabled();
    await meter.getByRole("button", { name: "#2 · Unnamed" }).click();
    await expect(dialog.getByRole("table", { name: "Proteus connections" }).getByText("BAT1")).toHaveCount(0);
    await meter.getByRole("button", { name: "#3 · GND" }).click();
    await expect(dialog.getByRole("table", { name: "Proteus connections" }).getByText("BAT1")).toBeVisible();
    await dialog.getByRole("searchbox").fill(load ? "rvm1" : "vm1");
    await expect(dialog.getByRole("row")).toHaveCount(2);
    await expect(meter).toBeVisible();
  });
}

test("potentiometer settings require a percentage and only send the reviewed fraction", async ({ page }) =>
{
  const dialog = await start(page, false, [], false, false, "", true);
  const review = dialog.getByRole("region", { name: "Linear potentiometers" });
  const position = review.getByLabel("Wiper percentage for RV1");
  const open = dialog.getByRole("button", { name: "Open as TSC" });
  await expect(position).toHaveValue("");
  await expect(review.getByText("10 kΩ · State 5")).toBeVisible();
  await expect(open).toBeDisabled();
  for (const invalid of ["0", "100", "-1", "25.555", "2e1", "5a"])
  {
    await position.fill(invalid);
    await expect(review.getByRole("alert")).toBeVisible();
    await expect(open).toBeDisabled();
  }
  await position.fill("25");
  await expect(review.getByText("2.5 kΩ", { exact: true })).toBeVisible();
  await expect(review.getByText("7.5 kΩ", { exact: true })).toBeVisible();
  await review.getByRole("button", { name: "Wiper 2 · #2" }).click();
  await expect(dialog.getByRole("table", { name: "Proteus connections" }).getByText("BAT1")).toHaveCount(0);
  await expect(dialog.getByText("VM1", { exact: true })).toBeVisible();
  await position.fill("33,33");
  await expect(review.getByText("3.333 kΩ", { exact: true })).toBeVisible();
  await open.click();
  await expect(dialog).toHaveCount(0);
  expect((await calls(page)).at(-1)).toEqual({ command: "convert_proteus",
    args: { session: "p1", wipers: [{ device: 1, basisPoints: 3333 }] } });
});

test("a bypassed arm is omitted and an unrelated model still blocks conversion", async ({ page }) =>
{
  const dialog = await start(page, true, [], false, false, undefined, true);
  await dialog.getByLabel("Wiper percentage for RV1").fill("99.99");
  await expect(dialog.getByText("2–3 · Bypassed")).toBeVisible();
  await expect(dialog.getByText("No verified native model")).toBeVisible();
  await expect(dialog.getByRole("button", { name: "Open as TSC" })).toBeDisabled();
});

test("DC and potentiometer choices must both be explicit", async ({ page }) =>
{
  const dialog = await start(page, false, [], false, true, "", true);
  const open = dialog.getByRole("button", { name: "Open as TSC" });
  await dialog.getByLabel("DC source for M00000004").selectOption("voltage");
  await expect(open).toBeDisabled();
  await dialog.getByLabel("Wiper percentage for RV1").fill("0.01");
  await open.click();
  expect((await calls(page)).at(-1)).toEqual({ command: "convert_proteus",
    args: { session: "p1", wipers: [{ device: 0, basisPoints: 1 }], dcSources: [{ device: 3, drive: "voltage" }] } });
});

function externalModels(): Report
{
  const pins = ["+IP", "-IP", "OP", "V+", "V-"];
  const issue = "External model required";
  const amps = [
    { reference: "U2:A", numbers: ["3", "2", "1", "8", "4"], nets: [0, 1, 2, 3, 4] },
    { reference: "U2:B", numbers: ["5", "6", "7", "8", "4"], nets: [2, 5, 6, 3, 4] },
  ];
  return {
    session: "p1", name: "Dual amplifier.pdsprj", sheet: "Main", version: 830,
    gates: [], issues: [], nets: ["In", "", "Stage 1", "VCC", "GND", "", "Out"],
    devices: [
      ...amps.map(({ reference, numbers, nets }) => ({
        reference, device: "LM358", value: "LM358", issue, model: null,
        pins: pins.map((name, i) => ({ name, number: numbers[i], net: nets[i] })),
      })),
      { reference: "Q1", device: "2N2222", value: "2N2222", issue, model: null,
        pins: ["B", "C", "E"].map((name, i) => ({ name, number: ["2", "3", "1"][i], net: [6, 3, 4][i] })) },
    ],
    requirements: [
      { source: "proteus", name: "LX_NPN_SSHF", kind: "BIPOLAR", units: [
        { device: 2, primitive: "ANALOGUE,NPN", package: "TO18", declaredOrder: false,
          pins: ["B", "C", "E"].map((role, contact) => ({ role, contact, shared: false })) },
      ] },
      { source: "spice", name: "LM358/NS", library: "NATOA",
        units: amps.map((_, device) => ({
          device, package: "DIL08", primitive: "ANALOG,SUBCKT", declaredOrder: true,
          pins: [0, 1, 3, 4, 2].map(contact => ({ role: pins[contact], contact, shared: contact >= 3 })),
        })) },
    ],
  };
}

test("trace shared supply pins and find unbound devices by library, model or package", async ({ page }) =>
{
  const dialog = await openReport(page, externalModels());
  const panel = dialog.getByRole("region", { name: "External models" });
  await expect(panel.getByText("LM358/NS")).toHaveCount(1);
  await panel.getByText("LM358/NS").click();
  await expect(panel.getByText("SPICE pin order")).toHaveCount(2);
  await expect(panel.getByText("Shared", { exact: true })).toHaveCount(4);
  const buttons = panel.locator(".proteus-model-unit").getByRole("button");
  await expect(buttons.nth(2)).toHaveAccessibleName("U2:A V+ (8) on #4 VCC shared");
  await expect(buttons.nth(4)).toHaveAccessibleName("U2:A OP (1) on #3 Stage 1");
  await buttons.nth(4).click();
  await expect(dialog.getByLabel("Trace net")).toHaveValue("2");
  await expect(buttons.nth(5)).toHaveAttribute("aria-pressed", "true");
  const table = dialog.getByRole("table");
  await expect(table.getByRole("row")).toHaveCount(3);
  await expect(table.getByText("Q1")).toHaveCount(0);
  await panel.getByText("LX_NPN_SSHF").click();
  await expect(panel.getByText("Symbol pins · model order unknown")).toBeVisible();
  await dialog.getByLabel("Trace net").selectOption("");
  for (const [term, count] of [["natoa", 2], ["DIL08", 2], ["V+", 2], ["LX_NPN", 1], ["BIPOLAR", 1]] as const)
  {
    await dialog.getByRole("searchbox").fill(term);
    await expect(table.getByRole("row")).toHaveCount(count + 1);
  }
  await expect(dialog.getByRole("button", { name: "Open as TSC" })).toBeDisabled();
});

test("show unmatched and open model contacts without fabricating a net", async ({ page }) =>
{
  const report = externalModels();
  report.requirements![1].units[0].pins[4].contact = null;
  report.devices[0].pins[0].net = null;
  report.devices[0].issue = "Missing or ambiguous model terminals";
  const dialog = await openReport(page, report);
  const panel = dialog.getByRole("region", { name: "External models" });
  await panel.getByText("LM358/NS").click();
  await expect(panel.getByText("OP · Unresolved")).toBeVisible();
  await expect(panel.getByText("+IP (3) · Unconnected")).toBeVisible();
  await expect(panel.locator(".proteus-model-unit").getByRole("button")).toHaveCount(8);
  await expect(dialog.getByText("Missing or ambiguous model terminals")).toBeVisible();
  await expect(dialog.getByRole("button", { name: "Open as TSC" })).toBeDisabled();
});

test("confirm named SPICE positions for one group without sending file data or enabling conversion", async ({ page }) =>
{
  const dialog = await openReport(page, externalModels());
  const panel = dialog.getByRole("region", { name: "External models" });
  await panel.getByText("LM358/NS", { exact: true }).click();
  const choose = panel.getByRole("button", { name: "Choose SPICE library…" });
  const confirm = panel.getByRole("button", { name: "Confirm model and pin order" });
  await choose.click();
  await expect(panel.getByText(/The project names NATOA/)).toBeVisible();
  await expect(panel.getByText(/Numeric terminals/)).toBeVisible();
  await expect(panel.getByRole("listitem")).toHaveText(["+IP → 1", "-IP → 2", "V+ → 99", "V- → 50", "OP → 28"]);
  await confirm.click();
  await expect(panel.getByText("Selected · Local.lib · line 7 · LM358/NS")).toBeVisible();
  await dialog.getByRole("searchbox").fill("local.lib");
  await expect(dialog.getByRole("row")).toHaveCount(3);
  await expect(dialog.getByText("Local.lib selected · simulation unavailable")).toHaveCount(2);
  await expect(dialog.getByRole("button", { name: "Open as TSC" })).toBeDisabled();
  await expect.poll(() => calls(page)).toEqual([
    { command: "open_proteus", args: { owner: "active" } },
    { command: "preview_proteus_model", args: { session: "p1", group: 1 } },
    { command: "set_proteus_model", args: { session: "p1", group: 1, token: "choice-1", action: "confirm" } },
  ]);
  await choose.click();
  await expect(confirm).toHaveCount(0);
  await choose.click();
  await panel.getByRole("button", { name: "Discard preview" }).click();
  await expect(panel.getByText(/Selected · Local.lib/)).toBeVisible();
  await choose.click();
  await confirm.click();
  await expect(panel.getByRole("alert")).toContainText("Library changed");
  await expect(panel.getByText(/Selected · Local.lib/)).toBeVisible();
  await panel.getByRole("button", { name: "Remove selection" }).click();
  await expect(panel.getByText(/Selected · Local.lib/)).toHaveCount(0);
  await expect(dialog.getByText("No matching devices")).toBeVisible();
});

test("show a missing library model on the affected group", async ({ page }) =>
{
  const dialog = await openReport(page, externalModels());
  const panel = dialog.getByRole("region", { name: "External models" });
  await panel.getByText("LX_NPN_SSHF").click();
  await panel.getByRole("button", { name: "Choose SPICE library…" }).click();
  await expect(panel.getByRole("alert")).toContainText("No public declaration named 2N2222");
  await expect(dialog.getByRole("button", { name: "Open as TSC" })).toBeDisabled();
});

function diodeReport(): Report
{
  return {
    session: "bias", sheet: "Main", name: "Diode.pdsprj", version: 830, gates: [], issues: [], nets: ["Supply", "Output", "GND"],
    devices: [
      { reference: "BAT1", device: "BATTERY", value: "9V", model: "VS", issue: null,
        pins: [{ name: "-", number: "2", net: 2 }, { name: "+", number: "1", net: 0 }] },
      { reference: "R1", device: "RES", value: "1k", model: "R", issue: null,
        pins: [{ name: "1", number: "1", net: 0 }, { name: "2", number: "2", net: 1 }] },
      { reference: "D1", device: "1N4001", value: "1N4001", issue: "External model required", model: null,
        pins: [{ name: "K", number: "K", net: 2 }, { name: "A", number: "A", net: 1 }] },
      { reference: "GND", device: "$TERGROUND", value: "", model: "GND", issue: null,
        pins: [{ name: "port", number: "", net: 2 }] },
    ],
    requirements: [{ source: "spice", library: "Diodes", name: "1N4001", units: [
      { device: 2, package: "DO41", declaredOrder: false, primitive: "ANALOG,DIODE",
        pins: [{ role: "K", contact: 0, shared: false }, { role: "A", contact: 1, shared: false }] },
    ] }],
  };
}

async function diodeControls(page: Page, report: Report)
{
  const dialog = await openReport(page, report);
  const panel = dialog.getByRole("region", { name: "External models" });
  await panel.getByText("1N4001", { exact: true }).click();
  const choose = panel.getByRole("button", { name: "Choose SPICE library…" });
  const confirm = panel.getByRole("button", { name: "Confirm model and pin order" });
  const bias = dialog.getByRole("region", { name: "DC operating point" });
  const run = bias.getByRole("button", { name: "Run DC operating point" });
  await choose.click();
  await expect(run).toBeDisabled();
  await confirm.click();
  return { dialog, panel, choose, confirm, bias, run };
}

test("trace DC voltages with only confirmed diode tokens and clear results on replacement", async ({ page }) =>
{
  const { dialog, choose, confirm, bias, run, panel } = await diodeControls(page, diodeReport());
  await choose.click();
  await run.click();
  await expect(panel.getByText(/1 of 1 confirmed/)).toBeVisible();
  await expect(dialog.getByLabel("Missing TSC model (1)")).toBeVisible();
  const output = bias.getByRole("button", { name: /Output.*554.77 mV/ });
  await expect(output).toBeVisible();
  await expect(bias.getByText("0 V")).toBeVisible();
  expect((await calls(page)).at(-1)).toEqual({ command: "proteus_operating_point",
    args: { session: "bias", models: ["diode-1"], dcSources: [], wipers: [] } });
  await output.click();
  await expect(dialog.getByLabel("Trace net")).toHaveValue("1");
  await expect(dialog.getByRole("row")).toHaveCount(3);
  await expect(dialog.getByRole("button", { name: "Open as TSC" })).toBeDisabled();
  await confirm.click();
  await expect(output).toHaveCount(0);
  await run.click();
  await expect(bias.getByRole("alert")).toContainText("Unsupported diode parameter");
  await choose.click();
  await confirm.click();
  await expect(bias.getByRole("alert")).toHaveCount(0);
  await run.click();
  await expect(output).toBeVisible();
  await panel.getByRole("button", { name: "Remove selection" }).click();
  await expect(output).toHaveCount(0);
  await expect(run).toBeDisabled();
});

test("late DC replies cannot overwrite revised source or wiper settings", async ({ page }) =>
{
  const report = diodeReport();
  report.dc = [{ device: 0, output: 0, ground: 2, label: "", inline: false }];
  report.devices[0] = { reference: "GEN", device: "$DCGEN", value: "9", model: null, issue: "Choose DC type",
    pins: [{ name: "port", net: 0, number: "" }] };
  report.devices[1] = { ...report.devices[1], reference: "RV1", model: null, issue: "Confirm wiper" };
  report.wipers = [{ device: 1, state: "5", ohms: 10000, nets: [0, 1, 2], arms: ["RA", "RB"] }];
  const { dialog, bias, run } = await diodeControls(page, report);
  const source = dialog.getByLabel("DC source for GEN");
  await source.selectOption("voltage");
  await expect(run).toBeDisabled();
  const wiper = dialog.getByLabel("Wiper percentage for RV1");
  await wiper.fill("25");
  await run.click();
  await expect(bias.getByText("Solving…")).toBeVisible();
  await wiper.fill("37.5");
  await run.click();
  await expect(bias.getByText("554.77 mV")).toBeVisible();
  expect((await calls(page)).at(-1)).toEqual({ command: "proteus_operating_point", args: {
    session: "bias", models: ["diode-1"], dcSources: [{ device: 0, drive: "voltage" }], wipers: [{ device: 1, basisPoints: 3750 }],
  } });
  await page.evaluate(() => (window as unknown as { finishBias: () => void }).finishBias());
  await expect(bias.getByText("554.77 mV")).toBeVisible();
  await source.selectOption("sink");
  await expect(bias.getByText("554.77 mV")).toHaveCount(0);
});

test("a confirmed diode cannot enable a partial DC circuit", async ({ page }) =>
{
  const report = diodeReport();
  report.devices[1].model = null;
  report.devices[1].issue = "No verified native model";
  const { run, bias } = await diodeControls(page, report);
  await expect(run).toBeDisabled();
  await expect(bias.getByText(/Resolve the remaining/)).toBeVisible();
});

function mixedReport(): Report
{
  const report = diodeReport();
  report.session = "mixed";
  report.name = "Transistor.pdsprj";
  report.nets = ["Supply", "Collector", "GND", "Base"];
  report.devices[2].pins = [{ name: "A", number: "A", net: 2 }, { name: "K", number: "K", net: 1 }];
  report.requirements![0].units[0].pins = [{ role: "A", contact: 0, shared: false }, { role: "K", contact: 1, shared: false }];
  report.devices.push({ reference: "Q1", device: "2N2222", value: "2N2222", issue: "External model required", model: null,
    pins: [{ name: "B", number: "2", net: 3 }, { name: "E", number: "1", net: 2 }, { name: "C", number: "3", net: 1 }] },
  { reference: "RB", device: "RES", value: "220k", issue: null, model: "R",
    pins: [{ name: "1", number: "1", net: 0 }, { name: "2", number: "2", net: 3 }] });
  report.requirements!.unshift({ name: "LX_NPN_SSHF", source: "proteus", kind: "BIPOLAR",
    units: [{ device: 4, primitive: "ANALOGUE,NPN", package: "TO18", declaredOrder: false,
      pins: ["B", "E", "C"].map((role, contact) => ({ role, contact, shared: false })) }] });
  return report;
}

test("mixed NPN and diode bias uses inspection order even when confirmed in reverse", async ({ page }) =>
{
  const dialog = await openReport(page, mixedReport());
  const panel = dialog.getByRole("region", { name: "External models" });
  const bias = dialog.getByRole("region", { name: "DC operating point" });
  const run = bias.getByRole("button", { name: "Run DC operating point" });
  for (const name of ["1N4001", "LX_NPN_SSHF"])
  {
    const group = panel.getByText(name, { exact: true });
    await group.click();
    await panel.getByRole("button", { name: "Choose SPICE library…" }).click();
    await expect(run).toBeDisabled();
    await expect(panel.getByRole("listitem")).toHaveText(name === "1N4001" ? ["A", "K"] : ["C", "B", "E"]);
    await expect(panel.getByText(/substrate to ground/)).toHaveCount(name === "1N4001" ? 0 : 1);
    await panel.getByRole("button", { name: "Confirm model and pin order" }).click();
    await group.click();
  }
  await run.click();
  await expect(bias.getByText("736.725 mV")).toBeVisible();
  expect((await calls(page)).at(-1)).toEqual({ command: "proteus_operating_point",
    args: { session: "mixed", models: ["npn", "diode-1"], dcSources: [], wipers: [] } });
  await bias.getByRole("button", { name: /Collector.*4.30495 V/ }).click();
  await expect(dialog.getByRole("row")).toHaveCount(4);
  await expect(dialog.getByLabel("Trace net")).toHaveValue("1");
  await expect(dialog.getByRole("button", { name: "Open as TSC" })).toBeDisabled();
});

test("AC sweeps trace unnamed nets and expose complex response without model cards", async ({ page }) =>
{
  const dialog = await start(page);
  await dialog.getByText("AC sweep", { exact: true }).click();
  const run = dialog.getByRole("button", { name: "Run AC sweep" });
  await expect(dialog.getByLabel("AC source")).toHaveValue("0");
  await expect(dialog.getByLabel("Output net")).toHaveValue("1");
  await expect(dialog.getByLabel("Output net").locator("option")).toHaveCount(2);
  await dialog.getByLabel("Stop frequency").fill("1 kHz");
  await dialog.getByLabel("Points", { exact: true }).fill("3");
  await run.click();
  const readout = dialog.getByLabel("AC reading");
  await expect(readout).toContainText("1 V/V");
  expect((await calls(page)).at(-1)).toEqual({ command: "proteus_ac_sweep",
    args: { session: "p1", models: [], dcSources: [], wipers: [],
      sweep: { source: 0, output: 1, start: 10, stop: 1000, points: 3, logarithmic: true } } });
  await dialog.getByLabel("Frequency cursor").press("ArrowRight");
  await expect(readout).toContainText("-45°");
  await expect(readout).toContainText("-3.0103 dB");
  await dialog.getByText("Samples (3)").click();
  await dialog.getByRole("button", { name: "1 kHz", exact: true }).click();
  await expect(readout).toContainText("−∞ dB");
  await expect(readout).toContainText("—");
  await dialog.getByRole("button", { name: "Trace net #2" }).click();
  await expect(dialog.getByLabel("Trace net", { exact: true })).toHaveValue("1");
  await dialog.getByLabel("Spacing").selectOption("linear");
  await expect(readout).toHaveCount(0);
  await dialog.getByLabel("Stop frequency").fill("10");
  await expect(run).toBeDisabled();
  await dialog.getByLabel("Stop frequency").fill("190");
  await dialog.getByLabel("Points", { exact: true }).fill("1002");
  await expect(run).toBeDisabled();
  await dialog.getByLabel("Points", { exact: true }).fill("5");
  await run.click();
  await expect(dialog.getByRole("alert")).toContainText("Singular circuit");
  await dialog.getByLabel("Points", { exact: true }).fill("6");
  await run.click();
  await expect(dialog.getByRole("alert")).toContainText("invalid AC samples");
  await dialog.getByLabel("Points", { exact: true }).fill("3");
  await run.click();
  await expect(readout).toBeVisible();
  expect((await calls(page)).at(-1)).toMatchObject({ args: { sweep: { logarithmic: false } } });
  await dialog.getByLabel("Output net").selectOption("0");
  await expect(readout).toHaveCount(0);
});

test("replaced bindings and edited AC settings discard late results and errors", async ({ page }) =>
{
  const report = diodeReport();
  report.dc = [{ device: 0, output: 0, ground: 2, label: "", inline: false }];
  report.devices[0] = { reference: "GEN", device: "$DCGEN", value: "0.001", model: null, issue: "Choose DC type",
    pins: [{ name: "port", net: 0, number: "" }] };
  const { dialog, choose, confirm } = await diodeControls(page, report);
  await dialog.getByText("AC sweep", { exact: true }).click();
  const run = dialog.getByRole("button", { name: "Run AC sweep" });
  const points = dialog.getByLabel("Points", { exact: true });
  const reading = dialog.getByLabel("AC reading");
  await expect(run).toBeDisabled();
  const source = dialog.getByLabel("DC source for GEN");
  await source.selectOption("voltage");
  await dialog.getByLabel("Stop frequency").fill("1k");
  await points.fill("4");
  await run.click();
  await expect(dialog.getByText("Sweeping…")).toBeVisible();
  await dialog.getByLabel("Start frequency").fill("12");
  await dialog.getByLabel("Start frequency").fill("10 Hz");
  await page.evaluate(() => (window as unknown as { finishSweep: () => void }).finishSweep());
  await expect(reading).toHaveCount(0);
  await run.click();
  await source.selectOption("inject");
  await points.fill("3");
  await run.click();
  await expect(reading).toContainText("1 Ω");
  await page.evaluate(() => (window as unknown as { failSweep: () => void }).failSweep());
  await expect(dialog.getByRole("alert")).toHaveCount(0);
  await expect(reading).toContainText("0 dBΩ");
  expect((await calls(page)).at(-1)).toMatchObject({ command: "proteus_ac_sweep",
    args: { models: ["diode-1"], dcSources: [{ device: 0, drive: "inject" }] } });
  await choose.click();
  await expect(reading).toBeVisible();
  await confirm.click();
  await expect(reading).toHaveCount(0);
  await run.click();
  await expect(reading).toBeVisible();
  await page.setViewportSize({ width: 540, height: 720 });
  await expect.poll(() => dialog.locator(".proteus-ac").evaluate(e => e.scrollWidth - e.clientWidth)).toBeLessThan(2);
});


test("transient pulse settings, off-grid cursor, net tracing and stale replies", async ({ page }) =>
{
  const dialog = await start(page);
  await dialog.getByText("Transient analysis", { exact: true }).click();
  const panel = dialog.locator(".proteus-transient");
  const run = panel.getByRole("button", { name: "Run transient" });
  const result = panel.getByLabel("Transient reading");
  const count = panel.getByLabel("Intervals");
  const edit = (name: string, value: string) => panel.getByLabel(name, { exact: true }).fill(value);
  await edit("Duration", "1 ms");
  await edit("Delay", "100 us");
  await edit("Rise", "0 s");
  await expect(run).toBeDisabled();
  await edit("Rise", "100 µs");
  await edit("Period", "10 ns");
  await expect(run).toBeDisabled();
  await edit("Period", "1 ms");
  await edit("High", "5 A");
  await expect(run).toBeDisabled();
  await edit("High", "5 V");
  await count.fill("4");
  await run.click();
  await expect(panel.getByText("Simulating…")).toBeVisible();
  await edit("High", "3 V");
  await edit("High", "5 V");
  await page.evaluate(() => (window as unknown as { finishTime: () => void }).finishTime());
  await expect(result).toHaveCount(0);
  await count.fill("2");
  await run.click();
  await expect(result).toContainText("0 s");
  expect((await calls(page)).at(-1)).toEqual({ command: "proteus_transient",
    args: { session: "p1", models: [], dcSources: [], wipers: [],
      timing: { source: 0, output: 1, stop: 0.001, intervals: 2, method: "trapezoidal", zeroStorage: false,
        waveform: { kind: "pulse", low: 0, high: 5, delay: 1e-4, rise: 1e-4, fall: 5e-5, width: 4e-4, period: 0.001 } } } });
  const cursor = panel.getByLabel("Time cursor");
  await cursor.press("ArrowRight");
  await expect(result).toContainText("100 µs");
  await expect(cursor).toHaveValue("0.1");
  const chart = panel.getByRole("img");
  const x = await chart.evaluate(node => 78 + (node.clientWidth - 146) * 0.205);
  await chart.click({ position: { x, y: 80 } });
  await expect(result).toContainText("200 µs");
  await expect(result).toContainText("Output 2 V");
  await panel.getByText("Samples (5)").click();
  await panel.getByRole("button", { name: "1 ms", exact: true }).click();
  await expect(result).toContainText("Output 1 V");
  await panel.getByRole("button", { name: "Trace net #2" }).click();
  await expect(dialog.getByLabel("Trace net", { exact: true })).toHaveValue("1");
  await count.fill("5");
  await expect(result).toHaveCount(0);
  await run.click();
  await expect(panel.getByRole("alert")).toContainText("Too many pulse edges");
  await count.fill("6");
  await run.click();
  await expect(panel.getByRole("alert")).toContainText("invalid transient samples");
  await panel.getByLabel("Waveform").selectOption("sine");
  await edit("Frequency", "2 kHz");
  await expect(run).toBeDisabled();
  await count.fill("8");
  await expect(run).toBeEnabled();
});

test("transient follows confirmed current direction, model replacement and zero storage", async ({ page }) =>
{
  const report = diodeReport();
  report.dc = [{ device: 0, output: 0, ground: 2, label: "", inline: false }];
  report.devices[0] = { reference: "GEN", device: "$DCGEN", value: "0.001", model: null, issue: "Choose DC type",
    pins: [{ name: "port", net: 0, number: "" }] };
  const { dialog, choose, confirm } = await diodeControls(page, report);
  await dialog.getByText("Transient analysis", { exact: true }).click();
  const panel = dialog.locator(".proteus-transient");
  const run = panel.getByRole("button", { name: "Run transient" });
  await expect(run).toBeDisabled();
  await dialog.getByLabel("DC source for GEN").selectOption("inject");
  await panel.getByLabel("Waveform (A)").selectOption("constant");
  await panel.getByLabel("Initial state").selectOption("zero");
  await panel.getByLabel("Integration").selectOption("backwardEuler");
  await panel.getByLabel("Duration").fill("1 ms");
  await panel.getByLabel("Intervals").fill("2");
  await run.click();
  const reading = panel.getByLabel("Transient reading");
  await expect(reading).toContainText("500 µs");
  await expect(reading).toContainText("Source 1 mA");
  expect((await calls(page)).at(-1)).toMatchObject({ command: "proteus_transient",
    args: { models: ["diode-1"], dcSources: [{ device: 0, drive: "inject" }],
      timing: { method: "backwardEuler", zeroStorage: true, waveform: { kind: "constant", value: 0.001 } } } });
  await choose.click();
  await expect(reading).toBeVisible();
  await confirm.click();
  await expect(reading).toHaveCount(0);
  await run.click();
  await expect(reading).toBeVisible();
  await page.setViewportSize({ width: 540, height: 720 });
  await expect.poll(() => panel.evaluate(e => e.scrollWidth - e.clientWidth)).toBeLessThan(2);
  await panel.getByLabel("Time cursor").press("End");
  await expect(reading).toContainText("1 ms");
  await panel.getByLabel("Measure net").selectOption("0");
  await expect(reading).toHaveCount(0);
});
