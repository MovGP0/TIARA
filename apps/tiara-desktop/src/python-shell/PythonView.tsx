import { python_shortcut } from "../wasm.ts";
import { useEffect, useEffectEvent, useLayoutEffect, useState } from "react";
import { createPortal } from "react-dom";
import { MenuBar, type Menu } from "../MenuBar";
import { Rsx } from "../instruments/Rsx";
import { EditorSettings } from "./EditorSettings";
import { TerminalSplit } from "./TerminalSplit";
import { Dialog } from "../shared/Dialog";
import { trapFocus, useModal } from "../shared/modal";
import { ScriptEditor } from "./ScriptEditor";
import type { ShellAction, ShellView } from "./types";
import "./python-shell.css";

function ResultViewer({ image, onClose }: { image: string; onClose: () => void })
{
  const viewer = useModal("button");
  return <dialog ref={viewer} className="workbench-dialog py-image" aria-label="PyImage.png"
    onCancel={event => { event.preventDefault(); event.stopPropagation(); onClose(); }}
    onKeyDown={event => { event.stopPropagation(); trapFocus(event, viewer.current!); }}>
    <header><h2>PyImage.png</h2><button type="button" aria-label="Close image" onClick={onClose}>×</button></header>
    <img src={image} alt="Python result" />
  </dialog>;
}

interface Props {
  state: ShellView;
  send: (action: ShellAction) => void;
  active: boolean;
  focused: boolean;
  menu: HTMLElement | null;
  onClose: () => void;
  floating?: boolean;
}

type ViewCommand = ShellAction | { type: "settings" | "enlarge" | "close" } | { type: "copy"; value: string };
type MenuResponse = { type: "menus"; value: { label: string; items: {
  label: string; shortcut?: string; disabled: boolean; checked?: boolean; command: ViewCommand;
}[] }[] };

export function PythonView({ state, send, active, focused, menu, onClose, floating = false }: Props)
{
  const { mode, path, source, dirty, generation, font, version, interpreter, expanded, height,
    history, input, image, error, pending, confirm, oversized, editable, updating } = state;
  const [dialog, setDialog] = useState<"settings" | "image" | null>(null);
  const [menus, setMenus] = useState<MenuResponse["value"]>([]);
  const [element, setElement] = useState<HTMLDivElement | null>(null);

  // The slot and the editor may mount after activation. Preserve the focus of
  // a terminal click that also activated this split.
  useLayoutEffect(() => {
    if (!active || !focused || !element) { return; }
    function focus() {
      const pane = element?.closest(".python-shell");
      if (!pane || pane.hasAttribute("hidden")) { return false; }
      if (!pane.contains(document.activeElement)) {
        const editor = pane.querySelector<HTMLTextAreaElement>(".py-code textarea");
        if (!editor) { return false; }
        editor.focus();
      }
      return true;
    }
    if (focus()) { return; }
    const observer = new MutationObserver(() => { if (focus()) { observer.disconnect(); } });
    observer.observe(element.closest(".python-shell") ?? element, {
      attributes: true, attributeFilter: ["hidden"], subtree: true, childList: true,
    });
    return () => observer.disconnect();
  }, [active, focused, generation, element]);

  function dispatch(command: ViewCommand | MenuResponse)
  {
    switch (command.type) {
      case "menus": return setMenus(command.value);
      case "settings": return setDialog("settings");
      case "enlarge": return setDialog("image");
      case "close": return onClose();
      case "copy":
        if (!navigator.clipboard) {
          return send({ type: "error", value: "Clipboard unavailable. Press Ctrl+C to copy the selection." });
        }
        void navigator.clipboard.writeText(command.value).catch(reason => send({ type: "error", value: String(reason) }));
        return;
      default: return send(command);
    }
  }

  const shortcut = useEffectEvent((event: KeyboardEvent) => {
    if (!active || !focused || document.querySelector("dialog[open]")) return;
    const command = python_shortcut(event, !!pending);
    if (command) dispatch(JSON.parse(command));
  });
  useEffect(() => {
    const listener = (event: KeyboardEvent) => shortcut(event);
    // Nested RSX roots isolate bubbling keyboard events at each slot.
    // Intercept shell shortcuts before the editor or terminal boundary.
    window.addEventListener("keydown", listener, true);
    return () => window.removeEventListener("keydown", listener, true);
  }, []);

  const entries: Menu[] = menus.map(group => ({
    label: group.label,
    items: group.items.map(({ command, ...item }) => ({ ...item, run: () => dispatch(command) })),
  }));
  const bar = entries.length ? <MenuBar menus={entries} /> : null;
  return <>
    {active && focused && menu && createPortal(bar, menu)}
    <Rsx view="PythonView" send={dispatch} snapshot={{
      active, floating, inline: !menu, mode, source, expanded, pending, oversized, editable, updating, interpreter, version, error,
    }} slots={{
      menu: bar,
      split: <div className="py-split" ref={setElement}>
        <ScriptEditor key={generation} language={mode === "normal" ? "python" : undefined} font={font}
          filename={path} dirty={dirty} value={source} onChange={value => send({ type: "source", value })} busy={!!pending} />
        <TerminalSplit expanded={expanded} height={height} onResize={value => send({ type: "height", value })}>
          <Rsx view="PythonTerminal" send={dispatch} snapshot={{ active, expanded, font, history, input, image, pending }} />
        </TerminalSplit>
      </div>,
      dialogs: <>
        {dialog === "settings" && <EditorSettings font={font} onApply={value => send({ type: "font", value })} onClose={() => setDialog(null)} />}
        {confirm && <Dialog title="Discard unsaved changes?" busy={false} showHelp={false} helpAvailable={false}
          initialFocus="footer button:not(.primary)" submitLabel="Discard changes" onCancel={() => send({ type: "confirm", value: false })}
          onSubmit={() => send({ type: "confirm", value: true })} error="">
          <p>Changes to {path} will be lost. Cancel to save them first.</p>
        </Dialog>}
        {dialog === "image" && <ResultViewer image={image} onClose={() => setDialog(null)} />}
      </>,
    }} />
  </>;
}
