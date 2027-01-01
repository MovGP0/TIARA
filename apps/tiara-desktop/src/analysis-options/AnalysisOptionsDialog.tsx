import { useLayoutEffect, useRef, useState } from "react";
import { Rsx } from "../instruments/Rsx";
import { handleHelpKey, trapFocus } from "../shared/modal";
import type { Folder, AnalysisOptionsAction, AnalysisOptionsInfo, AnalysisOptionsReply } from "./types";
import "./analysis-options.css";

interface Props
{
  initial: AnalysisOptionsInfo;
  onAction: (action: AnalysisOptionsAction) => Promise<AnalysisOptionsReply>;
  onFolder: (session: string, folder: Folder) => Promise<AnalysisOptionsReply>;
  onHelp: (session: string) => Promise<void>;
  onClose: () => void;
}

type OptionsCommand = AnalysisOptionsAction
  | { type: "folder"; session: string; folder: Folder }
  | { type: "help"; session: string }
  | { type: "mount"; id: string };

export function AnalysisOptionsDialog({ initial, onAction, onFolder, onHelp, onClose }: Props)
{
  const [info, setInfo] = useState(initial);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const running = useRef(false);
  const host = useRef<HTMLDivElement>(null);
  const dialogs = useRef(new Map<string, HTMLDialogElement>());
  function close(id: string) {
    dialogs.current.get(id)?.close();
    dialogs.current.delete(id);
  }
  useLayoutEffect(() => () => close("hdl-library-manager"), [info.advanced?.manager?.session]);
  useLayoutEffect(() => () => close("advanced-options"), [info.advanced?.session]);
  useLayoutEffect(() => () => close("analysis-options"), [info.session]);

  async function send(command: OptionsCommand)
  {
    if (command.type === "mount") {
      const dialog = host.current?.querySelector<HTMLDialogElement>("#" + command.id);
      if (!dialog || dialog.open) { return; }
      dialogs.current.set(command.id, dialog);
      dialog.oncancel = event => {
        event.preventDefault();
        dialog.querySelector<HTMLButtonElement>("[data-cancel]")?.click();
      };
      dialog.showModal();
      dialog.querySelector<HTMLElement>('input:not([type="checkbox"]), select')?.focus();
      return;
    }
    if (command.type === "help") {
      try { await onHelp(command.session); }
      catch (reason) { setError(String(reason)); }
      return;
    }
    if (running.current) { return; }
    running.current = true; setBusy(true); setError("");
    try {
      const reply = command.type === "folder" ? await onFolder(command.session, command.folder) : await onAction(command);
      if (reply.info) { setInfo(reply.info); }
      else { onClose(); }
    } catch (reason) {
      if (command.type === "cancel" || command.type === "advancedCancel") { onClose(); }
      else { setError(String(reason)); }
    } finally { running.current = false; setBusy(false); }
  }

  return <div ref={host} style={{ display: "contents" }} onKeyDown={event => {
    const dialog = event.target instanceof Element ? event.target.closest("dialog") : null;
    if (!dialog) { return; }
    event.stopPropagation();
    trapFocus(event, dialog);
    handleHelpKey(event, () => dialog.querySelector<HTMLButtonElement>("[data-help]")?.click());
    if (event.key === "F5" || ((event.ctrlKey || event.metaKey) && ["n", "o", "s"].includes(event.key.toLowerCase()))) {
      event.preventDefault();
    }
  }}>
    <Rsx key={info.session} view="AnalysisOptionsDialog" snapshot={{ info, busy, error }} send={send} />
  </div>;
}
