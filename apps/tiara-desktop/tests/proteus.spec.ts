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
    Object.assign(window, { isTauri: true, proteusCalls: calls, __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Record<string, unknown> = {}) =>
      {
        if (command === "snapshot") { return snapshot; }
        if (command === "analysis_status") { return analysis; }
        if (command === "interactive_status") { return { owner: snapshot.interactiveOwner, epoch: "1", mode: "dc", running: false, busy: false, analysis }; }
        if (command === "library_snapshot") { return { installed: false, totalModels: 0, categories: [], groups: [] }; }
        if (command.endsWith("_proteus") || command.endsWith("_proteus_model")) { calls.push({ command, args }); }
        if (command === "preview_proteus_model")
        {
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
  await expect(dialog.getByText("BAT1")).toHaveCount(0);
  await dialog.getByLabel("Trace net").selectOption("0");
  await expect(dialog.getByText("BAT1")).toBeVisible();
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
    await expect(dialog.getByText("BAT1")).toHaveCount(0);
    await meter.getByRole("button", { name: "#3 · GND" }).click();
    await expect(dialog.getByText("BAT1")).toBeVisible();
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
  await expect(dialog.getByText("BAT1")).toHaveCount(0);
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
