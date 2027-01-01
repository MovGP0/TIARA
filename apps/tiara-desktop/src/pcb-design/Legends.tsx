import { memo, useRef, useState } from "react";
import { Dialog } from "../shared/Dialog";
import { Rsx } from "../instruments/Rsx";
import type { Layout, Legend, LegendLayer } from "./types";
import "./legends.css";

export interface TextDraft { index: number | null; legend: Legend }
export type Visibility = Record<LegendLayer, boolean>;
export const allVisible: Visibility = { frontSilk: true, backSilk: true, frontAssembly: true, backAssembly: true };

export const labels: Record<LegendLayer, string> = {
  frontSilk: "Front silkscreen", backSilk: "Back silkscreen",
  frontAssembly: "Front assembly", backAssembly: "Back assembly",
};
export const textLayers = Object.keys(labels) as LegendLayer[];

interface EditProps
{
  layout: Layout;
  draft: TextDraft;
  error: string;
  busy: boolean;
  onPlace: (item: TextDraft) => void;
  onSave: (item: TextDraft) => void;
  onCancel: () => void;
}

interface EditorStatus { disabled: boolean; error: string; label: string }
type EditorCommand = { status: EditorStatus } | { save: Legend } | { place: Legend };

export function LegendDialog(props: EditProps)
{
  return <Editor key={JSON.stringify(props.draft)} {...props} />;
}

function Editor({ layout, draft, busy, error, onPlace, onSave, onCancel }: EditProps)
{
  const { index } = draft;
  const [request, submit] = useState(0);
  const [status, setStatus] = useState<EditorStatus>({ disabled: true, error: "", label: "OK" });
  function dispatch(command: EditorCommand)
  {
    if ("status" in command) { return setStatus(command.status); }
    if (busy) { return; }
    if ("save" in command) { onSave({ index, legend: command.save }); }
    else { onPlace({ index, legend: command.place }); }
  }
  return <Dialog title={index === null ? "Add board text" : "Edit board text"} className="pcb-text-dialog" busy={busy}
    onCancel={onCancel} error={status.error} initialFocus='[aria-label="Text"]'
    onSubmit={() => submit(value => value + 1)} submitLabel={status.label}
    submitDisabled={status.disabled} showHelp={false} helpAvailable={false}
    onKeyDown={event => { if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "p") { event.preventDefault(); } }}>
    <Rsx view="PcbLegendEditor" send={dispatch} snapshot={{
      ...draft, width: layout.width, height: layout.height, labels, busy, error, request,
    }} />
  </Dialog>;
}

interface Controls
{
  visible: Visibility;
  current?: number;
  placing?: TextDraft;
  select: (index?: number) => void;
  edit: (draft: TextDraft) => void;
}

interface InspectorProps extends Controls
{
  legends: Legend[];
  show: (layer: LegendLayer, checked: boolean) => void;
  remove: (index: number) => void;
  move: (draft: TextDraft) => void;
}

type LegendCommand = { type: "select"; index: number | null } | { type: "edit" | "move" | "remove"; index: number }
  | { type: "show"; layer: LegendLayer; checked: boolean } | { type: "scroll" };

function controls({ legends, select, edit }: Controls & { legends: Legend[] }, command: LegendCommand)
{
  if (command.type === "select") { select(command.index ?? undefined); }
  if (command.type === "edit") { edit({ index: command.index, legend: legends[command.index] }); }
}

export function LegendInspector(props: InspectorProps)
{
  const { legends, visible, current, move, remove, show } = props;
  const host = useRef<HTMLDivElement>(null);
  function dispatch(command: LegendCommand)
  {
    switch (command.type) {
      case "scroll": return host.current?.querySelector("section")?.scrollIntoView({ block: "nearest" });
      case "show": return show(command.layer, command.checked);
      case "remove": return remove(command.index);
      case "move": return move({ index: command.index, legend: legends[command.index] });
      default: return controls(props, command);
    }
  }
  return <div ref={host} style={{ display: "contents" }}>
    <Rsx view="PcbLegendInspector" snapshot={{ legends, visible, current, labels }} send={dispatch} />
  </div>;
}

export function LegendPlacement({ draft, edit, cancel }: {
  draft: TextDraft; edit: (draft: TextDraft) => void; cancel: () => void;
})
{
  return <Rsx view="PcbLegendPlacement" snapshot={{ legend: draft.legend, labels }}
    send={(command: "edit" | "cancel") => command === "edit" ? edit(draft) : cancel()} />;
}

export interface CanvasText extends Controls
{
  legends: Legend[];
  enabled: boolean;
}

export const LegendObjects = memo(function LegendObjects(props: CanvasText)
{
  const { legends, visible, current, enabled, placing } = props;
  return <Rsx svg view="PcbLegendObjects" snapshot={{ legends, visible, current, enabled, placing: placing?.index, labels }}
    send={(command: LegendCommand) => controls(props, command)} />;
});
