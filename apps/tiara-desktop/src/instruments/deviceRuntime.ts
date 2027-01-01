import { DeviceSession, DetachCommand, device_scope_status, download_recording, reconcile_devices, schematic_device } from "../wasm.ts";
import type { InstrumentStream } from "./stream";
import type { Device } from "./preferenceTypes";
import type { Settings, View } from "./types";
import { Recording } from "./recording";
import type { Scope } from "./scopeTypes";

type Listener = () => void;

/** Lifetime is the part on its sheet. A panel only subscribes to this state. */
export class DeviceRuntime
{
  readonly key = Symbol("schematic instrument");
  readonly log = new Recording();
  meterReferences?: import("./meterMath").References;
  characteristics?: import("./characteristics").CharacteristicSession;
  private readonly session = new DeviceSession();
  get recording() { return this.session.recording; }
  view: View = { state: "disconnected" };
  private stream?: InstrumentStream;
  private observer?: (value: View) => void;
  scopeAnalysis?: { label: (scope: Scope) => string; consume: (scope: Scope) => boolean };

  constructor(readonly id: number, readonly kind: string, readonly device: Device,
    readonly slot: number, private readonly notify: Listener) {}

  show()
  {
    this.session.show(this, true);
    return () => this.session.show(this, false);
  }

  get scopeStatus() { return device_scope_status(this); }
  get inRack() { return this.session.inRack(this); }

  attach(stream: InstrumentStream, settings: Settings, observer: (value: View) => void)
  {
    this.observer = observer;
    this.stream = stream;
    stream.set(this.key, settings, this.receive);
  }

  private readonly receive = (view: View) =>
  {
    if (this.stream) this.session.receive(this, view);
  };

  stopScope() {
    void this.stream?.scope(this.key, "stop").catch(() => this.disconnect());
  }

  detach() {
    this.observer = undefined;
    if (this.session.detach(this) === DetachCommand.Disconnect) this.disconnect();
    else queueMicrotask(() => this.session.afterCleanup(this));
  }

  disconnect() {
    this.stream?.remove(this.key);
    this.stream = undefined;
    this.session.reset();
    this.view = { state: "disconnected" };
    this.notify();
  }

  toggle() { this.session.toggle(this); }

  clear() { this.log.clear(); this.notify(); }

  download(reference: string)
  {
    download_recording(reference, this.device, this.log.csv());
  }

  /** A hidden logger must not silently attach an old channel list to an edited sheet. */
  invalidate()
  {
    if (!this.observer && this.stream) { this.disconnect(); }
  }
}

export class DeviceBank
{
  private readonly entries = new Map<string, DeviceRuntime>();
  private readonly listeners = new Set<Listener>();
  private version = 0;
  private readonly notify = () => { this.version++; for (const receive of this.listeners) { receive(); } };
  readonly snapshot = () => this.version;
  readonly subscribe = (receive: Listener) =>
  {
    this.listeners.add(receive);
    return () => { this.listeners.delete(receive); };
  };

  get(id: number, kind: string, device: Device, slot?: number)
  {
    return schematic_device(this.entries, id, kind, device, slot,
      (assigned: number) => new DeviceRuntime(id, kind, device, assigned, this.notify)) as DeviceRuntime;
  }

  recordings()
  {
    return [...this.entries.values()].filter(item => item.inRack);
  }

  reconcile(parts: readonly {id: number; kind: string}[])
  {
    reconcile_devices(this.entries, parts);
  }

  dispose() { for (const entry of this.entries.values()) { entry.disconnect(); } }
}
