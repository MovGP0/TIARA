import { useId } from "react";
import { Rsx } from "../Rsx";
import type { ScopeSettings } from "../scopeTypes";
import type { ScopeView } from "../scopeView";

interface Props {
  settings: ScopeSettings;
  selected: number;
  xy?: ScopeView["xy"];
  disabled: boolean;
  change: (settings: ScopeSettings) => void;
}

export function ScopeControls({ change, ...snapshot }: Props)
{
  const id = useId();
  return <Rsx view="ScopeControls" snapshot={{ id, ...snapshot }} send={change} />;
}
