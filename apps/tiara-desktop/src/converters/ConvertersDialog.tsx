import { useId, useRef, useState } from "react";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import type { ConverterAction, ConverterFilters, ConverterInfo, ConverterReply } from "./types";

interface Props
{
  initial: ConverterInfo;
  onAction: (action: ConverterAction) => Promise<ConverterReply>;
  onClose: () => void;
}

export function ConvertersDialog({ initial, onAction, onClose }: Props)
{
  const id = useId();
  const [info, setInfo] = useState(initial);
  const filters = useRef(initial.filters);
  const [sequence, advance] = useState(0);
  const [error, setError] = useState(initial.error ?? "");
  const [busy, setBusy] = useState(false);
  const running = useRef(false);
  async function act(action: ConverterAction)
  {
    if (running.current) { return; }
    running.current = true; setBusy(true); setError("");
    try
    {
      const reply = await onAction(action);
      if (!reply.info) { onClose(); return; }
      setInfo(reply.info); filters.current = reply.info.filters; advance(n => n + 1); setError(reply.info.error ?? reply.notice ?? "");
    }
    catch (reason) { setError(String(reason)); }
    finally { running.current = false; setBusy(false); }
  }
  const choosing = info.missingExample !== null;
  return <Dialog title="Converters" className="converters-dialog" busy={busy} error={error} showHelp={false} helpAvailable={false}
    submitLabel={choosing ? "Yes" : "Open"} initialFocus="select"
    onSubmit={() => { void act(choosing ? { type: "missingDecision", context: info.context, download: true } : { type: "openSelected", context: info.context, filters: filters.current }); }}
    onCancel={() => { void act({ type: "cancel", context: info.context, filters: filters.current }); }}
    actions={choosing ? <button type="button" disabled={busy} onClick={() => { void act({ type: "missingDecision", context: info.context, download: false }); }}>No</button>
      : <button type="button" disabled={busy} onClick={() => { void act({ type: "search", context: info.context, filters: filters.current }); }}>Search</button>}>
    <Rsx<{ edit: ConverterFilters } | { select: number }> view="ConverterBrowser"
      snapshot={{ id, info, busy, sequence }} send={command => {
        if ("edit" in command) { filters.current = command.edit; setError(""); }
        else { void act({ type: "select", context: info.context, filters: filters.current, row: command.select }); }
      }} />
  </Dialog>;
}
