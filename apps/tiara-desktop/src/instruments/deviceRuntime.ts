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
  recording = false;
  view: View = { state: "disconnected" };
  private stream?: InstrumentStream;
  private observer?: (value: View) => void;
  private visible = false;
  scopeAnalysis?: { label: (scope: Scope) => string; consume: (scope: Scope) => boolean };

  constructor(readonly id: number, readonly kind: string, readonly device: Device,
    readonly slot: number, private readonly notify: Listener) {}

  show()
  {
    this.visible = true;
    this.notify();
    return () => { this.visible = false; this.notify(); };
  }

  // The native scope owns the frame archive and the circuit owns each shunt.
  // Closing a placed panel must leave both attached even without CSV logging.
  get scopeStatus()
  {
    const scope = this.view.state === "live" ? this.view.device.scope : undefined;
    const frames = scope?.frames;
    const loads = scope?.settings.channels.filter(channel => channel.loaded).length ?? 0;
    return [
      frames?.recording ? "Recording " + frames.times.length + "/" + frames.limit :
        frames?.times.length ? frames.times.length + " frames" : "",
      loads ? loads + " × 1 MΩ" : "",
      scope ? this.scopeAnalysis?.label(scope) : "",
    ].filter(Boolean).join(" · ");
  }

  get inRack() { return !this.visible && (this.recording || this.log.length > 0 || !!this.scopeStatus); }

  attach(stream: InstrumentStream, settings: Settings, observer: (value: View) => void)
  {
    this.observer = observer;
    this.stream = stream;
    stream.set(this.key, settings, this.receive);
  }

  private readonly receive = (view: View) =>
  {
    if (!this.stream) { return; }
    const previous = this.view.state;
    const status = this.scopeStatus;
    this.view = view;
    this.observer?.(view);
    if (!this.observer && view.state === "live" && view.device.scope && this.scopeAnalysis?.consume(view.device.scope))
    {
      // The hidden mask requested stop on the first failure. The stream
      // publishes command failures through the normal instrument error path.
      void this.stream.scope(this.key, "stop").catch(() => this.disconnect());
    }
    if ((this.recording && view.state === "live" && this.log.append(view)) || previous !== view.state ||
      status !== this.scopeStatus)
    {
      this.notify();
    }
  };

  detach()
  {
    this.observer = undefined;
    if (!this.recording && !this.scopeStatus) { this.disconnect(); }
    // A Stop button can unmount just the acquisition hook. Once React has
    // finished cleanup, distinguish this from closing the entire panel.
    else { queueMicrotask(() => { if (this.visible && !this.observer) { this.disconnect(); } }); }
  }

  disconnect()
  {
    this.stream?.remove(this.key);
    this.stream = undefined;
    this.recording = false;
    this.view = { state: "disconnected" };
    this.notify();
  }

  toggle()
  {
    this.recording = !this.recording;
    if (this.recording)
    {
      if (this.view.state === "live") { this.log.append(this.view); }
    }
    else if (!this.observer && !this.scopeStatus) { this.disconnect(); }
    this.notify();
  }

  clear() { this.log.clear(); this.notify(); }

  download(reference: string)
  {
    const link = document.createElement("a");
    link.download = reference + "-" + this.device + ".csv";
    link.href = URL.createObjectURL(new Blob([this.log.csv()], { type: "text/csv;charset=utf-8" }));
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 30000);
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
    const key = [id, kind, device].join("/");
    const existing = this.entries.get(key);
    if (existing) { return existing; }
    // Reserve slots 1 and 2 for the temporary T&M instruments.
    const taken = new Set([...this.entries.values()].filter(item => item.device === device).map(item => item.slot));
    let number = slot ?? 3;
    while (taken.has(number)) { number++; }
    const entry = new DeviceRuntime(id, kind, device, number, this.notify);
    this.entries.set(key, entry);
    return entry;
  }

  recordings()
  {
    return [...this.entries.values()].filter(item => item.inRack);
  }

  reconcile(parts: readonly {id: number; kind: string}[])
  {
    for (const [key, entry] of this.entries)
    {
      if (!parts.some(p => p.id === entry.id && p.kind === entry.kind))
      {
        this.entries.delete(key);
        entry.disconnect();
      }
      else { entry.invalidate(); }
    }
  }

  dispose() { for (const entry of this.entries.values()) { entry.disconnect(); } }
}
