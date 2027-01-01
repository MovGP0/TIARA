import { useEffect, useRef, useState } from "react";
import { partsLibrary } from "../bridge";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import { FootprintPreview } from "./FootprintPreview";
import type { IcSpec } from "./icFootprint";
import type { FootprintDraft } from "./types";
import "./ic-footprint.css";

type Props = { onCancel: () => void; onCreated: (result: { id: number; path: string }) => void };
type PreviewQuery = { spec: IcSpec | null };
type Preview = { spec: IcSpec; draft?: FootprintDraft; error?: string };

export function IcFootprintWizard({onCancel,onCreated}: Props)
{
  const [spec,setSpec] = useState<IcSpec | null>(null);
  const [result,setResult] = useState<Preview>();
  const [error,setError] = useState("");
  const [saving,setSaving] = useState(false);
  const lock = useRef(false);

  useEffect(() =>
  {
    if (!spec) { return; }
    let current = true;
    const timer = setTimeout(() =>
    {
      void partsLibrary.previewIcFootprint(spec).then(draft =>
      {
        if (current) { setResult({spec,draft}); }
      }).catch(why => { if (current) { setResult({spec,error:String(why)}); } });
    }, 140);
    return () => { current = false; clearTimeout(timer); };
  },[spec]);

  const preview = result?.spec === spec ? result : undefined;
  function send(query: PreviewQuery)
  {
    setSpec(query.spec);
    setError("");
  }
  async function create()
  {
    if (lock.current || !preview?.draft) { return; }
    lock.current = true;
    setSaving(true);
    setError("");
    try
    {
      const created = await partsLibrary.createIcFootprint(preview.spec);
      if (created) { onCreated(created); }
    }
    catch (why) { setError(String(why)); }
    finally { lock.current = false; setSaving(false); }
  }
  return <Dialog title="IC Footprint Wizard" className="ic-wizard" showHelp={false} helpAvailable={false}
    busy={saving} submitDisabled={!preview?.draft} error={error} submitLabel="Save footprint…"
    onSubmit={() => void create()} onCancel={onCancel}
    onKeyDown={event => { if (event.key === "Enter" && event.target instanceof HTMLInputElement) { event.preventDefault(); } }}>
    <Rsx view="IcFootprintWizard" send={send}
      snapshot={{ pads: preview?.draft?.footprint.pads.length, error: preview?.error }}
      slots={{ preview: preview?.draft && <FootprintPreview {...preview.draft} defaultNumbers fitSmdNumbers /> }} />
  </Dialog>;
}
