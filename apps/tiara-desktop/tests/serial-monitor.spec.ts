import { expect, test, type Page } from "@playwright/test";
import { emptySnapshot } from "../src/types";
import type { Action, MonitorInfo, Reply } from "../src/serial-monitor/types";
import { mockTauri } from "./fixtures/tauri";

interface Args { owner?: string; session?: string; action?: Action; id?: string }
interface Fixture {
  calls: { name: string; args: Args }[];
  queue: string;
  hold: boolean;
  release?: () => void;
  drop: boolean;
  conflict: boolean;
}

const serial = (page: Page) => page.getByRole("dialog", { name: "Serial monitor", exact: true });

async function open(page: Page)
{
  await page.getByRole("menuitem", { name: "Tools", exact: true }).click();
  await page.locator('[data-command-id="mnUARTTerminalWindow"]').click();
  await expect(serial(page)).toBeVisible();
}

async function setup(page: Page, options: Partial<MonitorInfo> = {})
{
  const info: MonitorInfo = {
    session: "m1", issue: null, inputs: [{ net: 8, name: "SW1" }],
    outputs: [{ net: 9, name: "Q1" }, { net: 8, name: "SW1" }],
    sequence: { enabled: false, text: '1m, "START"' }, ...options,
  };
  await mockTauri(page, ({ empty, info }) => {
    const sheet = { ...empty, interactiveOwner: "owner", documentId: "draft", documents: [
      { id: "draft", name: "Circuit", modified: false }, { id: "other", name: "Other", modified: false },
    ] };
    const fixture: Fixture = { calls: [], queue: "", hold: false, drop: false, conflict: false };
    let active = false;
    let connected = false;
    Object.assign(window, { isTauri: true, serialFixture: fixture, __TAURI_INTERNALS__: {
      invoke: async (name: string, args: Args) => {
        if (name.includes("serial")) { fixture.calls.push({ name, args }); }
        switch (name) {
          case "analysis_status": return { sources: [], result: null, canRepeat: false };
          case "activate_document":
            sheet.documentId = String(args.id);
            sheet.interactiveOwner = args.id + ":[]";
            return structuredClone(sheet);
          case "library_snapshot": return { installed: false, totalModels: 0, categories: [], groups: [] };
          case "open_serial_monitor": return info;
          case "close_serial_monitor": connected = false; return;
          case "load_serial_sequence": return '0m, "PING\\r"\n10m, 0x41, 0x0d';
          case "serial_monitor_action": {
            if (args.session !== info.session) { throw new Error("Wrong serial session"); }
            if (active) { fixture.conflict = true; }
            active = true;
            const action = args.action!;
            try {
              const reply: Reply = { connected, received: "", issue: null };
              switch (action.type) {
                case "connect": connected = true; break;
                case "disconnect": connected = false; break;
                case "poll":
                  if (fixture.hold) {
                    fixture.hold = false;
                    await new Promise<void>(resolve => { fixture.release = resolve; });
                  }
                  if (fixture.drop) {
                    fixture.drop = false;
                    connected = false;
                    reply.issue = "RX framing error";
                  }
                  reply.received = fixture.queue;
                  fixture.queue = "";
                  break;
                case "advance": fixture.queue = "READY"; break;
                case "send":
                  if (action.text.includes("⚠")) { throw new Error("Cannot encode as Windows-1252"); }
                  break;
                case "sequence":
                  if (action.sequence.text === "bad") { throw new Error("Invalid time at line 1"); }
                  break;
              }
              return { ...reply, connected };
            } finally { active = false; }
          }
          default: return structuredClone(sheet);
        }
      },
    } });
  }, { empty: emptySnapshot, info });
  await page.goto("http://127.0.0.1:1422/");
  await open(page);
  return serial(page);
}

