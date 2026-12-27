import { maxPs as dcLimit, tickPs, toTick, type Tick } from "./powerClock";
import type { QuickControl, StatisticsControl } from "./types";
import type { Action, Channel, Device, Frame, InstrumentPort, Mode, Settings, Status, Target, View } from "./types";

import type { LcrControl, LcrPanel } from "./lcrTypes";
import type { Scope, ScopeControl } from "./scopeTypes";
import { scopeInputs } from "./scopeTypes";
import { defaultCounter, editGenerator, editSyncOutput, type Generator, type GeneratorKey } from "./generatorTypes";
import { restoreOutput, type Power, type PowerControl } from "./powerTypes";
import { addCommand, needsAcquisition, running, type BenchControl, type Snapshot } from "./benchTypes";

type KeyAction =
  | { bench: BenchControl; resolve: (value: Snapshot) => void }
  | { power: PowerControl; resolve: (value: Power) => void }
  | { generator: GeneratorKey; resolve: (value: Generator) => void }
  | { scope: ScopeControl; resolve: (value: Scope) => void }
  | { control: LcrControl; resolve: (value: LcrPanel) => void }
  | { arm: boolean; resolve: () => void }
  | { statistics: StatisticsControl; resolve: () => void }
  | { quickStatistics: QuickControl; resolve: () => void }
  | { hold: boolean; resolve: () => void };
type KeyPress = KeyAction & { key: symbol; panel: Panel; channel: number; reject: (error: unknown) => void };

function signature(channels: Channel[], settings: Settings)
{
  return JSON.stringify([channels, settings.stepPs, settings.frames, settings.meter?.initial]);
}

type Panel = {
  rejected?: boolean;
  settings: Settings;
  publish: (view: View) => void;
  scope?: Pick<Scope, "settings" | "mode">;
  generator?: Pick<Generator, "settings" | "enabled">;
  power?: Pick<Power, "settings" | "enabled" | "timers" | "delayers" | "short">;
  bench?: { settings: Snapshot["settings"]; running: boolean; lfEnabled?: boolean };
};
type Bound = { instance: string; channels: string };

function connectedPanel(settings: Settings)
{
  return !settings.paused && !!(settings.channels.length || settings.scope || settings.generator || settings.meter || settings.power || settings.bench);
}

function quickMeter(settings: Settings)
{
  return settings.channels.some(({ port }) => port.type === "schematicVoltmeter" || port.type === "schematicAmmeter");
}

function sameMode(a: Mode | null, b: Mode): boolean
{
  return a?.type === b.type && (a.type !== "digital" ||
    (b.type === "digital" && a.endSeconds === b.endSeconds && a.ideal === b.ideal));
}

function target(status: Status): Target
{
  if (!status.session || !status.ready) { throw new Error("Instrument session is unavailable."); }
  return { session: status.session, revision: status.revision };
}

function ticks(status: Status, settings: Settings[]): Tick[]
{
  const step = Math.min(...settings.map(item => item.stepPs));
  const channels = status.devices.reduce((count, item) => count + item.channels.length, 0);
  const frames = Math.min(status.maxFrames, Math.floor(status.maxReadings / channels),
    Math.max(...settings.map(item => item.frames)));
  if (!Number.isSafeInteger(step) || step < 1 || !Number.isSafeInteger(frames) || frames < 1)
  {
    throw new Error("Choose a positive whole number of samples and picoseconds.");
  }
  const end = status.mode?.type === "dc" ? dcLimit :
    BigInt(status.mode?.type === "digital" ? Math.round(status.mode.endSeconds * 1e12) : Number.MAX_SAFE_INTEGER);
  const result: Tick[] = [];
  let previous = status.lastPs === null ? null : tickPs(status.lastPs);
  while (result.length < frames && (previous === null || previous < end))
  {
    const next: bigint = previous === null ? 0n : previous + BigInt(step);
    previous = next > end ? end : next;
    result.push(toTick(previous));
  }
  return result;
}

