import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { ComponentBarSession } from "../wasm.ts";
import { openWebsite } from "../bridge";
import { Icon } from "../Icon";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import { ItemFields } from "./ItemFields";
import { RegistryTree } from "./RegistryTree";
import type { Action, Item, Reply, Request, View } from "./types";
import "./component-bar.css";

interface Props
{
  initial: View;
  onAction: (action: Action) => Promise<Reply>;
  onClose: () => void;
}

type EditorEvent =
  | { type: "apply" | "cancel" | "save" | "browse" | "remove" | "confirm" | "dismiss" }
  | { type: "create" | "deleteFile" | "reset" | "defaults" | "addGroup" | "add" | "duplicate" | "revert" }
  | { type: "move"; up: boolean }
  | { type: "icons"; value: boolean }
  | { type: "name"; value: string }
  | { type: "pick" | "select"; id: number }
  | { type: "edit"; item: Item }
  | { type: "response"; view: View }
  | { type: "failure" | "error"; message: string };

interface EditorResponse
{
  snapshot: { view: View; editing: boolean; showIcons: boolean; selected: number | null };
  fields: Item | null;
  locked: boolean;
  status: string;
  error: string;
  confirmation: { title: string; message: string } | null;
  request: Request | null;
}

export function ComponentBarEditor({ initial, onAction, onClose }: Props)
{
  const session = useRef<ComponentBarSession | null>(null);
  const running = useRef(false);
  const [state, setState] = useState<EditorResponse>();
  const [loadError, setLoadError] = useState("");
  const host = useRef<HTMLDivElement>(null);
  const first = useRef(initial);

  async function dispatch(event: EditorEvent)
  {
    const current = session.current;
    if (!current) { return; }
    const result: EditorResponse = JSON.parse(current.dispatch(JSON.stringify(event)));
    setState(result);
    if (!result.request || running.current) { return; }
    running.current = true;
    const { session: token, revision } = result.snapshot.view;
    try
    {
      const reply = await onAction({ ...result.request, session: token, revision });
      if (current !== session.current) { return; }
      if (reply.type === "dialog") { void dispatch({ type: "response", view: reply.view }); }
      else { onClose(); }
    }
    catch (why)
    {
      if (current === session.current) { void dispatch({ type: "failure", message: String(why) }); }
    }
    finally { running.current = false; }
  }

  const latest = useRef(dispatch);
  latest.current = dispatch;
  useEffect(() =>
  {
    let active = true;
    const fail = (why: unknown) =>
    {
      if (!active) { return; }
      if (session.current) { void latest.current({ type: "error", message: String(why) }); }
      else { setLoadError(String(why)); }
    };
    try {
      const current = new ComponentBarSession(JSON.stringify(first.current));
      session.current = current;
      setState(JSON.parse(current.dispatch(undefined)));
    } catch (reason) { fail(reason); }
    const unsubscribe = listen("tiara:component-bar-close-before-exit", () =>
    {
      if (active) { void latest.current({ type: "cancel" }); }
    }).catch(fail);
    return () =>
    {
      active = false;
      session.current?.free();
      session.current = null;
      void unsubscribe.then(stop => stop?.());
    };
  }, []);

  useEffect(() =>
  {
    const root = host.current!;
    const dialog = root.closest("dialog");
    const previous = document.activeElement;
    const observer = new MutationObserver(() =>
    {
      const target = root.querySelector<HTMLElement>(first.current.active === null
        ? ".bar-new-file" : '[aria-selected="true"][role="treeitem"]');
      if (!target) { return; }
      if (document.activeElement === previous || document.activeElement === dialog) { target.focus(); }
      observer.disconnect();
    });
    observer.observe(root, { subtree: true, childList: true });
    return () => observer.disconnect();
  }, []);

  const { snapshot, confirmation } = state ?? {};
  const view = snapshot?.view;
  return <>
    <Dialog title="Component Bar Editor" className="component-bar-editor" busy={!!state?.request}
      error={state?.error || loadError} submitDisabled={!snapshot || snapshot.editing}
      onSubmit={() => void dispatch({ type: "save" })}
      onCancel={() => session.current ? void dispatch({ type: "cancel" }) : onClose()}
      helpAvailable onHelp={() => void openWebsite("wiki").catch(why => dispatch({ type: "error", message: String(why) }))}
      onKeyDown={event =>
      {
        if (!state?.request && snapshot?.editing && event.key === "Enter" && event.target instanceof HTMLInputElement && !event.nativeEvent.isComposing)
        {
          event.preventDefault();
          void dispatch({ type: "apply" });
        }
      }}
      actions={<span className="bar-state">{state?.status}</span>}>
      <div ref={host} style={{ display: "contents" }}>
        {state && snapshot && view && <Rsx<EditorEvent> view="ComponentBarEditor" snapshot={snapshot}
          send={event => void dispatch(event)}
          slots={{
            open: <Icon name="open" />, circuit: <Icon name="circuit" />, copy: <Icon name="copy" />,
            tree: <RegistryTree key={view.active} rows={view.rows} selected={view.rows.find(row => row.id === snapshot.selected)}
              disabled={snapshot.editing} showIcons={snapshot.showIcons}
              onSelect={id => void dispatch({ type: "pick", id })} onDelete={() => void dispatch({ type: "remove" })} />,
            fields: state.fields && <ItemFields item={state.fields} view={view} readOnly={state.locked}
              onChange={item => void dispatch({ type: "edit", item })} onBrowse={() => void dispatch({ type: "browse" })} />,
          }} />}
      </div>
    </Dialog>
    {confirmation && <Dialog title={confirmation.title} className="component-bar-confirm" busy={false} error="" showHelp={false}
      helpAvailable={false} initialFocus="footer button:not(.primary)" submitLabel="Yes" cancelLabel="No"
      onSubmit={() => void dispatch({ type: "confirm" })} onCancel={() => void dispatch({ type: "dismiss" })}>
      {confirmation.message}
    </Dialog>}
  </>;
}