function fixture(page: Page, change: Partial<Fixture> = {})
{
  return page.evaluate(change => {
    const state = (window as unknown as { serialFixture: Fixture }).serialFixture;
    Object.assign(state, change);
    return {
      calls: state.calls.filter(call => call.args.action?.type !== "poll"),
      actions: state.calls.map(call => call.args.action).filter(action => action && action.type !== "poll"),
      waiting: !!state.release, conflict: state.conflict,
    };
  }, change);
}

test("one modeless monitor drives a selected channel and sends exact payloads without echo", async ({ page }) => {
  const panel = await setup(page);
  await expect(panel).toHaveAttribute("aria-modal", "false");
  await open(page);
  expect((await fixture(page)).calls).toEqual([{ name: "open_serial_monitor", args: { owner: "owner" } }]);
  const input = panel.getByLabel("Send now");
  const receive = panel.getByLabel("Received data");
  const send = panel.getByRole("button", { name: "Send", exact: true });
  await input.fill("A");
  await input.press("Enter");
  await expect(input).toHaveValue("A");
  await expect(send).toBeDisabled();
  await panel.getByLabel("Baud").fill("9600");
  await panel.getByLabel("Data bits").selectOption("7");
  await panel.getByLabel("Parity").selectOption("even");
  await panel.getByLabel("Stop bits").selectOption("2");
  await panel.getByText("Connect", { exact: true }).click();
  await expect(panel.getByLabel("Baud")).toBeDisabled();
  await input.press("Enter");
  await expect(input).toHaveValue("");
  await expect(receive).toHaveValue("");
  await panel.getByLabel("Add LF").check();
  await send.click();
  await panel.getByLabel("Add CR").uncheck();
  await input.fill("B");
  await send.click();
  await expect(input).toHaveValue("");
  await fixture(page, { queue: "OK\r\n" });
  await expect(receive).toHaveValue("OK\n");
  await input.fill("unsent");
  await panel.getByText("Clear received").click();
  await expect(receive).toHaveValue("");
  await expect(input).toHaveValue("unsent");
  await panel.getByText("Disconnect", { exact: true }).click();
  await expect(send).toBeDisabled();
  expect((await fixture(page)).actions).toEqual([
    { type: "connect", config: { tx: 8, rx: 9, baud: 9600, dataBits: 7, parity: "even", stopBits: 2 } },
    { type: "send", text: "A", cr: true, lf: false },
    { type: "send", text: "", cr: true, lf: true },
    { type: "send", text: "B", cr: false, lf: true },
    { type: "disconnect" },
  ]);
  await input.press("Escape");
  await expect(panel).toHaveCount(0);
  await expect.poll(async () => (await fixture(page)).calls.at(-1)).toEqual({ name: "close_serial_monitor", args: { session: "m1" } });
});

test("polling and manual sends are serialized, and disconnects preserve drafts for retry", async ({ page }) => {
  const panel = await setup(page);
  const connect = panel.getByRole("button", { name: "Connect", exact: true });
  const input = panel.getByLabel("Send now");
  await fixture(page, { hold: true });
  await connect.click();
  await expect.poll(async () => (await fixture(page)).waiting).toBe(true);
  await input.fill("retry");
  await input.press("Enter");
  await expect(panel.getByText("Send", { exact: true })).toBeDisabled();
  await page.evaluate(() => {
    const state = (window as unknown as { serialFixture: Fixture }).serialFixture;
    state.drop = true;
    state.release!();
  });
  await expect(panel.getByRole("alert")).toContainText("RX framing error");
  await expect(input).toHaveValue("retry");
  expect((await fixture(page)).conflict).toBe(false);
  expect((await fixture(page)).actions).toHaveLength(1);
  await connect.click();
  await input.press("Enter");
  await expect(input).toHaveValue("");
  await input.fill("⚠");
  await input.press("Enter");
  await expect(panel.getByRole("alert")).toContainText("Windows-1252");
  await expect(input).toHaveValue("⚠");
  await expect(panel.getByText("Disconnect", { exact: true })).toBeEnabled();
});

