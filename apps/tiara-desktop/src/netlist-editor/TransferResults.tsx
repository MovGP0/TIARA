import { ResultDialog } from "./AcTransferResults";
import { axisLabel, curveLabel } from "./sweepLabels";
import type { TransferReply } from "./types";

type Data = Extract<TransferReply, { type: "results" | "temperatureResults" }>;

export function TransferResults({ data, close }: { data: Data; close: () => void })
{
  const labels = data.columns.map((column, index) => ({
    axis: axisLabel(index ? column.split(" [", 1)[0] : column),
    short: curveLabel(column),
    exact: curveLabel(column, true),
  }));
  return <ResultDialog view="TransferResults" data={{ ...data, labels }} close={close} />;
}
