import { InteractiveSession } from "../wasm.ts";
import type {
  InteractiveMode, InteractiveOperation, InteractiveOwner, InteractivePort, InteractiveStatus, InteractiveView,
} from "./types";

export const INTERACTIVE_INTERVAL_MS = 100;

type InteractiveRequestCommand = { id: number } & (
  | { kind: "read" }
  | { kind: "start" | "stop"; owner: InteractiveOwner }
  | { kind: "tick"; session: string }
  | { kind: "mode"; mode: InteractiveMode; owner: InteractiveOwner }
);

// Rust owns scheduling and publication. Leave the host promises and React
// subscriptions here so callbacks can re-enter the session between transitions.
export class InteractiveController {
  readonly #session = new InteractiveSession();
  readonly #listeners = new Set<() => void>();
  readonly #port: InteractivePort;
  readonly #accept: (status: InteractiveStatus, operation: InteractiveOperation) => void;
  readonly #error: (reason: string, owner: string) => void;
  #view: InteractiveView = this.#session.snapshot();

  constructor(
    port: InteractivePort,
    accept: (status: InteractiveStatus, operation: InteractiveOperation) => void,
    error: (reason: string, owner: string) => void,
  ) {
    this.#port = port;
    this.#accept = accept;
    this.#error = error;
  }

  getSnapshot = () => this.#view;
  subscribe = (listener: () => void) => {
    this.#listeners.add(listener);
    return () => { this.#listeners.delete(listener); };
  };

  setOwner(owner: string | null) {
    if (this.#session.set_owner(owner)) {
      this.#publish();
      this.refresh();
    }
  }

  setPaused(paused: boolean) {
    const refresh = this.#session.set_paused(paused);
    this.#publish();
    if (refresh) this.refresh();
  }

  sourceChanged() {
    this.#session.source_changed();
    this.#publish();
    void this.#request(this.#session.pending());
  }

  refresh() { void this.#request(this.#session.refresh()); }
  synchronize() { void this.#request(this.#session.synchronize()); }
  pulse() { void this.#request(this.#session.pulse()); }
  start() { return this.#request(this.#session.start()); }
  stop() { return this.#request(this.#session.stop()); }
  selectMode(mode: InteractiveMode) { return this.#request(this.#session.select_mode(mode)); }

  #publish() {
    const next: InteractiveView = this.#session.snapshot();
    if (next !== this.#view) {
      this.#view = next;
      for (const listener of this.#listeners) listener();
    }
  }

  #invoke(command: InteractiveRequestCommand) {
    switch (command.kind) {
      case "read": return this.#port.read();
      case "start": case "stop": return this.#port[command.kind](command.owner);
      case "mode": return this.#port.mode(command.mode, command.owner);
      case "tick": return this.#port.tick(command.session);
    }
  }

  async #request(command?: InteractiveRequestCommand) {
    if (!command) return;
    this.#publish();
    try {
      const response = await this.#invoke(command);
      const accepted = this.#session.resolve(command.id, response) as InteractiveOperation | undefined;
      const status: InteractiveStatus | null = this.#session.snapshot().status;
      this.#publish();
      if (accepted && status) {
        this.#accept(status, accepted);
        if (status.notice) this.#error(status.notice, status.owner);
      }
    } catch (reason) {
      const message = String(reason);
      const owner = this.#session.reject(command.id, message);
      this.#publish();
      if (owner !== undefined) this.#error(message, owner);
    } finally {
      const refresh = this.#session.finish(command.id);
      this.#publish();
      if (refresh) this.refresh();
      else void this.#request(this.#session.pending());
    }
  }
}
