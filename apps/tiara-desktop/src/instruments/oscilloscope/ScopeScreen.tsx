import type { ViewProps } from "./ScopeMath";
import { standardScreen } from "../scopeProjection";
import type { ScopeView } from "../scopeView";
import { useScopeSession } from "../scopeSession";
import { Rsx } from "../Rsx";

type ScreenResponse = { clear: boolean; changes: Partial<ScopeView> };

export function ScreenTools({ view, edit, roll, segments }: ViewProps & { roll: boolean; segments: boolean })
{
  const session = useScopeSession();
  return <Rsx view="ScopeScreen" snapshot={{
    screen: view.screen, xy: view.xy, roll, segments, height: standardScreen.height,
  }} send={({ clear, changes }: ScreenResponse) => {
    if (clear) { session.generation++; }
    edit(changes);
  }} />;
}
