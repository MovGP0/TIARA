import { useId, useRef, useState } from "react";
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
  const [selection, setSelection] = useState<number>();
  const [includeExamples, setIncludeExamples] = useState(false);
  const [count, setCount] = useState<number>();
  const [status, setStatus] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const running = useRef(false);
  const browseIndex = info.installations.length;
  const current = selection === browseIndex ? info.browsed : info.installations[selection ?? -1];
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
            setSelection(reply.info.installations.length);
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
  const browse = () => { void act({ type: "browse", session }); };
  if (count !== undefined)
  {
    return <Dialog title="Library import complete" busy={busy} error={error} showHelp={false}
      helpAvailable={false} submitLabel="Yes" cancelLabel="No"
      onSubmit={() => close(true)} onCancel={() => close(false)}>
      <p role="status">{count} {count === 1 ? "file" : "files"} copied. Open Library Import.log?</p>
    </Dialog>;
  }

  return <Dialog title="Select Tina folder" busy={busy} error={error} showHelp={false}
    helpAvailable={false} submitLabel="Go!" submitDisabled={selection === undefined || !current?.available}
    initialFocus={`[id="${id}-installations"]`}
    onSubmit={() =>
    {
      if (selection !== undefined && current?.available)
      {
        setStatus("");
        void act({ type: "import", session, selection, includeExamples });
      }
    }}
    onCancel={() => close(false)}>
    <label className="dialog-field" htmlFor={`${id}-installations`}>Earlier TINA installation
      <select id={`${id}-installations`} size={5} value={selection ?? -1}
        onChange={(event) => { setSelection(Number(event.target.value)); setStatus(""); }}
        onDoubleClick={() => { if (selection === browseIndex) { browse(); } }}>
        <option value={-1} hidden />
        {info.installations.map((item, index) =>
          <option value={index} key={index} title={item.hint}>{item.name}</option>)}
        <option value={browseIndex} title={info.browsed?.hint}>
          {info.browsed?.name ?? "Browse for another TINA installation…"}
        </option>
      </select>
    </label>
    <button type="button" onClick={browse}>Browse…</button>
    <label className="dialog-check">
      <input type="checkbox" checked={includeExamples} onChange={(event) => setIncludeExamples(event.target.checked)} />
      Include Examples and Designs
    </label>
    {status && <p role="status">{status}</p>}
  </Dialog>;
}
