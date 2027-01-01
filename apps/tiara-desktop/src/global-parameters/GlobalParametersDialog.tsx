import { useRef, useState } from "react";
import { Dialog } from "../shared/Dialog";
import { Rsx } from "../instruments/Rsx";
import type { Point } from "../types";
import type { GlobalParameterAction, GlobalParameterInfo, GlobalParameterReply, ParameterResult, ParameterRow } from "./types";
import "./global-parameters.css";

interface Props
{
  initial: GlobalParameterInfo;
  at: Point;
  onAction: (session: string, action: GlobalParameterAction) => Promise<GlobalParameterReply>;
  onClose: () => void;
}

export function GlobalParametersDialog({ initial, at, onAction, onClose }: Props)
{
  const rows = useRef(initial.rows);
  const [placement] = useState(() => ({ ...at }));
  const [results, setResults] = useState<ParameterResult[] | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const running = useRef(false);
  const attached = initial.attached != null;
  const canPlace = !attached && (initial.canPlace ?? initial.canApply);
  async function send(action: GlobalParameterAction)
  {
    if (running.current) { return; }
    running.current = true; setBusy(true); setError("");
    try
    {
      const reply = await onAction(initial.session, action);
      if (reply.closed) { onClose(); }
      else { setResults(reply.results); }
    }
    catch (reason) { if (action.type === "cancel") { onClose(); } else { setError(String(reason)); } }
    finally { running.current = false; setBusy(false); }
  }
  return <Dialog title="Global Parameter Editor" className="global-parameters-dialog" busy={busy} error={error}
    initialFocus="[data-parameter-value]" showHelp={false} helpAvailable={false}
    onSubmit={() => void send({ type: "accept", rows: rows.current })} submitDisabled={!initial.canApply}
    onCancel={() => void send({ type: "cancel" })}
    actions={<><button type="button" disabled={busy} onClick={() => void send({ type: "check", rows: rows.current })}>Syntax check</button>
      {!attached && <button type="button" disabled={busy || !canPlace} onClick={() => void send({ type: "place", rows: rows.current, at: placement })}>Add to schematic</button>}</>}>
    <Rsx view="GlobalParametersDialog" key={initial.session} snapshot={{ ...initial, results }}
      send={(next: { rows: ParameterRow[] }) => {
        rows.current = next.rows;
        setResults(null);
        setError("");
      }} />
  </Dialog>;
}
