import { useState } from "react";
import type { FaultMapping } from "../bridge";
import type { ExamAction } from "../types";
import { Dialog } from "../shared/Dialog";

interface Props
{
  version: number;
  info: FaultMapping;
  stale: boolean;
  busy: boolean;
  error: string;
  submit: (action: ExamAction) => void;
  cancel: () => void;
}

// Each set bit opens a switch. Switch 1 is the least significant bit.
const bits = Array.from({ length: 8 }, (_, index) => 1 << index);

export function FaultMappingDialog({ version, info, stale, busy, error, submit, cancel }: Props)
{
  const [mask, setMask] = useState(info.mask);
  const [send, setSend] = useState(false);
  const off = bits.filter(bit => mask & bit).length;
  const device = info.reservation && !info.unavailable ? info.device : null;
  const reservation = send && device ? info.reservation : null;
  const problem = stale ? "The circuit or version changed. Cancel and reopen this mapping." : error;

  return <Dialog title="Map Fault to Hardware" className="fault-mapping" busy={busy} error={problem}
    submitDisabled={stale} submitLabel={reservation ? "Save and send" : "OK"}
    onSubmit={() => submit({ type: "mapHardware", mask, reservation })} onCancel={cancel}
    showHelp={false} helpAvailable={false} initialFocus='[role="switch"]'>
    <div className="exam-position">
      <strong>{version === 0 ? "Original" : `Version ${version}`}</strong>
      <output aria-label="Switch summary">{bits.length - off} on · {off} off · <code>0x{mask.toString(16).toUpperCase().padStart(2, "0")}</code></output>
    </div>
    <div className="fault-switches" role="group" aria-label="Switch states">
      {bits.map((bit, index) =>
      {
        const on = (mask & bit) === 0;
        const label = `Switch ${index + 1}`;
        return <button key={bit} type="button" role="switch" aria-checked={on} aria-label={label}
          onClick={() => setMask(current => current ^ bit)}>
          {label}<span>{on ? "On" : "Off"}</span>
        </button>;
      })}
    </div>
    <p>Save the circuit to keep these switch settings with this version.</p>
    {device ? <>
      <label className="dialog-check"><input type="checkbox" checked={send} onChange={event => setSend(event.target.checked)} />
        Also send to {device}</label>
      <small>Schematic Undo cannot reverse changes on the device.</small>
    </> : <small>{info.unavailable ?? "No compatible device is reserved."} You can still save the mapping offline.</small>}
  </Dialog>;
}
