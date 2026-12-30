import { useSyncExternalStore } from "react";
import { preference } from "./shared/preference";

export type Theme = "dark" | "light" | "contrast";

const theme = preference<Theme>("tiara.workbench-theme.v1", value =>
  value === "light" || value === "contrast" ? value : "dark");

export const setTheme = theme.set;

export function useTheme()
{
  return useSyncExternalStore(theme.subscribe, theme.snapshot);
}

const background = (value: string | null) => value === "black" ? "black" : "theme";
const canvases = {
  schematic: preference("tiara.schematic-background.v1", background),
  results: preference("tiara.results-background.v1", background),
};

export function useBlackCanvas(name: keyof typeof canvases)
{
  const store = canvases[name];
  const black = useSyncExternalStore(store.subscribe, store.snapshot) === "black";
  return { black, toggle: () => store.set(black ? "theme" : "black") };
}
