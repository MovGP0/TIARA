import { sensor_blank, sensor_error, sensor_interpolate, sensor_profiles, sensor_save } from "../../wasm.ts";
import type { MultimeterSettings } from "../preferenceTypes";

export interface SensorCurve {
  name: string;
  unit: string;
  pairs: { input: string; quantity: string }[];
}

export function newCurve(): SensorCurve {
  return JSON.parse(sensor_blank());
}

export function curveError(curve: SensorCurve) {
  return sensor_error(JSON.stringify(curve));
}

export function sensorValue(curve: SensorCurve, raw: number) {
  return sensor_interpolate(JSON.stringify(curve), raw);
}

export class SensorLibrary {
  private readonly key: string;

  constructor(slot: number, mode: MultimeterSettings["mode"]) {
    this.key = "tiara.bench.sensor.v1." + slot + "." + mode;
  }

  load(): SensorCurve[] {
    const data = localStorage.getItem(this.key) ?? "[]";
    sensor_profiles(data);
    return JSON.parse(data);
  }

  save(curve: SensorCurve, editing: string): SensorCurve[] {
    // Read again before replacing the edited curve to retain newly saved siblings.
    const data = sensor_save(localStorage.getItem(this.key) ?? "[]", JSON.stringify(curve), editing);
    localStorage.setItem(this.key, data);
    return JSON.parse(data);
  }
}
