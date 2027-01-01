import type { ReactNode } from "react";
import { Rsx } from "../instruments/Rsx";
import { desktop } from "./ipc";
import type { Target } from "./layout";

export interface Tab {
  id: string; name: string; modified: boolean;
  icon?: ReactNode; onClose?: () => void; busy?: boolean;
}
export interface Preview { id: string; x: number; y: number; target?: Target; outside: boolean }
export interface Popup { id: string; x: number; y: number }


type TabCommand = { SelectCommand: string } | { CloseCommand: string } | { MenuCommand: Popup } |
  { DetachCommand: string } | { PreviewEvent: Preview } | { DropCommand: Preview } | "CancelCommand";

interface Props {
  tabs: Tab[]; selected: string; primary: boolean; disabled: boolean;
  onSelect: (id: string) => void; closePython: () => void;
  preview: (drag?: Preview) => void; drop: (drag: Preview) => void; menu: (state: Popup) => void;
  children?: ReactNode;
}

export function TabStrip({ tabs, selected, primary, disabled, onSelect, closePython, preview, drop, menu, children }: Props) {
  const slots: Record<string, ReactNode> = { trail: children };
  const items = tabs.map(({ id, name, modified, icon, onClose, busy }) => {
    if (icon != null) { slots["icon-" + id] = icon; }
    return { id, name, modified, busy, icon: icon != null, close: !!onClose };
  });
  function send(command: TabCommand) {
    if (command === "CancelCommand") { preview(); }
    else if ("SelectCommand" in command) { onSelect(command.SelectCommand); }
    else if ("CloseCommand" in command) {
      if (command.CloseCommand === "python") { closePython(); }
      else { tabs.find(t => t.id === command.CloseCommand)?.onClose?.(); }
    }
    else if ("MenuCommand" in command) { menu(command.MenuCommand); }
    else if ("PreviewEvent" in command) { preview(command.PreviewEvent); }
    else if ("DropCommand" in command) { preview(); drop(command.DropCommand); }
    else { drop({ id: command.DetachCommand, outside: true, x: 0, y: 0 }); }
  }
  return <Rsx view="DocumentStrip" snapshot={{ tabs: items, selected, primary, desktop, disabled }} slots={slots} send={send} />;
}
