import { useEffect, useState } from "react";
import { partsLibrary } from "../bridge";
import { Dialog } from "../shared/Dialog";
import type { ConversionFormat, ConversionPreview, SavedLibrary } from "./types";

const formatNames = {
  kicad_sym: "KiCad symbol library (.kicad_sym)",
  ddb: "TINA symbol library (.ddb)",
  tld: "TINA catalogue (.tld)",
  schlib: "Altium schematic library (.SchLib)",
  intlib: "Altium integrated library (.IntLib)",
};

export function LibraryExport({ library, stale, onClose }: {
  library: SavedLibrary; stale: boolean; onClose: (path?: string | null) => void;
})
{
  const original = library.format ?? "kicad_sym";
  const alternatives: ConversionFormat[] = original === "kicad_sym" ? ["ddb", "schlib"] : ["kicad_sym"];
  const [destination, setDestination] = useState<ConversionFormat>();
  const [preview, setPreview] = useState<ConversionPreview>();
  const [accepted, setAccepted] = useState(false);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [retry, setRetry] = useState(0);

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
    <strong>{library.name}</strong>
    <label>Export format
      <select value={destination ?? original} onChange={event => {
        reset(); setDestination(alternatives.find(format => format === event.target.value));
      }}>
        <option value={original}>{formatNames[original]} · {original === "kicad_sym" ? "Saved" : "Original"} format</option>
        {alternatives.map(format => <option key={format} value={format}>{formatNames[format]}</option>)}
      </select>
    </label>
    {!stale && !error && (!destination
      ? <p>{original === "kicad_sym"
          ? "Export the entire library as .kicad_sym, including converted legacy symbols. Choose Altium SchLib or TINA DDB to convert schematic symbols."
          : "Save a copy of the entire library in its original format."}
          {(original === "schlib" || original === "intlib") && " Choose KiCad for an editable copy of the schematic symbols only."}</p>
      : !preview ? <p role="status">Checking conversion…</p>
      : <>
        <p role="status">{preview.count} {preview.count === 1 ? "symbol" : "symbols"} to export. The saved library stays unchanged.</p>
        {(original === "schlib" || original === "intlib") &&
          <p>Only schematic symbols are converted. Use the original format to preserve native models and footprints.</p>}
        {warnings.length > 0 && <div className="conversion-warnings">
          <strong>Conversion may lose information</strong>
          <ul>{warnings.map((warning, index) => <li key={index}>{warning}</li>)}</ul>
          <label><input type="checkbox" checked={accepted} onChange={event => setAccepted(event.target.checked)} />
            I accept the listed losses</label>
        </div>}
      </>)}
  </Dialog>;
}
