import { ToolDisplay, ToolProjection, tool_control_actions } from "../wasm.ts";

// The host owns React state, acquisition and hardware. Project only the selected
// subtree. Stable node identities let the receiving view retain focus and scroll.
type ElementView = {
  key: number; tag: string; svg: boolean; attrs: Record<string, string>; children: NodeView[];
  value?: string; checked?: boolean; pixels?: string;
};
type NodeView = string | ElementView;
export type InstrumentView = { title: string; nodes: NodeView[]; paused: boolean };

type ControlAction = "pointerdown" | "pointermove" | "pointerup" | "pointercancel" |
  "click" | "input" | "change" | "focusout" | "keydown" | "resize";

export type InstrumentControl = {
  key: number; action: ControlAction;
  value?: string; code?: string; x?: number; y?: number;
};

export function project(root: HTMLElement) {
  const projection = new ToolProjection(root);
  return {
    snapshot: (): InstrumentView => JSON.parse(projection.snapshot()),
    control: (command: InstrumentControl) => projection.control(JSON.stringify(command)),
    stop: () => projection.free(),
  };
}

export function display(root: HTMLElement, send: (control: InstrumentControl) => void) {
  const view = new ToolDisplay(root);
  const events = new AbortController();
  const dispatch = (json?: string) => {
    if (json) { send(JSON.parse(json)); }
  };
  const size = new ResizeObserver(() => dispatch(view.resize()));
  size.observe(root);
  const actions: ControlAction[] = JSON.parse(tool_control_actions());
  for (const action of actions) {
    root.addEventListener(action, event => dispatch(view.forward(event)), { signal: events.signal });
  }
  return {
    update: (snapshot: InstrumentView) => view.update(JSON.stringify(snapshot.nodes)),
    stop: () => { size.disconnect(); events.abort(); view.free(); },
  };
}