/** One circuit clock. Serialize configuration changes, while allowing them to
 * cancel a long read immediately. A late read cannot publish into new bindings. */
export class InstrumentStream
{
  private readonly keys: KeyPress[] = [];
  private readonly panels = new Map<symbol, Panel>();
  private readonly bound = new Map<symbol, Bound>();
  private readonly owner: string;
  private readonly port: InstrumentPort;
  private readonly released: () => void;
  private status: Status | null = null;
  private generation = 0;
  private configuring = false;
  private clockPaused = false;
  private powerRead?: ReturnType<InstrumentPort>;
  private checkRevision = false;
  private nextSampler = 0;
  private timer: ReturnType<typeof setTimeout> | undefined;

  constructor(owner: string, port: InstrumentPort, released: () => void)
  {
    this.owner = owner;
    this.port = port;
    this.released = released;
  }

  set(key: symbol, settings: Settings, publish: Panel["publish"])
  {
    const previous = this.panels.get(key);
    const binding = settings.scope ?? settings.generator ?? settings.meter ?? settings.power ?? settings.bench;
    if (binding && previous &&
        binding.circuit !== (previous.settings.scope ?? previous.settings.generator ?? previous.settings.meter ?? previous.settings.power ?? previous.settings.bench)?.circuit)
    {
      this.checkRevision = true;
    }
    this.panels.set(key, { ...previous, settings, publish });
    publish({ state: settings.paused ? "paused" : connectedPanel(settings) ? "connecting" : "disconnected" });
    this.changed();
  }

  remove(key: symbol)
  {
    if (this.panels.delete(key)) { this.changed(); }
  }

  press(key: symbol, channel: number, control: LcrControl): Promise<LcrPanel>
  {
    return new Promise((resolve, reject) => this.enqueue(key, channel, { control, resolve }, reject));
  }

  triggerMeter(key: symbol, arm: boolean): Promise<void>
  {
    return new Promise((resolve, reject) => this.enqueue(key, 1, { arm, resolve }, reject));
  }

  statistics(key: symbol, statistics: StatisticsControl): Promise<void>
  {
    return new Promise((resolve, reject) => this.enqueue(key, 1, { statistics, resolve }, reject));
  }

  quickStatistics(key: symbol, channel: number, quickStatistics: QuickControl): Promise<void>
  {
    return new Promise((resolve, reject) => this.enqueue(key, channel, { quickStatistics, resolve }, reject));
  }

  hold(key: symbol, channel: number, hold: boolean): Promise<void>
  {
    return new Promise((resolve, reject) => this.enqueue(key, channel, { hold, resolve }, reject));
  }

  scope(key: symbol, scope: ScopeControl): Promise<Scope>
  {
    return new Promise((resolve, reject) => this.enqueue(key, 0, { scope, resolve }, reject));
  }

  generator(key: symbol, generator: GeneratorKey): Promise<Generator>
  {
    return new Promise((resolve, reject) => this.enqueue(key, 0, { generator, resolve }, reject));
  }

  power(key: symbol, power: PowerControl): Promise<Power>
  {
    return new Promise((resolve, reject) => this.enqueue(key, 0, { power, resolve }, reject));
  }

  bench(key: symbol, bench: BenchControl): Promise<Snapshot>
  {
    return new Promise((resolve, reject) => this.enqueue(key, 0, { bench, resolve }, reject));
  }

  private enqueue(key: symbol, channel: number, action: KeyAction, reject: KeyPress["reject"])
  {
    const panel = this.panels.get(key);
    if (!panel || !this.bound.has(key)) { reject(new Error("Meter disconnected.")); return; }
    this.keys.push({ key, panel, channel, ...action, reject });
    this.changed();
  }

