import { can_start_interactive, can_stop_interactive, interactive_mode_state } from "../wasm.ts";
import type { InteractiveMode, InteractiveView } from "./types";

type Availability = (view: InteractiveView, owner: string | undefined, available: boolean) => boolean;
export const canStartInteractive: Availability = can_start_interactive;
export const canStopInteractive: Availability = can_stop_interactive;
export const interactiveModeState: (
  view: InteractiveView, owner: string | undefined, available: boolean, mode: InteractiveMode
) => { disabled: boolean; checked: boolean } = interactive_mode_state;
