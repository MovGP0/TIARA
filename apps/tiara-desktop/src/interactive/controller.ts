import type { InteractiveMode, InteractiveOperation, InteractivePort, InteractiveStatus, InteractiveView } from "./types";

export const INTERACTIVE_INTERVAL_MS = 100;

interface Flight
{
  version: number;
  kind: InteractiveOperation;
}

export class InteractiveController
{
  private readonly _port: InteractivePort;
  private readonly _accept: (status: InteractiveStatus, operation: InteractiveOperation) => void;
  private readonly _error: (reason: string, owner: string) => void;
  private readonly _listeners = new Set<() => void>();
  private _view: InteractiveView = { status: null, operation: null, error: null };
  private _owner: string | null = null;
  private _version = 0;
  private _flight: Flight | null = null;
  private _paused = false;
  private _dirty = false;
  private _sync = false;

  constructor(port: InteractivePort, accept: (status: InteractiveStatus, operation: InteractiveOperation) => void, error: (reason: string, owner: string) => void)
  {
    this._port = port;
    this._accept = accept;
    this._error = error;
  }

  getSnapshot = () => this._view;
  subscribe = (listener: () => void) =>
  {
    this._listeners.add(listener);
    return () => { this._listeners.delete(listener); };
  };

  setOwner(owner: string | null)
  {
    if (owner === this._owner)
    {
      return;
    }
    this._owner = owner;
    this.invalidate();
    this._dirty = false;
    this._sync = false;
    this.publish({ status: null, operation: null, error: null });
    this.refresh();
  }

  setPaused(paused: boolean)
  {
    if (paused === this._paused)
    {
      return;
    }
    this._paused = paused;
    this.invalidate();
    this.publish({ ...this._view, operation: null });
    if (!paused)
    {
      this.refresh();
    }
  }

  refresh()
  {
    if (!this._owner || this._paused || this._flight)
    {
      return;
    }
    void this.request("read", () => this._port.read());
  }

  synchronize()
  {
    this._sync = true;
    this.pump();
  }

  sourceChanged()
  {
    this._dirty = true;
    const status = this._view.status;
    if (status?.impedances?.length)
    {
      this.publish({ ...this._view, status: { ...status, impedances: undefined } });
    }
    this.pump();
  }

  pulse()
  {
    if (!this._owner || this._paused || this._flight || this._view.error)
    {
      return;
    }
    const status = this._view.status;
    if ((!status && !this._view.error) || status?.busy)
    {
      this.refresh();
    }
    else if (status?.running && status.session && (status.mode === "transient" || this._dirty))
    {
      this.tick(status.session);
    }
  }

  async start()
  {
    const status = this._view.status;
    if (this._paused || this._flight || !status || status.running || status.busy)
    {
      return;
    }
    this._dirty = false;
    await this.request("start", () => this._port.start({ owner: status.owner, epoch: status.epoch }));
  }

  async stop()
  {
    const status = this._view.status;
    if (!status)
    {
      return;
    }
    this.invalidate();
    this._dirty = false;
    this._sync = false;
    await this.request("stop", () => this._port.stop({ owner: status.owner, epoch: status.epoch }));
  }

  async selectMode(mode: InteractiveMode)
  {
    const status = this._view.status;
    if (!status || this._paused)
    {
      return;
    }
    this.invalidate();
    await this.request("mode", () => this._port.mode(mode, { owner: status.owner, epoch: status.epoch }));
  }

  private tick(session: string)
  {
    this._dirty = false;
    void this.request("tick", () => this._port.tick(session));
  }

  private invalidate()
  {
    this._version++;
    this._flight = null;
  }

  private pump()
  {
    if (!this._owner || this._paused || this._flight)
    {
      return;
    }
    if (this._sync)
    {
      this._sync = false;
      this.refresh();
      return;
    }
    const status = this._view.status;
    if (this._dirty && status?.running && !status.busy && status.session && status.mode !== "transient")
    {
      this.tick(status.session);
    }
  }

  private async request(kind: InteractiveOperation, action: () => Promise<InteractiveStatus>)
  {
    const expectedEpoch = this._view.status?.epoch;
    const flight = { version: this._version, kind };
    this._flight = flight;
    this.publish({ ...this._view, operation: kind, error: null });
    try
    {
      const response = await action();
      if (this._flight !== flight || flight.version !== this._version)
      {
        return;
      }
      if (response.owner !== this._owner)
      {
        this.publish({ status: null, operation: kind, error: null });
        return;
      }
      // An edit may have arrived after the host captured this response.
      const status = this._dirty && response.impedances ? { ...response, impedances: undefined } : response;
      this.publish({ status, operation: kind, error: status.notice });
      this._accept(status, kind === "start" && expectedEpoch !== status.epoch ? "read" : kind);
      if (status.notice)
      {
        this._error(status.notice, status.owner);
      }
    }
    catch (reason)
    {
      if (this._flight === flight && flight.version === this._version)
      {
        const error = String(reason);
        this.publish({ ...this._view, error });
        this._error(error, this._owner ?? "");
        this._sync = kind !== "read";
      }
    }
    finally
    {
      if (this._flight === flight)
      {
        this._flight = null;
        this.publish({ ...this._view, operation: null });
        this.pump();
      }
      else if (!this._paused && this._owner && !this._flight)
      {
        // A discarded worker can still finish in the host. Read its current state.
        this.refresh();
      }
    }
  }

  private publish(view: InteractiveView)
  {
    this._view = view;
    for (const listener of this._listeners)
    {
      listener();
    }
  }
}
