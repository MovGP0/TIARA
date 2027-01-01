import { useState } from "react";
import type { ResultPageInfo } from "../analysis";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";

export function ResultPageTabs({ pages, active, busy, onActivate }: { pages: ResultPageInfo[]; active?: string; busy: boolean; onActivate: (id: string) => void })
{
  return <Rsx<{ ActivateCommand: string }> view="ResultPageTabs" snapshot={{ pages, active, busy }}
    send={message => onActivate(message.ActivateCommand)} />;
}

type Edit = "DirtyEvent" | { SubmitCommand: string };

export function ResultPageDialog({ kind, name, helpAvailable, onHelp, onCancel, onSubmit }: { kind: "rename" | "clear"; name: string; helpAvailable: boolean; onHelp: () => Promise<void>; onCancel: () => void; onSubmit: (name: string) => Promise<void> })
{
  const [submit, request] = useState(0); const [busy, setBusy] = useState(false); const [error, setError] = useState("");
  return <Dialog title={kind === "rename" ? "Page name" : "Clear all result pages"} busy={busy} error={error} helpAvailable={helpAvailable} onCancel={onCancel} submitLabel={kind === "clear" ? "Discard" : "OK"}
    onHelp={() => { void onHelp().catch((reason) => setError(String(reason))); }} onSubmit={() => request(previous => previous + 1)}>
    <Rsx<Edit> key={kind + name} view="ResultPageDialog" snapshot={{ kind, name, submit }} send={message => {
      setError("");
      if (message === "DirtyEvent") { return; }
      setBusy(true);
      void onSubmit(message.SubmitCommand).catch(reason => setError(String(reason))).finally(() => setBusy(false));
    }} />
  </Dialog>;
}
