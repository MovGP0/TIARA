import { ResultDialog } from "./AcTransferResults";
import type { TransientReply } from "./types";

type Data = Extract<TransientReply, { type: "transientResults" }>;

export function TransientResults({ data, close }: { data: Data; close: () => void })
{
  return <ResultDialog view="TransientResults" data={data} close={close} />;
}
