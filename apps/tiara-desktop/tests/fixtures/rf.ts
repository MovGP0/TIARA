import { expect, type Page } from "@playwright/test";
import { bench } from "./bench";
import { draftSymbols } from "../../src/draftSymbols";
import type { Part } from "../../src/types";
import type { RFSettings, RFSource } from "../../src/instruments/rfTypes";
import type { BenchControl } from "../../src/instruments/benchTypes";

const rf: RFSettings = {
  frequencyHz: 1e6, levelDbm: -10, modulation: "am", modulationEnabled: false, modulationHz: 10000,
  depthPercent: 50, deviationHz: 5000, phaseDegrees: 90, sweep: false, stopHz: 2e6, sweepSeconds: 0.01,
  pulse: { external: false, periodSeconds: 100e-6, widthSeconds: 50e-6, output: false, inverse: false, trigger: "auto", delaySeconds: 10e-9 },
  program: null, analog: { waveform: "sine", external: null },
};

export async function placed(page: Page, handler?: (source: RFSource, control: BenchControl) => void,
  connected = [true, true, false, false])
{
  await page.setViewportSize({ width: 1440, height: 1600 });
  const parts: Part[] = [1, 2].map(id => ({
    id, kind: "RFGenerator", label: "RF" + id, value: "", at: { x: 16 * id, y: 13 },
    rotation: "None", mirrored: false, hidden: false, locked: false,
    pins: draftSymbols.RFGenerator.pins.map(({ name, x, y }) => ({ name, offset: { x, y } })),
  }));
  const devices = new Map<string, RFSource>();
  const { calls, saved } = await bench(page, { rf }, (action, status) =>
  {
    if (action.type === "addRf")
    {
      const instance = String(devices.size + 1);
      const source: RFSource = { settings: action.settings as RFSettings, enabled: false, frequencyHz: rf.frequencyHz,
        pulse: { triggerIn: false, pulseIn: false, gate: false, output: null } };
      devices.set(instance, source);
      status.devices.push({ instance, rf: source,
        channels: action.channels.map(c => ({ number: c.number, kind: c.port.type, frequencyHz: null, units: [] })) });
      return instance;
    }
    if (action.type !== "rf") { throw new Error("Unexpected action " + action.type); }
    const source = devices.get(action.instance)!;
    const pulse = source.pulse!;
    const control = action.control;
    if (typeof control === "object")
    {
      if ("settings" in control)
      {
        const next = control.settings as RFSettings;
        if (next.pulse?.trigger !== source.settings.pulse?.trigger || next.pulse?.external !== source.settings.pulse?.external)
        { pulse.triggerIn = false; pulse.pulseIn = false; }
        source.settings = next;
      }
      else if ("lfOutput" in control) { source.lfEnabled = control.lfOutput; }
      else if ("output" in control) { source.enabled = control.output; }
      else if ("event" in control && typeof control.event === "object") { Object.assign(pulse, control.event); }
    }
    else if (control === "reset") { source.enabled = false; source.lfEnabled = false; }
    const s = source.settings;
    const p = s.pulse!;
    pulse.gate = s.modulationEnabled && s.modulation === "pulse" && (p.external ? pulse.pulseIn :
      p.trigger === "auto" || (p.trigger === "gate" && pulse.triggerIn !== p.inverse));
    pulse.output = p.output && !p.external ? pulse.gate : null;
    const plan = s.sweep ? s.program : null;
    const rows = plan?.sequence.type === "list" ? plan.sequence.rows : null;
    source.point = plan ? 1 : null;
    source.frequencyHz = rows?.[0].frequencyHz ?? s.frequencyHz;
    source.levelDbm = rows?.[0].levelDbm ?? s.levelDbm;
    handler?.(source, control);
    return null;
  }, { parts, selected: [1], instrumentTerminals: { 1: connected, 2: [true, true, false, false] } });
  const open = async (id: number) =>
  {
    if (id !== 1) { await page.locator('[data-part-id="' + id + '"] .part-hit').click(); }
    await page.getByRole("button", { name: "Open RF" + id + " · RF signal generator" }).click();
    const panel = page.getByRole("region", { name: "RF" + id + " · Simulated RF signal generator", exact: true });
    const button = (name: string) => panel.getByRole("button", { name, exact: true });
    const select = (name: string) => panel.getByRole("combobox", { name, exact: true });
    const dial = async (name: string, value: string) =>
    {
      const input = panel.getByRole("textbox", { name, exact: true });
      await input.fill(value);
      await input.press("Enter");
    };
    await expect(button("Reset")).toBeEnabled();
    return { panel, button, select, dial };
  };
  return { calls, saved, devices, open, ...await open(1) };
}
