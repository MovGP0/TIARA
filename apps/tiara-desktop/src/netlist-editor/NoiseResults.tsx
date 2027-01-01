import { ResultDialog } from "./AcTransferResults";
import type { NoiseReply } from "./types";

export function NoiseResults({ data, close }: { data: NoiseReply; close: () => void })
{
  return <ResultDialog view="NoiseResults" data={data} close={close} />;
}
