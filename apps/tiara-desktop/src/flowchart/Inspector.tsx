import { Rsx } from "../instruments/Rsx";
import type { FlowAction, FlowBlock, FlowView } from "./bridge";
import { description, fields, names, type Fields } from "./blocks";

interface Props {
  block: FlowBlock;
  view: FlowView;
  draft: Fields | null;
  edit: (draft: Fields | null) => void;
  busy: boolean;
  propertiesOnly: boolean;
  run: (action?: FlowAction) => void;
}

export function Inspector({ block, view, draft, edit, busy, propertiesOnly, run }: Props) {
  type InspectorCommand = { type: "edit"; draft: Fields | null } | { type: "apply" }
    | Extract<FlowAction, { type: "connect" | "disconnect" | "delete" }>;
  return <Rsx<InspectorCommand> view="FlowInspector"
    snapshot={{ id: block.id, kind: block.kind, label: block.label, title: names[block.kind], spec: block.spec?.kind,
      saved: fields(block), draft, busy, propertiesOnly, target: view.target,
      blocks: view.blocks.map(item => ({ id: item.id, kind: item.kind, description: description(item) })),
      outputs: view.connections.filter(edge => edge.source === block.id).map(({ branch, destination }) => ({ branch, destination })) }}
    send={command => {
      if (command.type === "edit") edit(command.draft);
      else if (command.type === "apply") run();
      else run(command);
    }} />;
}
