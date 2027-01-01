import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { partsLibrary } from "../bridge";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import type { ConversionFormat, ConversionPreview, SavedLibrary } from "./types";

type ExportCommand = { type: "Destination"; value: ConversionFormat | null } | { type: "Accept"; value: boolean };

export function LibraryExport({ library, stale, onClose }: {
  library: SavedLibrary; stale: boolean; onClose: (path?: string | null) => void;
})
{
  const [destination, setDestination] = useState<ConversionFormat>();
  const [preview, setPreview] = useState<ConversionPreview>();
  const [accepted, setAccepted] = useState(false);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [retry, setRetry] = useState(0);

  const host = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const root = host.current!;
    const observer = new MutationObserver(focus);
    function focus() {
      const field = root.querySelector("select");
      if (!field) { return; }
      observer.disconnect();
      if (document.activeElement === root.closest("dialog")?.querySelector("header button")) { field.focus(); }
    }
    observer.observe(root, { subtree: true, childList: true });
    focus();
    return () => observer.disconnect();
  }, []);

  function reset()
  {
    setPreview(undefined); setAccepted(false); setError("");
  }
  useEffect(() =>
  {
    if (!destination || stale) { return; }
    let current = true;
    void partsLibrary.previewConversion(library.name, library.revision, destination)
      .then(result => { if (current) { setPreview(result); } })
      .catch(why => { if (current) { setError(String(why)); } });
    return () => { current = false; };
  }, [destination, stale, library.name, library.revision, retry]);

  const warnings = preview?.warnings ?? [];
  const disabled = stale || !!error || (!!destination && (!preview || (warnings.length > 0 && !accepted)));
  async function save()
  {
    if (disabled || busy) { return; }
    setBusy(true);
    try
    {
      const options = destination ? { format: destination, acceptLoss: accepted } : undefined;
      const path = await partsLibrary.exportLibrary(library.name, library.revision, options);
      onClose(path);
    }
    catch (why)
    {
      setError(String(why)); setAccepted(false); setPreview(undefined); setBusy(false);
    }
  }

  return <Dialog title="Export library" className="library-export" busy={busy} showHelp={false} helpAvailable={false}
    error={stale ? "This library changed. Close this dialog and select the current library." : error}
    submitLabel="Export…" submitDisabled={disabled} onSubmit={() => void save()} onCancel={() => onClose()}
    actions={destination && error && !stale && <button type="button" onClick={() => { reset(); setRetry(n => n+1); }}>Check again</button>}>
    <div ref={host} style={{ display: "contents" }}>
      <Rsx<ExportCommand> view="LibraryExportView" snapshot={{
      name: library.name, original: library.format, destination, preview, accepted, failed: stale || !!error,
    }} send={command => {
      if (command.type === "Accept") { setAccepted(command.value); }
      else { reset(); setDestination(command.value ?? undefined); }
      }} />
    </div>
  </Dialog>;
}