  private async applyKey(press: KeyPress)
  {
    const { key, panel, channel, reject } = press;
    const bound = this.bound.get(key);
    try
    {
      if (!this.status || !bound || panel !== this.panels.get(key)) { throw new Error("Meter disconnected."); }
      const { instance } = bound;
      if ("arm" in press)
      {
        const { status } = await this.command({ type: "meterTrigger", target: target(this.status), instance, arm: press.arm });
        if (status.devices.find(item => item.instance === instance)?.meter?.schedule?.armed !== press.arm ||
          panel !== this.panels.get(key)) { throw new Error("Cannot change this meter trigger."); }
        press.resolve();
        return;
      }
      if ("quickStatistics" in press)
      {
        const { status } = await this.command({ type: "quickStatistics", target: target(this.status), instance, channel,
          control: press.quickStatistics });
        const sample = status.devices.find(item => item.instance === instance)?.quick?.find(item => item.channel === channel);
        if (!sample || (sample.type !== "voltmeter" && sample.type !== "ammeter")
          || !!sample.statistics !== (press.quickStatistics === "cycle") || panel !== this.panels.get(key))
        { throw new Error("Cannot change recording on this meter."); }
        press.resolve();
        return;
      }
      if ("statistics" in press)
      {
        const { status } = await this.command({ type: "meterStatistics", target: target(this.status), instance,
          control: press.statistics });
        if (!status.devices.find(item => item.instance === instance)?.meter?.statistics || panel !== this.panels.get(key))
        {
          throw new Error("Cannot change statistics on this meter.");
        }
        press.resolve();
        return;
      }
      if ("bench" in press)
      {
        const type = panel.settings.bench?.device;
        if (!type) { throw new Error("Instrument disconnected."); }
        const request = target(this.status);
        const { status } = await this.command(press.bench === "sweep" ?
          { type: "acquire", target: request, instance } : { type, target: request, instance, control: press.bench });
        const snapshot = status.devices.find(item => item.instance === instance)?.[type];
        if (!snapshot || panel !== this.panels.get(key)) { throw new Error("Instrument binding changed."); }
        panel.bench = { settings: snapshot.settings, running: running(snapshot), lfEnabled: "lfEnabled" in snapshot && snapshot.lfEnabled };
        press.resolve(snapshot);
        return;
      }
      if ("power" in press)
      {
        const type = panel.settings.power?.device;
        if (!type) { throw new Error("Power instrument disconnected."); }
        const control = press.power;
        let status = this.status;
        if (typeof control === "object" && "clockPaused" in control)
        {
          // A solve already sent to the worker may still publish one more
          // point. Use its accepted time before allowing manual steps.
          const pending = await this.powerRead;
          if (pending?.type === "status" && pending.status.session === status.session &&
            pending.status.revision === status.revision && pending.status.owner === this.owner)
          {
            this.status = status = pending.status;
          }
          this.clockPaused = control.clockPaused;
        }
        else if (typeof control === "object" && "advancePs" in control)
        {
          if (!this.clockPaused) { throw new Error("Pause the DC clock before stepping."); }
          status = (await this.command({ type: "advancePower", target: target(status), instance, deltaPs: control.advancePs })).status;
        }
        else
        {
          status = (await this.command({ type, target: target(status), instance, control })).status;
        }
        const snapshot = status.devices.find(item => item.instance === instance)?.[type];
        if (!snapshot || panel !== this.panels.get(key)) { throw new Error("Power binding changed."); }
        panel.power = { settings: snapshot.settings, enabled: snapshot.enabled, timers: snapshot.timers, delayers: snapshot.delayers, short: snapshot.short };
        press.resolve(snapshot);
        return;
      }
      if ("generator" in press)
      {
        // A linked field may have just committed on blur. Merge direct edits
        // here so they preserve the settings acknowledged by that command.
        let control = press.generator;
        if (typeof control === "object" && "counterPatch" in control)
        {
          if (!panel.generator) { throw new Error("Missing generator settings."); }
          control = { counterSettings: { ...(panel.generator.settings.counter ?? defaultCounter), ...control.counterPatch } };
        }
        else if (typeof control === "object" && "syncPatch" in control)
        {
          if (!panel.generator) { throw new Error("Missing generator settings."); }
          const { channel } = control.syncPatch;
          const output = editSyncOutput(panel.generator.settings, control.syncPatch)[channel - 1];
          control = { syncOutput: { channel, output } };
        }
        else if (typeof control === "object" && "patch" in control)
        {
          if (!panel.generator) { throw new Error("Missing generator settings."); }
          control = { settings: editGenerator(panel.generator.settings, control) };
        }
        const { status } = await this.command({ type: "generator", target: target(this.status), instance, control });
        const snapshot = status.devices.find(item => item.instance === instance)?.generator;
        if (!snapshot || panel !== this.panels.get(key)) { throw new Error("Generator binding changed."); }
        panel.generator = { settings: snapshot.settings, enabled: snapshot.enabled };
        press.resolve(snapshot);
        return;
      }
      if ("scope" in press)
      {
        const { status } = await this.command({ type: "scope", target: target(this.status), instance, control: press.scope });
        const snapshot = status.devices.find(item => item.instance === instance)?.scope;
        if (!snapshot || panel !== this.panels.get(key)) { throw new Error("Oscilloscope binding changed."); }
        panel.scope = { settings: snapshot.settings, mode: snapshot.mode };
        press.resolve(snapshot);
        return;
      }
      if ("hold" in press)
      {
        const { status } = await this.command({ type: "hold", target: target(this.status), instance, channel, hold: press.hold });
        const device = status.devices.find(item => item.instance === instance);
        const held = device?.meter?.held ?? device?.channels.find(item => item.number === channel)?.held;
        if (held !== press.hold || panel !== this.panels.get(key)) { throw new Error("Cannot change Hold on this reading."); }
        press.resolve();
        return;
      }
      const { control, resolve } = press;
      const { status } = await this.command({ type: "lcr", target: target(this.status), instance, channel, control });
      const snapshot = status.devices.find(item => item.instance === instance)?.channels
        .find(item => item.number === channel)?.lcr;
      if (!snapshot || panel !== this.panels.get(key)) { throw new Error("Meter binding changed."); }
      // A new native session needs the acknowledged profile. Rebinding the
      // current session would erase its recording, Hold and calibration.
      const channels = panel.settings.channels.map(item => item.number === channel && item.port.type === "schematicLcr"
        ? { ...item, port: { ...item.port, profile: snapshot.profile } } : item);
      panel.settings = { ...panel.settings, channels };
      bound.channels = signature(channels, panel.settings);
      resolve(snapshot);
    }
    catch (error) { reject(error); }
  }

