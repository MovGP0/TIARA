import { StreamSession, StreamCommand } from "../wasm.ts";
import type { InstrumentPort, QuickControl, Settings, StatisticsControl, View } from "./types";
import type { LcrControl, LcrPanel } from "./lcrTypes";
import { scopeInputs, type Scope, type ScopeControl } from "./scopeTypes";
import { defaultCounter, editGenerator, editSyncOutput, type Generator, type GeneratorKey } from "./generatorTypes";
import { restoreOutput, type Power, type PowerControl } from "./powerTypes";
import { addCommand, needsAcquisition, running, type BenchControl, type Snapshot } from "./benchTypes";

// These helpers are also used by the controls. Pass capture buffers and callbacks
// by reference so subscriptions observe the native device object unchanged.
const helpers = {
  scopeInputs, restoreOutput, needsAcquisition, running, addCommand,
  editGenerator, editSyncOutput, defaultCounter,
  describe: (error: unknown) => error instanceof Error ? error.message : String(error),
  delay: () => new Promise<void>(resolve => setTimeout(resolve, 100)),
};

export class InstrumentStream {
  private readonly session: StreamSession;

  constructor(owner: string, port: InstrumentPort, released: () => void) {
    this.session = new StreamSession(owner, port, released, helpers);
  }

  set(key: symbol, settings: Settings, publish: (view: View) => void) {
    this.session.set(key, settings, publish);
  }

  remove(key: symbol) { this.session.remove(key); }

  private send<T>(key: symbol, channel: number, command: StreamCommand, control: unknown) {
    return new Promise<T>((resolve, reject) =>
      this.session.enqueue(key, channel, command, control, resolve, reject));
  }

  press(key: symbol, channel: number, control: LcrControl) {
    return this.send<LcrPanel>(key, channel, StreamCommand.Lcr, control);
  }

  triggerMeter(key: symbol, arm: boolean) {
    return this.send<void>(key, 1, StreamCommand.Trigger, arm);
  }

  statistics(key: symbol, statistics: StatisticsControl) {
    return this.send<void>(key, 1, StreamCommand.Statistics, statistics);
  }

  quickStatistics(key: symbol, channel: number, control: QuickControl) {
    return this.send<void>(key, channel, StreamCommand.QuickStatistics, control);
  }

  hold(key: symbol, channel: number, hold: boolean) {
    return this.send<void>(key, channel, StreamCommand.Hold, hold);
  }

  scope(key: symbol, scope: ScopeControl) {
    return this.send<Scope>(key, 0, StreamCommand.Scope, scope);
  }

  generator(key: symbol, generator: GeneratorKey) {
    return this.send<Generator>(key, 0, StreamCommand.Generator, generator);
  }

  power(key: symbol, power: PowerControl) {
    return this.send<Power>(key, 0, StreamCommand.Power, power);
  }

  bench(key: symbol, bench: BenchControl) {
    return this.send<Snapshot>(key, 0, StreamCommand.Bench, bench);
  }
}
