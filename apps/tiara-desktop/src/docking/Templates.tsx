import { useLayoutEffect, useRef, useState } from "react";
import { native, schematicTemplates, type CircuitTemplate, type TemplateAction } from "../bridge";
import { paths } from "../Icon";
import { Rsx } from "../instruments/Rsx";
import type { Snapshot } from "../types";
import { TemplateSession } from "../wasm.ts";
import { ToolPanel, type ToolDock } from "./ToolWindows";
import { createPreviewQueue, TemplatePreview } from "./TemplatePreview";
import "./templates.css";

interface Props {
  dock: ToolDock; document: Snapshot; editable: boolean; place: (id: string) => Promise<void>;
  edit: (entry: CircuitTemplate) => Promise<void>; editing?: CircuitTemplate; saved: (entry: CircuitTemplate) => void;
}
type View = { items: CircuitTemplate[]; busy: boolean; access: { canEdit: boolean } };
type Command = { type: "request"; token: number; action: TemplateAction } |
  { type: "edit"; token: number; item: CircuitTemplate } | { type: "place"; id: string } |
  { type: "saved"; item: CircuitTemplate };

export function Templates({ dock, document: sheet, editable, place, edit, editing, saved }: Props) {
  const [queue] = useState(createPreviewQueue);
  const [view, update] = useState<View>();
  const session = useRef<TemplateSession | null>(null);
  useLayoutEffect(() => {
    session.current = new TemplateSession();
    return () => { session.current?.free(); session.current = null; };
  }, []);

  async function dispatch(message: unknown) {
    const current = session.current;
    if (!current) return;
    const { view, command }: { view: View; command: Command | null } = JSON.parse(current.dispatch(JSON.stringify(message)));
    update(view);
    if (!command) return;
    if (command.type === "saved") return saved(command.item);
    if (command.type === "place") return place(command.id);
    const { token } = command;
    const reply = (result: unknown) => { if (current === session.current) void dispatch(result); };
    try {
      if (command.type === "edit") {
        await edit(command.item);
        reply({ type: "edited", token });
      } else {
        const { templates, updated } = await schematicTemplates(command.action);
        reply({ type: "completed", token, templates, updated });
      }
    } catch (why) { reply({ type: "failed", token, error: String(why) }); }
  }

  useLayoutEffect(() => {
    void dispatch({ type: "sheet", sheet: {
      visible: dock.visible, native, editable, owner: sheet.interactiveOwner, editing,
      format: sheet.format === "tsc" ? "tsc" : "tsm", selected: sheet.selected,
      parts: sheet.parts.map(part => part.id), wires: sheet.wires.map(wire => wire.id),
    } });
  }, [dock.visible, sheet, editable, editing]);
  const send = (event: unknown) => void dispatch({ type: "input", event });
  return <ToolPanel dock={dock}>
    {view && <Rsx view="SchematicTemplateList" snapshot={{ view, search: paths.search, save: paths.save }} send={send}
      slots={Object.fromEntries(view.items.map(item => ["preview-" + item.id,
        <TemplatePreview key={item.id} item={item} queue={queue} busy={view.busy} canEdit={view.access.canEdit}
          edit={() => send({ type: "edit", id: item.id })} />]))} />}
  </ToolPanel>;
}
