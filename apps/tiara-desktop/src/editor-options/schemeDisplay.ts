import { useMemo, useSyncExternalStore, type CSSProperties } from "react";
import { preference } from "../shared/preference";
import { useBlackCanvas } from "../workbenchTheme";
import { available, roles, shapes, sources, type ColorSchemes, type Scheme } from "./colorSchemes";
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
  const scheme = options && available(options).find(item => item.id === options.active);
  accepted.set(scheme || options?.autoShape ? JSON.stringify({ scheme, autoShape: options?.autoShape }) : "");
}

function readPalette(raw: string): Palette
{
  const valid = (values: unknown, length: number) => Array.isArray(values) && values.length === length
    && values.every(value => typeof value === "string" && /^#[0-9a-f]{6}$/i.test(value));
  if (raw) {
    try {
      const { scheme, autoShape } = JSON.parse(raw);
      if (Number.isInteger(autoShape) && shapes[autoShape] && (!scheme ||
        ((scheme.mode === "light" || scheme.mode === "dark") &&
          valid(scheme.colors, roles.length) && valid(scheme.mappings, sources.length)))) {
        return { scheme, autoShape };
      }
    } catch { /* Discard an unreadable local mirror. */ }
  }
  return { autoShape: 0 };
}

export function paletteStyle({ scheme, autoShape }: Palette): CSSProperties
{
  const style: Record<string, string> = {};
  if (scheme) {
    style.colorScheme = scheme.mode;
    roles.forEach(([, key], index) => {
      style["--" + key] = scheme.colors[index] + (key === "accent-soft" ? "30" : "");
    });
    sources.forEach((source, index) => {
      const target = scheme.mappings[index];
      if (source !== target.toLowerCase()) { style["--ink-" + source.slice(1)] = target; }
    });
  }
  if (autoShape) {
    const [, ink, paper] = shapes[autoShape];
    style["--auto-ink"] = ink;
    style["--auto-paper"] = paper;
  }
  return style;
}

export function useSheetPalette()
{
  const raw = useSyncExternalStore(accepted.subscribe, accepted.snapshot);
  const draft = useSyncExternalStore(subscribe, () => preview);
  const { black } = useBlackCanvas("schematic");
  return useMemo(() => {
    const saved = readPalette(raw);
    const palette: Palette = draft ?? (black ? { autoShape: saved.autoShape } : saved);
    return {
      "data-scheme": palette.scheme?.mode,
      "data-autoshape": palette.autoShape || undefined,
      style: paletteStyle(palette),
    };
  }, [draft, raw, black]);
}
