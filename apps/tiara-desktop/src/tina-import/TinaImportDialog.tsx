import { useId, useRef, useState } from "react";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import type { TinaImportAction, TinaImportInfo, TinaImportReply } from "./types";

interface Props
{
  initial: TinaImportInfo;
  onAction: (action: TinaImportAction) => Promise<TinaImportReply>;
  onClose: () => void;
}

export function TinaImportDialog({ initial, onAction, onClose }: Props)
{
  const id = useId();
  const [info, setInfo] = useState(initial);
  const [request, setRequest] = useState<{ selection: number; includeExamples: boolean } | null>(null);
  const [browseRevision, advanceBrowse] = useState(0);
  const [count, setCount] = useState<number>();
  const [status, setStatus] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const running = useRef(false);
  const session = info.session;

  async function act(action: TinaImportAction)
  {
    if (running.current) { return; }
    running.current = true;
    setBusy(true);
    setError("");
    try
    {
      const reply = await onAction(action);
      switch (reply.type)
      {
        case "dialog":
          if (reply.browseSelected)
          {
            advanceBrowse(n => n + 1);
          }
          setInfo(reply.info);
          break;
        case "nothingToCopy": setStatus("Nothing to copy."); break;
        case "copied": setCount(reply.count); break;
        case "closed": onClose(); break;
      }
    }
    catch (reason) { setError(String(reason)); }
    finally { running.current = false; setBusy(false); }
  }

  const close = (openLog: boolean) => { void act({ type: "close", session, openLog }); };
  const complete = count !== undefined;
  return <Dialog title={complete ? "Library import complete" : "Select Tina folder"} busy={busy} error={error}
    showHelp={false} helpAvailable={false} submitLabel={complete ? "Yes" : "Go!"} cancelLabel={complete ? "No" : "Cancel"}
    submitDisabled={!complete && !request} initialFocus={`[id="${id}-installations"]`}
    onSubmit={() => {
      if (complete) { close(true); }
      else if (request) { setStatus(""); void act({ type: "import", session, ...request }); }
    }}
    onCancel={() => close(false)}>
    <Rsx<"browse" | { request: typeof request }> view="TinaImportFields"
      snapshot={{ id, info, browseRevision, status, count }} send={command => {
        if (command === "browse") { void act({ type: "browse", session }); }
        else { setRequest(command.request); setStatus(""); }
      }} />
  </Dialog>;
}
