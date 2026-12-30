import { createContext, useContext, useLayoutEffect, useState, type Dispatch, type SetStateAction } from "react";

// A panel has one mounted view. Only mounted controls contribute to its next
// handoff, so discarded tools cannot reappear when a window is brought back.
export type ViewState = Map<string, unknown>;
export const PanelState = createContext<{ values: ViewState; changed?: () => void } | null>(null);

export function usePanelState<T>(key: string, initial: T | (() => T)): [T, Dispatch<SetStateAction<T>>];
export function usePanelState<T>(key: string): [T | undefined, Dispatch<SetStateAction<T | undefined>>];
export function usePanelState<T>(key: string, initial?: T | (() => T)) {
  const panel = useContext(PanelState);
  const state = useState<T | undefined>(() => {
    if (panel?.values.has(key)) { return panel.values.get(key) as T; }
    return typeof initial === "function" ? (initial as () => T)() : initial;
  });
  const [value] = state;
  useLayoutEffect(() => {
    if (!panel) { return; }
    panel.values.set(key, value);
    panel.changed?.();
    return () => { panel.values.delete(key); panel.changed?.(); };
  }, [panel, key, value]);
  return state;
}
