import { Rsx } from "../instruments/Rsx";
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

type MappingResponse = { mask: number; reservation: string | null };

export function FaultMappingDialog({ version, info, stale, busy, error, submit, cancel }: Props)
{
  const [draft, update] = useState<MappingResponse>({ mask: info.mask, reservation: null });
  return <Dialog title="Map Fault to Hardware" className="fault-mapping" busy={busy}
    error={stale ? "The circuit or version changed. Cancel and reopen this mapping." : error}
    submitDisabled={stale} submitLabel={draft.reservation ? "Save and send" : "OK"}
    onSubmit={() => submit({ type: "mapHardware", ...draft })} onCancel={cancel}
    showHelp={false} helpAvailable={false} initialFocus='[role="switch"]'>
    <Rsx<MappingResponse> view="FaultMappingDialog" snapshot={{ version, info }} send={update} />
  </Dialog>;
}
