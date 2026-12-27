import { useEffect, useId, useRef, useState } from "react";
import { Dialog } from "../shared/Dialog";
import type { FpgaCommand, FpgaProjectAction, FpgaProjectFiles, FpgaProjectInfo, FpgaTarget } from "./types";
import "./fpga-project.css";

const exportsByCommand = {
  mnExportToISE: { name: "Xilinx ISE", target: "ucf" },
  mnExportToVivado: { name: "Xilinx Vivado", target: "xdc" },
  mnExportToQuartus: { name: "Intel Quartus", target: "qsf" },
} satisfies Record<FpgaCommand, { name: string; target: FpgaTarget }>;

interface Props
{
  info: FpgaProjectInfo;
  onAction: (action: Exclude<FpgaProjectAction, { type: "open" }>) => Promise<FpgaProjectFiles | null>;
  onClose: (files?: FpgaProjectFiles, error?: string) => void;
}

export function FpgaProjectDialog({ info, onAction, onClose }: Props)
{
  const [entity, setEntity] = useState("tiara_top");
  const [format, setFormat] = useState<FpgaTarget>("ucf");
  const vendor = info.command ? exportsByCommand[info.command] : null;
  const target = vendor?.target ?? format;
  // Preserve native port order throughout the dialog, including retries.
  const [locations, setLocations] = useState(() => info.ports.map(() => ""));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const running = useRef(false);
  const returnFocus = useRef<HTMLElement | null>(null);
  const id = useId();
  const tool = info.tools.find(item => item.target === target);

  useEffect(() =>
  {
    if (!busy) { returnFocus.current?.focus({ preventScroll: true }); }
  }, [busy]);

  async function finish(type: "save" | "cancel")
  {
    if (running.current) { return; }
    returnFocus.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    running.current = true;
    setBusy(true);
    setError("");
    try
    {
      const session = info.session;
      if (type === "cancel")
      {
        await onAction({ type, session });
        onClose();
        return;
      }
      const result = await onAction({ type, session, entity, locations, target });
      // The session stays open if the user skipped every file.
      if (result) { onClose(result); }
    }
    catch (reason)
    {
      const message = reason instanceof Error ? reason.message : String(reason);
      if (type === "cancel") { onClose(undefined, message); }
      else { setError(message); }
    }
    finally
    {
      running.current = false;
      setBusy(false);
    }
  }

  return <Dialog title={vendor ? "Export to " + vendor.name : "Create VHD & UCF File"}
    className="fpga-project" busy={busy} error={error}
    showHelp={false} helpAvailable={false} initialFocus="[data-fpga-entity]"
    submitLabel={vendor ? "Save files…" : "Save to folder…"} onSubmit={() => void finish("save")} onCancel={() => void finish("cancel")}>
    <div className="fpga-body">
      <div className="fpga-target">
        <label>Entity name
          <input data-fpga-entity aria-required="true" spellCheck={false} autoComplete="off" value={entity}
            onChange={event => setEntity(event.target.value)} />
        </label>
        <label>Constraint format
          <select value={target} disabled={!!vendor} onChange={event => setFormat(event.target.value as FpgaTarget)}>
            <option value="ucf">UCF</option>
            <option value="xdc">XDC</option>
            <option value="qsf">QSF</option>
          </select>
        </label>
      </div>
      <p className="fpga-hint" aria-live="polite">
        {tool ? tool.name + (tool.available ? " found." : " not found.") : "No tool reported for " + target.toUpperCase() + "."}
        {" "}Tools are optional for file creation.{vendor && " TIARA will not launch the application."}
      </p>
      <p id={id + "-pins"}>Enter one board pin location for every port.</p>
      <div className="fpga-ports">
        <table aria-label="Port assignments" aria-describedby={id + "-pins"}>
          <thead><tr><th>Port</th><th>Direction</th><th>Pin location</th></tr></thead>
          <tbody>
            {info.ports.map(({ name, input }, index) => <tr key={name}>
              <th scope="row">{name}</th>
              <td>{input ? "Input" : "Output"}</td>
              <td><input aria-label={"Pin for " + name} aria-required="true" value={locations[index]}
                spellCheck={false} autoComplete="off" onChange={event =>
                {
                  const value = event.target.value;
                  setLocations(items => items.map((item, i) => i === index ? value : item));
                }} /></td>
            </tr>)}
          </tbody>
        </table>
      </div>
      <div className="fpga-pair">
        <strong>{vendor ? "Suggested names" : "New files"}</strong>
        <code>{entity}.vhd</code>
        <code>{entity}.{target}</code>
      </div>
      <p className="fpga-hint">
        {vendor ? <>Save the VHDL source first, then the {target.toUpperCase()} pin assignments.
          Choose each filename separately. Cancel either dialog to skip only that file.</> :
          "Choose a folder for both files."} Existing files will never be overwritten.
      </p>
    </div>
  </Dialog>;
}

export function FpgaSaved({ files, onDismiss }: { files: FpgaProjectFiles; onDismiss: () => void })
{
  return <div className="notice fpga-saved" role="status" aria-label="Saved FPGA files">
    <div>
      <strong>Saved FPGA files</strong>
      {files.vhdl ? <code>{files.vhdl}</code> : <span>VHDL file skipped.</span>}
      {files.constraints ? <code>{files.constraints}</code> :
        <span>{files.warning ? "Constraint file not saved." : "Constraint file skipped."}</span>}
      {files.warning && <span className="fpga-warning">{files.warning}</span>}
    </div>
    <button type="button" aria-label="Dismiss FPGA files" onClick={onDismiss}>×</button>
  </div>;
}
