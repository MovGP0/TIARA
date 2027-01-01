import { useMemo, useState } from "react";
import { saveMultisimCopy } from "../bridge";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import "./multisim-live.css";

interface Component
{
  guid: string;
  kind: string;
  reference: string;
  symbol: string;
  parameters: Record<string, string | null>;
  pins: { name: string; number: string; net: number | null }[];
}

export interface Report
{
  session: string;
  name: string;
  components: Component[];
  nets: string[];
  connectors: [string, string][];
}

interface ReferencesCommand { edits: [string, string][] }
interface Props { report: Report; onClose: () => void }

export function MultisimLive(props: Props)
{
  return <Viewer key={props.report.session} {...props} />;
}

function Viewer({ report, onClose }: Props)
{
  const [edits, setEdits] = useState<ReferencesCommand["edits"]>([]);
  const [reset, setReset] = useState(0);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [saved, setSaved] = useState("");
  const source = useMemo(() => ({
    ...report,
    components: report.components.map(item => ({ ...item, parameters: Object.entries(item.parameters) })),
  }), [report]);

  function change({ edits }: ReferencesCommand)
  {
    setEdits(edits); setError(""); setSaved("");
  }

  async function save()
  {
    setBusy(true); setError(""); setSaved("");
    try { setSaved(await saveMultisimCopy(report.session, edits) ?? ""); }
    catch (reason) { setError(String(reason)); }
    finally { setBusy(false); }
  }

  return <Dialog title="Multisim Live" className="msjs-viewer" error={error} busy={busy}
    submitLabel="Save a copy…" cancelLabel="Close" showHelp={false} helpAvailable={false}
    onSubmit={() => void save()} onCancel={onClose} initialFocus='input[type="search"]'
    actions={<button type="button" disabled={busy || !edits.length} onClick={() =>
      { change({ edits: [] }); setReset(value => value + 1); }}>Reset references</button>}>
    <Rsx<ReferencesCommand> view="MultisimLive" snapshot={{ report: source, saved, reset }} send={change} />
  </Dialog>;
}
