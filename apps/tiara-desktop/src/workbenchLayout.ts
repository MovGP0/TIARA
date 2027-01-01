import { restore_workbench_layout } from "./wasm.ts";
export const WORKBENCH_LAYOUT_KEY = "tiara.workbench-layout.v1";

export type PanelSide = "left" | "right" | "top" | "bottom";

export interface WorkbenchLayout
{
  library: boolean;
  templates: boolean;
  groups: boolean;
  properties: boolean;
  results: boolean;
  showToolbar: boolean;
  sizes: Record<PanelSide, number>;
}

export function readWorkbenchLayout(): WorkbenchLayout {
  let saved: string | null = null;
  try { saved = window.localStorage.getItem(WORKBENCH_LAYOUT_KEY); }
  catch { /* Storage may be disabled in this webview. */ }
  return JSON.parse(restore_workbench_layout(saved ?? "null"));
}

export function saveWorkbenchLayout(layout: WorkbenchLayout)
{
  try { window.localStorage.setItem(WORKBENCH_LAYOUT_KEY, JSON.stringify(layout)); }
  catch { /* The active workbench still uses its live layout. */ }
}

function displayPreference(key: string, initial: boolean)
{
  return {
    read(): boolean {
      try {
        const value = window.localStorage.getItem(key);
        return value === "true" || (value !== "false" && initial);
      }
      catch { return initial; }
    },
    save(enabled: boolean) {
      try { window.localStorage.setItem(key, String(enabled)); }
      catch { /* Continue with the current session's display setting. */ }
    },
  };
}

export const { read: readTolerancePreference, save: saveTolerancePreference } = displayPreference("tiara.schematic-tolerance.v1", false);
export const packageNumbersPreference = displayPreference("tiara.schematic-package-numbers.v1", true);
