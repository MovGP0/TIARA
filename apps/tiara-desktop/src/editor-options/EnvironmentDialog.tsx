import { useEffect, useId, useState } from "react";
import { editorFolderAction, readEditorFolders, type EditorFolder } from "../bridge";
import { Icon } from "../Icon";
import { trapFocus, useModal } from "../shared/modal";
import "./environment.css";

const rows = [
  ["settings", "Settings folder"],
  ["privateCatalog", "Private catalog folder"],
  ["sharedCatalog", "Shared catalog folder"],
  ["temporary", "Temporary folder"],
] as const;

export function EnvironmentDialog({ onClose }: { onClose: () => void })
{
  const title = useId();
  const dialog = useModal("footer button");
  const [paths, setPaths] = useState<Record<EditorFolder, string> | null>(null);
  const [menu, setMenu] = useState<EditorFolder | null>(null);
  const [error, setError] = useState("");
  const [status, setStatus] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let current = true;
    void readEditorFolders().then(value => { if (current) { setPaths(value); } })
      .catch(reason => { if (current) { setError(String(reason)); } });
    return () => { current = false; };
  }, []);

  function dismissMenu()
  {
    dialog.current?.querySelector<HTMLElement>(`[data-folder="${menu}"]`)?.focus();
    setMenu(null);
  }

  async function act(folder: EditorFolder, action: "open" | "copy")
  {
    if (menu) { dismissMenu(); }
    if (!paths?.[folder] || busy) { return; }
    setBusy(true);
    setError("");
    setStatus("");
    try
    {
      await editorFolderAction(folder, action);
      if (action === "copy") { setStatus("Path copied"); }
    }
    catch (reason) { setError(String(reason)); }
    finally { setBusy(false); }
  }

  return <dialog ref={dialog} className="workbench-dialog environment-dialog" aria-labelledby={title} aria-modal="true"
    onCancel={event => { event.preventDefault(); if (menu) { dismissMenu(); } else { onClose(); } }}
    onKeyDown={event => {
      event.stopPropagation();
      if (event.key === "Escape" && menu) { event.preventDefault(); dismissMenu(); }
      trapFocus(event, event.currentTarget);
    }}>
    <header><h2 id={title}>Environment Variables</h2>
      <button type="button" aria-label="Close Environment Variables" onClick={onClose}>×</button></header>
    <div className="environment-body">
      <p>Double-click a path to open its folder. Right-click to copy the path.</p>
      {paths ? <table aria-label="Application folders">
        <thead><tr><th>Folder</th><th>Path</th><th>Actions</th></tr></thead>
        <tbody>{rows.map(([folder, label]) => {
          const value = paths[folder];
          return <tr key={folder}>
            <th scope="row">{label}</th>
            <td data-folder={folder} tabIndex={value ? 0 : undefined}
              onDoubleClick={() => void act(folder, "open")}
              onContextMenu={event => { event.preventDefault(); if (value) { setMenu(folder); } }}
              onKeyDown={event => {
                if (event.target !== event.currentTarget) { return; }
                if (event.key === "Enter") { event.preventDefault(); void act(folder, "open"); }
                if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "c") {
                  event.preventDefault(); void act(folder, "copy");
                }
                if (event.key === "ContextMenu" || (event.shiftKey && event.key === "F10")) {
                  event.preventDefault(); setMenu(folder);
                }
              }}>
              {value}
              {menu === folder && <div role="menu" aria-label={label}>
                <button type="button" role="menuitem" autoFocus onBlur={() => setMenu(null)}
                  onClick={() => void act(folder, "copy")}>Copy as text</button>
              </div>}
            </td>
            <td>{(["copy", "open"] as const).map(action => {
              const name = `${action === "copy" ? "Copy" : "Open"} ${label.toLowerCase()}${action === "copy" ? " path" : ""}`;
              return <button type="button" key={action} aria-label={name} title={name} disabled={!value || busy}
                onClick={() => void act(folder, action)}><Icon name={action} /></button>;
            })}</td>
          </tr>;
        })}</tbody>
      </table> : !error && <p role="status">Reading folders…</p>}
      {error && <div role="alert" className="dialog-error">{error}</div>}
    </div>
    <footer><span role="status">{status}</span><span className="toolbar-spacer" />
      <button type="button" className="primary" onClick={onClose}>Close</button></footer>
  </dialog>;
}
