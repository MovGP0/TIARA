import { useRef, useState, type ReactNode } from "react";
import { Rsx } from "../instruments/Rsx";
import { handleHelpKey, trapFocus, useModal } from "../shared/modal";
import type { AnalysisModeAction, AnalysisModeInfo, ListCommand, ModeSettings } from "./types";
import "./analysis-mode.css";

interface Props
{
  initial: AnalysisModeInfo;
  onAction: (action: AnalysisModeAction) => Promise<AnalysisModeInfo | null>;
  onHelp: (session: string, revision: number) => Promise<void>;
  onClose: () => void;
}

export function SetupModal({ title, className = "", busy, children, showHelp = true }: {
  title: string; className?: string; busy: boolean; children: ReactNode; showHelp?: boolean;
})
{
  const ref = useModal();
  function press(action: "help" | "cancel")
  {
    if (!busy) { ref.current?.querySelector<HTMLButtonElement>(`[data-action="${action}"]`)?.click(); }
  }
  return <dialog ref={ref} className={`workbench-dialog ${className}`} aria-label={title} aria-busy={busy}
    aria-modal="true" tabIndex={-1} onCancel={event => { event.preventDefault(); press("cancel"); }}
    onKeyDown={event => {
      event.stopPropagation();
      trapFocus(event, event.currentTarget);
      if (showHelp) { handleHelpKey(event, () => press("help")); }
      if (event.key === "F5" || ((event.ctrlKey || event.metaKey) && ["n", "o", "s"].includes(event.key.toLowerCase()))) {
        event.preventDefault();
      }
    }}>{children}</dialog>;
}

type ModeCommand = { type: "accept" | "listOpen"; settings: ModeSettings } | { type: "cancel" } | { type: "help" }
  | { type: "list"; command: ListCommand; edits: string[] };

export function AnalysisModeDialog({ initial, onAction, onHelp, onClose }: Props)
{
  const [info, setInfo] = useState(initial);
  const [accepted, setAccepted] = useState<number | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const running = useRef(false);
  async function send(command: ModeCommand)
  {
    if (running.current) { return; }
    running.current = true; setBusy(true); setError("");
    try {
      const { session, revision } = info;
      if (command.type === "help") { await onHelp(session, revision); return; }
      const reply = await onAction({ ...command, session, revision });
      if (!reply) { onClose(); return; }
      setInfo(reply);
      if (command.type === "list" && command.command === "accept" && !reply.list) {
        setAccepted(reply.revision);
      }
    } catch (reason) { setError(String(reason)); }
    finally { running.current = false; setBusy(false); }
  }
  return <>
    <SetupModal title="Analysis Mode Selection" className="analysis-mode-dialog" busy={busy || !!info.list}>
      <Rsx key={info.session} view="AnalysisModeDialog" snapshot={{ info, accepted, busy, error }} send={send} />
    </SetupModal>
    {info.list && <SetupModal title="Temperature step list" className="temperature-step-list" busy={busy} showHelp={false}>
      <Rsx key={info.session} view="TemperatureList" snapshot={{ rows: info.list, revision: info.revision, busy, error }} send={send} />
    </SetupModal>}
  </>;
}
