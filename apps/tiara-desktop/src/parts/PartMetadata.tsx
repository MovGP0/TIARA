import { useEffect, useState } from "react";
import { Rsx } from "../instruments/Rsx";
import "./partMetadata.css";

export function PartMetadata({ rows }: { rows: [string, string][] })
{
  const [copied, setCopied] = useState<boolean>();
  useEffect(() => {
    if (copied === undefined) { return; }
    const timer = window.setTimeout(() => setCopied(undefined), 3000);
    return () => window.clearTimeout(timer);
  }, [copied]);
  async function copy({ text }: { text: string })
  {
    try { await navigator.clipboard.writeText(text); setCopied(true); }
    catch { setCopied(false); }
  }
  return <Rsx view="PartMetadataView" snapshot={{ rows, copied }} send={copy} />;
}