test("timed transmission is staged, validated and committed only on OK", async ({ page }) => {
  const panel = await setup(page);
  const set = panel.getByRole("button", { name: "Set…" });
  await set.click();
  const dialog = page.getByRole("dialog", { name: "Timed sequence", exact: true });
  const text = dialog.getByRole("textbox", { name: "Sequence", exact: true });
  await expect(text).toHaveValue('1m, "START"');
  await dialog.getByLabel("Enable").check();
  await dialog.getByText("Load…").click();
  await expect(text).toHaveValue(/PING/);
  await dialog.getByText("Clear", { exact: true }).click();
  await expect(text).toHaveValue("");
  await expect(dialog.getByLabel("Enable")).toBeChecked();
  await dialog.getByText("Cancel").click();
  expect((await fixture(page)).actions).toHaveLength(0);
  await set.click();
  await expect(text).toHaveValue('1m, "START"');
  await expect(dialog.getByLabel("Enable")).not.toBeChecked();
  await text.fill("bad");
  await dialog.getByText("OK", { exact: true }).click();
  await expect(dialog.getByRole("alert")).toContainText("Invalid time at line 1");
  await expect(text).toHaveValue("bad");
  await text.fill("2m, 0x41");
  await dialog.getByLabel("Enable").check();
  await dialog.getByText("OK", { exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect((await fixture(page)).actions.at(-1)).toEqual({ type: "sequence", sequence: { enabled: true, text: "2m, 0x41" } });
  await set.click();
  await expect(text).toHaveValue("2m, 0x41");
  await expect(dialog.getByLabel("Enable")).toBeChecked();
});

test("listen-only advances simulation without TX and fits narrow windows", async ({ page }) => {
  const panel = await setup(page, { inputs: [] });
  await page.setViewportSize({ width: 424, height: 610 });
  await expect(panel.getByLabel("TX · Drive input")).toHaveValue("0");
  await expect(panel.getByText("Set…")).toBeDisabled();
  await panel.getByRole("button", { name: "Connect", exact: true }).click();
  await expect(panel.getByText("Send", { exact: true })).toBeDisabled();
  await panel.getByText("Receive", { exact: true }).click();
  await expect(panel.getByLabel("Received data")).toHaveValue("READY");
  expect((await fixture(page)).actions).toEqual([
    { type: "connect", config: { tx: 0, rx: 9, baud: 115200, dataBits: 8, parity: "none", stopBits: 1 } },
    { type: "advance" },
  ]);
  expect(await panel.evaluate(el => el.scrollWidth <= el.clientWidth && el.getBoundingClientRect().right <= innerWidth)).toBe(true);
});

test("unsupported circuit reports the solver diagnostic without attempting a connection", async ({ page }) => {
  const panel = await setup(page, { inputs: [], outputs: [], issue: "No digital output in this schematic" });
  await expect(panel.getByRole("alert")).toContainText("No digital output");
  await expect(panel.getByText("Connect", { exact: true })).toBeDisabled();
  await panel.getByLabel("Close Serial monitor").click();
  await expect(panel).toHaveCount(0);
  expect((await fixture(page)).actions).toHaveLength(0);
});

test("switching sheets releases the configured loopback session", async ({ page }) => {
  const panel = await setup(page);
  await panel.getByLabel("RX · Read output").selectOption("8");
  await panel.getByText("Connect", { exact: true }).click();
  await expect(panel.getByRole("status")).toHaveText("Connected");
  expect((await fixture(page)).actions[0]).toMatchObject({ type: "connect", config: { tx: 8, rx: 8 } });
  await page.getByRole("tab", { name: "Other", exact: true }).click();
  await expect(panel).toHaveCount(0);
  await expect.poll(async () => (await fixture(page)).calls.at(-1)).toEqual({ name: "close_serial_monitor", args: { session: "m1" } });
});