  private changed()
  {
    this.generation++;
    clearTimeout(this.timer);
    if (!this.configuring) { void this.configure(); }
  }

  private async command(action: Action)
  {
    const reply = await this.port(action);
    if (reply.type !== "status" || reply.status.owner !== this.owner)
    {
      throw new Error("The instrument owner changed.");
    }
    this.status = reply.status;
    return reply;
  }

  private async start(mode: Mode)
  {
    const { status } = await this.command({ type: "status", owner: this.owner });
    if (status.session)
    {
      this.status = null;
      throw new Error("A different instrument session is already running on this circuit.");
    }
    await this.command({ type: "start", owner: this.owner, revision: status.revision, mode });
  }

  private async stop()
  {
    if (this.status?.session) { await this.command({ type: "stop", target: target(this.status) }); }
    this.status = null;
    this.bound.clear();
  }

  private async bind(key: symbol, channels: Channel[], status: Status, panel: Panel)
  {
    const { settings } = panel;
    const prior = this.bound.get(key);
    const next = signature(channels, settings);
    if (next === prior?.channels) { return; }
    const result = await this.command(settings.meter ? prior
      ? { type: "meter", target: target(status), instance: prior.instance, channels, settings: settings.meter.initial }
      : { type: "addMeter", target: target(status), channels, settings: settings.meter.initial }
      : prior
      ? { type: "update", target: target(status), instance: prior.instance, channels }
      : settings.bench
      ? { type: addCommand[settings.bench.device], target: target(status), channels, settings: panel.bench?.settings ?? settings.bench.initial }
      : settings.power
      ? { type: settings.power.device === "supply" ? "addSupply" : "addLoad", target: target(status), channels,
        settings: panel.power?.settings ?? settings.power.initial }
      : settings.generator
      ? { type: "addGenerator", target: target(status), channels, settings: panel.generator?.settings ?? settings.generator.initial }
      : settings.scope
      ? { type: "addScope", target: target(status), channels, settings: panel.scope?.settings ?? settings.scope.initial }
      : { type: "add", target: target(status), channels });
    const instance = prior?.instance ?? result.added;
    if (!instance) { throw new Error("Missing instrument identity."); }
    this.bound.set(key, { instance, channels: next });
    if (!prior && settings.bench && panel.bench && channels.length)
    {
      const type = settings.bench.device;
      let updated = result.status;
      if (panel.bench.running && (type !== "rf" || channels.some(c => c.number === 1)))
      {
        updated = (await this.command({ type, instance, target: target(updated), control: type === "rf" ? { output: true } : "run" })).status;
      }
      if (type === "rf" && panel.bench.lfEnabled && channels.some(c => c.number === 2))
      {
        await this.command({ type, instance, target: target(updated), control: { lfOutput: true } });
      }
    }
    // Rebuild an existing live circuit after editing its values. A newly
    // opened panel has no live output state to restore.
    const outputs = panel.generator ?? panel.power;
    if (!prior && outputs)
    {
      let updated = result.status;
      for (const channel of [1, 2, 3] as const)
      {
        if (!outputs.enabled[channel - 1] || !channels.some(c => c.number === channel)) { continue; }
        if (settings.power)
        {
          if (!panel.power || !restoreOutput(panel.power, channel - 1)) { continue; }
          if ("remoteSense" in panel.power.settings && panel.power.settings.remoteSense &&
              !channels.some(c => c.number === 2)) { continue; }
          updated = (await this.command({ type: settings.power.device, instance, target: target(updated),
            control: { output: { channel, enabled: true } } })).status;
        }
        else if (channel !== 3)
        {
          updated = (await this.command({ type: "generator", instance, target: target(updated),
            control: { output: { channel, enabled: true } } })).status;
        }
        if (updated.session !== status.session) { throw new Error("Output session changed."); }
      }
    }
    // Continue a running sweep across circuit edits. Never rearm a single shot.
    if (!prior && panel.scope?.mode === "run")
    {
      const { connected, triggered } = scopeInputs(panel.scope.settings, channels);
      if (connected && (triggered || panel.scope.settings.trigger.auto || panel.scope.settings.acquisition?.mode === "roll"))
      {
        await this.command({ type: "scope", instance, target: target(result.status), control: "run" });
      }
    }
  }

