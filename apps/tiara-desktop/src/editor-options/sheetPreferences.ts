import { useSyncExternalStore } from "react";
import { preference } from "../shared/preference";
import type { ColorSchemes } from "./colorSchemes";
import { publishPalette } from "./schemeDisplay";
import type { MeasurementUnit } from "../page-setup/measurements";

export interface SheetPreferences
{
  mouseWheelZooming?: boolean;
  measurementUnit?: MeasurementUnit;
  colorSchemes?: ColorSchemes;
}

const wheel = preference("tiara.mouse-wheel.v1", value => value === "scroll" ? "scroll" : "zoom");
const unit = preference("tiara.measurement-unit.v1", value => value === "inch" ? "inch" : "mm");
let revision = 0;

// The native settings file owns these choices. Publish only successful saves.
export function applySheetPreferences(options: SheetPreferences)
{
  revision++;
  publishPalette(options.colorSchemes);
  if (typeof options.mouseWheelZooming === "boolean") { wheel.set(options.mouseWheelZooming ? "zoom" : "scroll"); }
  if (options.measurementUnit === "inch" || options.measurementUnit === "mm") { unit.set(options.measurementUnit); }
}

export async function restoreSheetPreferences(read: () => Promise<SheetPreferences>)
{
  const started = revision;
  const options = await read();
  if (options && revision === started) { applySheetPreferences(options); }
}

export function useWheelZoom()
{
  return useSyncExternalStore(wheel.subscribe, wheel.snapshot) === "zoom";
}

export function useMeasurementUnit()
{
  return useSyncExternalStore(unit.subscribe, unit.snapshot);
}
