import { useEffect, useId, useRef, useState } from "react";
import { Rsx } from "../instruments/Rsx";
import type { ExplorerAction, ExplorerInfo, ExplorerReply } from "./types";
import { useExplorerLayout } from "./useExplorerLayout";
import "./component-explorer.css";

interface Props
{
  initial: ExplorerInfo;
  activation: number;
  revision: string;
  blocked: boolean;
  onAction: (action: ExplorerAction) => Promise<ExplorerReply>;
  onClose: () => void;
  onFocusSheet: () => void;
}

type Command =
  | { type: "RequestCommand"; action: ExplorerAction; id: number }
  | { type: "FocusSearchCommand" | "FocusSheetCommand" | "ScrollCommand" }
  | { type: "FocusRowCommand"; index: number }
  | { type: "DockCommand"; side: ReturnType<typeof useExplorerLayout>["dock"] };

interface Response { info: ExplorerInfo; response: number; reveal: boolean; error?: string }

export function ComponentExplorerWindow({ initial, activation, revision, blocked, onAction, onClose, onFocusSheet }: Props)
{
  const title = useId();
  const panel = useRef<HTMLElement>(null);
  const layout = useExplorerLayout();
  const [reply, setReply] = useState<Response>({ info: initial, response: 0, reveal: false });
  // The revision contains the full sheet. Only its changes matter to the request queue.
  const [change, setChange] = useState(0);
  const previous = useRef(revision);
  useEffect(() => {
    if (previous.current !== revision) {
      previous.current = revision;
      setChange(value => value + 1);
    }
  }, [revision]);

  async function request(action: ExplorerAction, response: number)
  {
    try {
      const result = await onAction(action);
      if (!panel.current) { return; }
      if (!result.info) { onClose(); return; }
      setReply({ info: result.info, response, reveal: !!result.document });
    } catch (reason) {
      if (!panel.current) { return; }
      if (action.type === "close") { onClose(); return; }
      setReply(current => ({ info: current.info, response, reveal: false, error: String(reason) }));
    }
  }

  function dispatch(command: Command)
  {
    const host = panel.current;
    if (!host) { return; }
    switch (command.type) {
      case "RequestCommand": return request(command.action, command.id);
      case "DockCommand": return layout.choose(command.side);
      case "FocusSheetCommand": return onFocusSheet();
      case "FocusSearchCommand": {
        const input = host.querySelector("input");
        input?.focus();
        input?.select();
        return;
      }
      case "FocusRowCommand": return host.querySelectorAll<HTMLButtonElement>('[role="treeitem"]')[command.index]?.focus();
      case "ScrollCommand":
        return host.querySelector('[role="treeitem"][aria-selected="true"]')?.scrollIntoView({ block: "nearest" });
    }
  }

  // The shared layout hook captures the pointer on its handle, including during re-docking.
  const { onPointerDown: move, ...pointer } = layout.pointer("move");
  return <section ref={panel} data-dock={layout.dock} data-drop={layout.preview} className="component-explorer-window island"
    role="dialog" aria-modal="false" aria-labelledby={title} style={layout.style} {...pointer}
    onPointerDown={event => {
      const handle = (event.target as Element).closest<HTMLElement>("header,.component-explorer-resize");
      if (!handle) { return; }
      const start = handle.tagName === "HEADER" ? move : layout.pointer("resize").onPointerDown;
      start({ ...event, currentTarget: handle, preventDefault: () => event.preventDefault() });
    }}
    onDoubleClick={event => {
      const target = event.target as Element;
      if (layout.canDock && target.closest("header") && !target.closest("button")) {
        layout.choose(layout.dock === "floating" ? "left" : "floating");
      }
    }}
    onKeyDown={event => {
      event.stopPropagation();
      if ((event.target as Element).matches(".component-explorer-resize")) { layout.resizeKey(event); }
      if (event.key === "F5" || ((event.ctrlKey || event.metaKey) && ["n", "o", "s"].includes(event.key.toLowerCase()))) {
        event.preventDefault();
      }
    }}>
    <Rsx view="ComponentExplorerWindow" send={dispatch} snapshot={{
      ...reply, blocked, activation, revision: change,
      layout: { title, dock: layout.dock, canDock: layout.canDock, width: layout.style.width,
        minimum: layout.minimum, maximum: layout.maximum },
    }} />
  </section>;
}
