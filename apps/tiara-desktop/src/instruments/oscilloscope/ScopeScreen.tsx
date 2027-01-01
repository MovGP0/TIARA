import type { ViewProps } from "./ScopeMath";
import { type Screen, standardScreen } from "../scopeProjection";
import { type ScopeView } from "../scopeView";
import { useScopeSession } from "../scopeSession";
import { Rsx } from "../Rsx";

export function ScreenTools({ view, edit, roll, segments }: ViewProps & { roll: boolean; segments: boolean })
{
  const { screen } = view;
  const session = useScopeSession();
  const set = (patch: Partial<Screen>) => edit({ screen: { ...screen, ...patch } });
  type Command =
    | { type: "ScreenCommand"; patch: Partial<Screen> }
    | { type: "AxisCommand"; patch: Partial<ScopeView["xy"]> }
    | { type: "RestoreLayoutCommand" | "ClearTrailsCommand" };
  return <Rsx view="ScopeScreen" snapshot={{
    screen, xy: view.xy, roll, segments,
  }} send={(command: Command) => {
    switch (command.type) {
      case "ScreenCommand": return set(command.patch.anchor ? { ...command.patch, pan: 0 } : command.patch);
      case "AxisCommand": return edit({ xy: { ...view.xy, ...command.patch } });
      case "RestoreLayoutCommand":
        return set({ main: true, sideXY: false, mathPane: false, table: false, zoom: 1, height: standardScreen.height });
      case "ClearTrailsCommand": session.generation++; return set({});
    }
  }} />;
}
