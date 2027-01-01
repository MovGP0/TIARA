import { RecordingBuffer } from "../wasm.ts";
import type { View } from "./types";

/** Device-owned recording. Leave unrelated solver frames and display history outside WASM. */
export class Recording {
  readonly #buffer = new RecordingBuffer();

  get length() { return this.#buffer.length; }
  get wrapped() { return this.#buffer.wrapped; }
  clear() { this.#buffer.clear(); }
  csv() { return this.#buffer.csv(); }

  append({ device, measurements, lastPs }: Extract<View, { state: "live" }>) {
    const { instance, scope, signal, analyzer, xy, network, spectrum, meter,
      load, supply, generator, rf, pattern } = device;
    return this.#buffer.append(JSON.stringify({
      instance, measurements, lastPs, legacyClock: lastPs === undefined,
      selected: scope?.frames?.selected, scope: scope?.capture,
      units: scope?.settings.channels.map(channel => channel.unit),
      signal: signal?.capture, logic: analyzer?.capture, xy,
      points: network?.trace?.points, bins: spectrum?.trace?.bins, normalized: spectrum?.normalized,
      meter, load: load?.readings, supply: supply?.readings,
      generator: generator && { ...generator, preview: undefined }, rf, pattern,
    }));
  }
}
