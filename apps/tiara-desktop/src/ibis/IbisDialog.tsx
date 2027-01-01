import { useEffect, useState } from "react";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import type { IbisDetails, IbisDraft, IbisSelection } from "./types";
import "./ibis.css";

interface Props
{
  draft: IbisDraft;
  inspect: (spec: IbisSelection) => Promise<IbisDetails>;
  place: (spec: IbisSelection) => Promise<void>;
  cancel: () => void;
}

type Preview = { spec: IbisSelection; details?: IbisDetails; error?: string };
type Message = { type: "InspectQuery"; spec: IbisSelection } | { type: "LabelEvent"; label: string };

const message = (error: unknown) => error instanceof Error ? error.message : String(error);

export function IbisDialog({ draft, inspect, place, cancel }: Props)
{
  const [spec, setSpec] = useState<IbisSelection>();
  const [label, setLabel] = useState("Place model");
  const [preview, setPreview] = useState<Preview>();
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState("");
  useEffect(() =>
  {
    if (!spec) { return; }
    let current = true;
    setFailure("");
    inspect(spec).then(
      details => { if (current) { setPreview({ spec, details }); } },
      error => { if (current) { setPreview({ spec, error: message(error) }); } });
    return () => { current = false; };
  }, [spec, inspect]);
  const active = preview?.spec === spec ? preview : undefined;

  function send(command: Message)
  {
    if (command.type === "InspectQuery") { setSpec(command.spec); }
    else { setLabel(command.label); }
  }

  async function submit()
  {
    if (!active?.details || busy) { return; }
    setBusy(true);
    setFailure("");
    try { await place(active.spec); }
    catch (error) { setBusy(false); setFailure(message(error)); }
  }

  return <Dialog title="Import IBIS model" className="ibis-dialog" busy={busy} submitLabel={label}
    submitDisabled={!active?.details} error={failure || active?.error || ""} onCancel={cancel}
    onSubmit={() => void submit()} showHelp={false} helpAvailable={false}>
    <Rsx view="IbisDialog" snapshot={{ draft, details: active?.details, failed: !!active?.error }} send={send} />
  </Dialog>;
}