  private async configure()
  {
    this.configuring = true;
    let version = this.generation;
    try
    {
      do
      {
        version = this.generation;
        const press = this.keys.shift();
        if (press) { await this.applyKey(press); continue; }
        const panels = [...this.panels.entries()];
        if (!panels.length) { await this.stop(); continue; }
        // A DC bench meter can follow a supply or a load on the same solver.
        // Preserve AC and resistance analyses in their own modes.
        const dc = panels.some(([, p]) => p.settings.power);
        if (!dc) { this.clockPaused = false; }
        for (const [, panel] of panels)
        {
          const mode = panel.settings.meter?.initial.mode;
          if (mode === "dcVolts" || mode === "dcAmperes")
          {
            panel.settings = { ...panel.settings, mode: { type: dc ? "dc" : "waveform" } };
          }
        }
        if (this.checkRevision && this.status?.session)
        {
          this.checkRevision = false;
          // A stopped scope has no read loop to detect invalidation after edits.
          const current = await this.port({ type: "status", owner: this.owner });
          if (current.type !== "status" || current.status.owner !== this.owner ||
              (current.status.session && current.status.session !== this.status.session))
          {
            throw new Error("The instrument owner changed.");
          }
          this.status = current.status;
          if (!this.status.session) { this.bound.clear(); }
        }
        if (this.status?.session && !panels.some(([, p]) => sameMode(this.status?.mode ?? null, p.settings.mode)))
        {
          await this.stop();
        }
        if (version !== this.generation) { continue; }
        if (!this.status?.session) { await this.start(panels[0][1].settings.mode); }
        if (version !== this.generation) { continue; }
        if (!this.status) { throw new Error("Instrument setup failed."); }
        for (const [key, prior] of this.bound)
        {
          const panel = this.panels.get(key);
          if (!panel || !sameMode(this.status.mode, panel.settings.mode))
          {
            await this.command({ type: "remove", target: target(this.status), instance: prior.instance });
            this.bound.delete(key);
          }
          if (version !== this.generation) { break; }
        }
        for (const [key, panel] of panels)
        {
          if (version !== this.generation) { break; }
          const { settings } = panel;
          if (!sameMode(this.status.mode, settings.mode))
          {
            const message = this.status.mode?.type === "impedance" && quickMeter(settings)
              ? "Close or stop the impedance and LCR panels to measure voltage or current."
              : settings.mode.type === "impedance" && panels.some(([, p]) => quickMeter(p.settings))
                ? "Close the voltage and current panels before an impedance test."
                : "Close instruments using another simulation mode on this circuit.";
            panel.publish({ state: "error", message });
            continue;
          }
          // Passive bench tests bind differential leads through the impedance engine.
          const passive = settings.meter && settings.mode.type === "impedance";
          const unsupported = settings.channels.some(({ port }) =>
            !this.status?.ports.includes(passive && port.type === "voltage" ? "impedance" : port.type));
          const channels = unsupported || settings.paused ? [] : settings.channels;
          try
          {
            await this.bind(key, channels, this.status, panel);
            panel.rejected = unsupported;
          }
          catch (error)
          {
            // A conflicting schematic drive must not interrupt another
            // panel that already has an accepted binding on this session.
            if (version !== this.generation) { break; }
            if (panels.length === 1) { throw error; }
            const current = await this.port({ type: "status", owner: this.owner });
            if (version !== this.generation) { break; }
            if (current.type !== "status" || current.status.session !== this.status.session ||
                current.status.revision !== this.status.revision) { throw error; }
            panel.rejected = true;
            panel.publish({ state: "error", message: error instanceof Error ? error.message : String(error) });
            continue;
          }
          if (unsupported && version === this.generation)
          {
            panel.publish({ state: "error", message: "Unsupported instrument channel or simulation mode." });
          }
        }
      } while (version !== this.generation || this.keys.length);
      if (this.panels.size) { void this.read(version); }
    }
    catch (error)
    {
      for (const press of this.keys.splice(0)) { press.reject(error); }
      await this.recover(version, error);
    }
    finally
    {
      this.configuring = false;
      if (version !== this.generation) { void this.configure(); }
      else if (!this.panels.size) { this.released(); }
    }
  }

