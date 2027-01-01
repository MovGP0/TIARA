import { accepted_palette, sheet_palette } from "../wasm.ts";
import { useMemo, useSyncExternalStore, type CSSProperties } from "react";
import { preference } from "../shared/preference";
import { useBlackCanvas } from "../workbenchTheme";
import type { ColorSchemes, Scheme } from "./colorSchemes";
import "./sheet-palette.css";

interface Palette { scheme?: Scheme; autoShape: number }

const accepted = preference("tiara.sheet-palette.v1", raw => raw ?? "");
const listeners = new Set<() => void>();
let preview: Palette | null = null;

function subscribe(notify: () => void)
{
  listeners.add(notify);
  return () => { listeners.delete(notify); };
}

// Preview stays in this window. Only successful outer saves reach other WebViews.
export function previewPalette(value: Palette | null)
{
  preview = value;
  for (const notify of listeners) { notify(); }
}

export function publishPalette(options?: ColorSchemes)
{
  accepted.set(accepted_palette(JSON.stringify(options ?? null)));
}

interface SheetStyle {
  "data-scheme"?: Scheme["mode"];
  "data-autoshape"?: number;
  style: CSSProperties;
}

function resolve(raw: string, draft: Palette | null, black: boolean): SheetStyle {
  return JSON.parse(sheet_palette(raw, JSON.stringify(draft), black));
}

export function paletteStyle(value: Palette): CSSProperties {
  return resolve("", value, false).style;
}

export function useSheetPalette()
{
  const raw = useSyncExternalStore(accepted.subscribe, accepted.snapshot);
  const draft = useSyncExternalStore(subscribe, () => preview);
  const { black } = useBlackCanvas("schematic");
  return useMemo(() => resolve(raw, draft, black), [draft, raw, black]);
}
