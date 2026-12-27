import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import { Dialog } from "../shared/Dialog";
import type { Snapshot } from "../types";
import { HardwareSetup } from "./HardwareSetup";
import type { HardwareAction, HardwareInfo, MeasurementAction, MeasurementReply, MeasurementValues } from "./types";
import "./measurement-options.css";

interface Props
{
  owner: string;
  onAction: (action: MeasurementAction) => Promise<MeasurementReply>;
  onHardware: (action: HardwareAction) => Promise<HardwareInfo>;
  onHardwareInfo: (info: HardwareInfo | null | undefined, disabled: boolean) => void;
  onClose: (snapshot?: Snapshot) => void;
}

const changedOwner = "The active schematic changed. Close T&M Options and reopen it.";

function values({ generatorMatching, disableHardware }: MeasurementReply): MeasurementValues
{
  return { generatorMatching, disableHardware };
}

export function MeasurementOptionsDialog({ owner, onAction, onHardware, onHardwareInfo, onClose }: Props)
{
  const id = useId();
  const [initial, setInitial] = useState<MeasurementReply>();
  const [draft, setDraft] = useState<MeasurementValues>();
  const [hardware, setHardware] = useState<HardwareInfo>();
  const [selected, select] = useState("");
  const [help, setHelp] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const first = useRef<HTMLInputElement>(null);
  const helpPanel = useRef<HTMLDivElement>(null);
  const live = useRef(false);
  const running = useRef(false);

  function showHardware(info: HardwareInfo)
  {
    if (info.owner !== owner) { throw new Error(changedOwner); }
    // Keep an explicit selection by instance ID, even when devices reorder.
    // A replacement with the same friendly name needs a new selection.
    select(previous => info.session?.id ?? (info.devices.some(device => device.id === previous) ? previous : ""));
    setHardware(info);
    onHardwareInfo(info, false);
  }

  async function act(action: MeasurementAction | HardwareAction)
  {
    if (running.current) { return; }
    running.current = true;
    setError("");
    // Opening is read-only and can be cancelled even on a slow host.
    setBusy(action.type !== "read");
    try
    {
      if (action.type !== "read" && action.type !== "setup" && action.type !== "apply")
      {
        const info = await onHardware(action);
        if (live.current) { showHardware(info); }
        return;
      }
      const result = await onAction(action);
      if (!live.current) { return; }
      if (result.owner !== owner) { throw new Error(changedOwner); }
      if (typeof result.generatorMatching !== "boolean" || typeof result.disableHardware !== "boolean")
      { throw new Error("The measurement options response is incomplete."); }
      if (action.type === "read")
      {
        onHardwareInfo(undefined, result.disableHardware);
        setInitial(result);
        setDraft(values(result));
      }
      else if (action.type === "apply")
      {
        if (result.generatorMatching !== action.generatorMatching || result.disableHardware !== action.disableHardware)
        { throw new Error("The requested measurement options could not be confirmed."); }
        if (result.generatorMatching !== action.expected.generatorMatching)
        {
          if (result.document?.interactiveOwner !== owner) { throw new Error(changedOwner); }
          onHardwareInfo(undefined, result.disableHardware);
          onClose(result.document);
        }
        else
        {
          onHardwareInfo(undefined, result.disableHardware);
          onClose();
        }
      }
      else
      {
        // Setup is independent of the two edits. Keep the staged choices.
        if (result.hardware) { showHardware(result.hardware); }
        else { onHardwareInfo(null, result.disableHardware); }
        setInitial(previous => previous && { ...previous, setupUnavailable: result.setupUnavailable });
      }
    }
    catch (reason)
    {
      if (!live.current) { return; }
      const message = reason instanceof Error ? reason.message : String(reason);
      setError(message);
      if (hardware && action.type !== "apply" && message !== changedOwner)
      {
        setHardware({ ...hardware, notice: "Select Refresh to check the current device and reservation." });
      }
    }
    finally
    {
      running.current = false;
      if (live.current) { setBusy(false); }
    }
  }

  useLayoutEffect(() =>
  {
    live.current = true;
    void act({ type: "read", owner });
    return () => { live.current = false; };
  }, [owner]);

  useEffect(() => { first.current?.focus(); }, [!!initial]);
  useEffect(() => { if (help) { helpPanel.current?.scrollIntoView({ block: "nearest" }); } }, [help]);

  function submit()
  {
    if (!initial || !draft) { return; }
    void act({ type: "apply", owner, expected: values(initial), ...draft });
  }

  return <Dialog title="T&M Options" className={hardware ? "measurement-options with-hardware" : "measurement-options"}
    busy={busy} error={error}
    onCancel={() => onClose()} onSubmit={submit} submitDisabled={!initial} showHelp={false} helpAvailable={false}
    onKeyDown={event =>
    {
      if (event.key === "F1") { event.preventDefault(); setHelp(true); }
    }}
    actions={<button type="button" aria-expanded={help} aria-controls={id + "-help"}
      onClick={() => setHelp(!help)} disabled={busy}>Help</button>}>
    {!initial || !draft ? error ?
      <button type="button" onClick={() => void act({ type: "read", owner })}>Retry</button> :
      <p role="status">Reading measurement options…</p> :
      <div className="measurement-values">
        <fieldset className="dialog-options">
          <legend>This schematic</legend>
          <label><input type="checkbox" ref={initial.matchingUnavailable ? undefined : first}
            disabled={!!initial.matchingUnavailable} checked={draft.generatorMatching} aria-describedby={id + "-matching"}
            onChange={event => setDraft({ ...draft, generatorMatching: event.target.checked })} />
            Generator matching</label>
          <p id={id + "-matching"}>{initial.matchingUnavailable ??
            "This file stores your preference for matching signal sources to measurement generators. Live hardware synchronization is not yet available."}</p>
        </fieldset>
        <fieldset className="dialog-options">
          <legend>All schematics</legend>
          <label><input type="checkbox" ref={initial.matchingUnavailable ? first : undefined}
            checked={draft.disableHardware} aria-describedby={id + "-hardware"}
            onChange={event => setDraft({ ...draft, disableHardware: event.target.checked })} />
            Disable Hardware</label>
          <p id={id + "-hardware"}>Simulated instruments remain available with either setting.</p>
          <button type="button" aria-describedby={id + "-setup"} disabled={draft.disableHardware || !!initial.setupUnavailable}
            onClick={() => void act({ type: "setup", owner })}>HW Setup...</button>
          <p id={id + "-setup"}>{initial.setupUnavailable ?? (draft.disableHardware ?
            "Clear Disable Hardware to use hardware setup." : "Find USB measurement devices in Windows.")}</p>
        </fieldset>
      </div>}
    {hardware && <HardwareSetup info={hardware} selected={selected} onSelect={select} onAction={act}
      busy={busy} disabling={!!draft?.disableHardware} />}
    <div ref={helpPanel} id={id + "-help"} hidden={!help} className="measurement-help">
      <strong>How these settings work</strong>
      <p>Generator matching records your choice for this schematic. Automatic synchronization is not yet available.</p>
      <p>Clearing Disable Hardware allows TIARA to use an installed hardware provider. It does not install a provider or connect a device.</p>
      <p>Choose OK to save both preferences. Cancel discards preference edits only.</p>
      {hardware && <p>Reservations end when you release the device, change schematic or scope, disable hardware,
        exit TIARA, or TIARA detects device removal. Refresh checks for changes without choosing a different device.</p>}
    </div>
  </Dialog>;
}