  private subscriptions(status: Status)
  {
    const active: { panel: Panel; device: Device }[] = [];
    for (const [key, panel] of this.panels)
    {
      const instance = this.bound.get(key)?.instance;
      const device = status.devices.find(item => item.instance === instance);
      if (!panel.rejected && device && connectedPanel(panel.settings)) { active.push({ panel, device }); }
    }
    return active;
  }

  private async read(version: number)
  {
    const status = this.status;
    if (!status || version !== this.generation) { return; }
    const subscriptions = this.subscriptions(status);
    const meters = subscriptions.filter(({ panel }) => panel.settings.meter);
    const active = subscriptions.filter(({ panel }) => !panel.settings.meter);
    if (!subscriptions.length) { return; }
    try
    {
      const request = target(status);
      for (const { panel, device } of meters)
      {
        if (!device.meter) { throw new Error("Missing multimeter status."); }
        panel.publish({ state: "live", device, frames: [], measurements: [], ended: false });
      }
      const meter = meters.find(({ device }) => !device.meter?.held && device.meter?.schedule?.armed !== false && device.channels.length);
      let sampler = meter;
      const bench = active.filter(({ panel }) => panel.settings.bench);
      const receivers: typeof bench = [];
      for (const subscription of bench)
      {
        const { panel, device } = subscription;
        const type = panel.settings.bench!.device;
        const snapshot = device[type];
        if (!snapshot) { throw new Error("Missing instrument status."); }
        panel.bench = { settings: snapshot.settings, running: running(snapshot), lfEnabled: "lfEnabled" in snapshot && snapshot.lfEnabled };
        panel.publish({ state: "live", device, frames: [], measurements: [], ended: false, editableInputs: status.editableInputs });
        if (needsAcquisition(snapshot) && device.channels.length) { receivers.push(subscription); }
      }
      const power = active.filter(({ panel }) => panel.settings.power);
      if (power.length && status.lastPs != null && tickPs(status.lastPs) === dcLimit) { this.clockPaused = true; }
      for (const { panel, device } of power)
      {
        const snapshot = device[panel.settings.power!.device];
        if (!snapshot) { throw new Error("Missing power instrument status."); }
        panel.power = { settings: snapshot.settings, enabled: snapshot.enabled, timers: snapshot.timers, delayers: snapshot.delayers, short: snapshot.short };
        panel.publish({ state: "live", device, frames: [], measurements: [], ended: false,
          lastPs: status.lastPs, clockPaused: this.clockPaused });
      }
      if (power.length && this.clockPaused) { return; }
      sampler = power.find(({ panel, device }) => panel.power?.enabled.some(Boolean) ||
        (device.channels.length && (device.supply?.recorder?.running || device.supply?.delayers?.some(d => d.enabled) ||
          (device.supply && "channels" in device.supply.settings && device.supply.settings.triggers?.some((line, i) => line && device.channels.some(c => c.number === i + 4)))))) ?? sampler;
      if (status.mode?.type === "waveform")
      {
        for (const { panel, device } of active)
        {
          if (!panel.settings.generator) { continue; }
          if (!device.generator) { throw new Error("Missing generator status."); }
          const counter = device.generator.counter;
          if (counter?.connected && (counter.state === "run" || counter.state === "single"))
          {
            receivers.push({ panel, device });
          }
          panel.generator = { settings: device.generator.settings, enabled: device.generator.enabled };
          panel.publish({ state: "live", device, frames: [], measurements: [], ended: false, lastPs: status.lastPs });
        }
        const quick = active.filter(({ panel }) => quickMeter(panel.settings));
        for (const { panel, device } of quick)
        {
          panel.publish({ state: "live", device, frames: [], measurements: device.quick ?? [], ended: false });
        }
        // Scope captures already update every meter. With the sweep stopped,
        // let a meter advance the common clock without rearming the scope.
        const scopes = active.filter(({ panel }) => panel.settings.scope);
        for (const { panel, device } of scopes)
        {
          if (!device.scope) { throw new Error("Missing oscilloscope status."); }
          panel.scope = { settings: device.scope.settings, mode: device.scope.mode };
          panel.publish({ state: "live", device, frames: [], measurements: [], ended: false });
        }
        sampler = scopes.find(({ device }) =>
        {
          if (!device.scope) { return false; }
          const monitor = device.scope.monitor;
          if (monitor && device.channels.some(c => monitor.sources[c.number - 1])) { return true; }
          if (device.scope.mode === "stop") { return false; }
          const { settings, mode } = device.scope;
          const { connected, triggered } = scopeInputs(settings, device.channels);
          return connected && (triggered || settings.acquisition?.mode === "roll" || (mode === "run" && settings.trigger.auto));
        }) ?? meter ?? quick[0];
      }
      // Receivers and the scope share one circuit clock. Alternate requests
      // so a continuously running display cannot starve the other panels.
      if (receivers.length)
      {
        if (sampler && sampler !== meter) { receivers.push(sampler); }
        sampler = receivers[this.nextSampler++ % receivers.length];
      }
      if (sampler)
      {
        const pending = this.port({ type: "acquire", target: request, instance: sampler.device.instance });
        if (power.length) { this.powerRead = pending; }
        const result = await pending.finally(() =>
        {
          if (this.powerRead === pending) { this.powerRead = undefined; }
        });
        if (version !== this.generation) { return; }
        if (result.type !== "status" || result.status.owner !== this.owner || result.status.session !== request.session ||
            result.status.revision !== request.revision)
        {
          throw new Error("Unexpected instrument session or revision.");
        }
        this.status = result.status;
      }
      if (status.mode?.type === "waveform" || power.length || bench.length || !active.length)
      {
        if (sampler) { this.timer = setTimeout(() => void this.read(version), 100); }
        return;
      }
      const measured = status.mode?.type === "impedance" || status.mode?.type === "quick";
      const times = measured ? null : ticks(status, active.map(({ panel }) => panel.settings));
      if (times?.length === 0)
      {
        for (const { panel } of active) { panel.publish({ state: "ended" }); }
        return;
      }
      const result = await this.port(times
        ? { type: "read", target: request, ticks: times }
        : { type: "measure", target: request });
      if (version !== this.generation) { return; }
      if (result.type === "status" || result.target.session !== request.session ||
          result.target.revision !== request.revision)
      {
        throw new Error("Unexpected instrument session or revision.");
      }
      const frames: Frame[] = result.type === "frames" ? result.frames : [];
      if (!times && result.type !== "measurements") { throw new Error("Missing instrument measurements."); }
      if (times && (frames.length !== times.length || frames.some((frame, i) => frame.atPs !== times[i])))
      {
        throw new Error("Missing or out-of-order instrument samples.");
      }
      if (frames.length) { status.lastPs = frames[frames.length - 1].atPs; }
      const ended = status.mode?.type === "digital" && status.lastPs === Math.round(status.mode.endSeconds * 1e12);
      for (const { panel, device } of active)
      {
        const mine = (reading: { instance: string }) => reading.instance === device.instance;
        panel.publish({
          state: "live", device, ended,
          frames: frames.map(frame => ({ atPs: frame.atPs, readings: frame.readings.filter(mine) })),
          measurements: result.type === "measurements" ? result.readings.filter(mine) : [],
        });
      }
      if (!ended && version === this.generation) { this.timer = setTimeout(() => void this.read(version), 100); }
    }
    catch (error)
    {
      await this.recover(version, error);
    }
  }

  private async recover(version: number, error: unknown)
  {
    if (version !== this.generation || !this.panels.size) { return; }
    // An edit can invalidate a native session without changing the document ID.
    // Never restart on a solver error or adopt another window's live session.
    if (this.status?.session)
    {
      const current = await this.port({ type: "status", owner: this.owner }).catch(() => null);
      if (version !== this.generation) { return; }
      if (current?.type === "status" && current.status.owner === this.owner &&
          current.status.session === null && current.status.revision !== this.status.revision)
      {
        this.status = null;
        this.bound.clear();
        for (const { settings, publish } of this.panels.values())
        {
          if (connectedPanel(settings)) { publish({ state: "connecting" }); }
        }
        this.changed();
        return;
      }
    }
    for (const { settings, publish } of this.panels.values())
    {
      if (connectedPanel(settings))
      {
        publish({ state: "error", message: error instanceof Error ? error.message : String(error) });
      }
    }
  }
}
