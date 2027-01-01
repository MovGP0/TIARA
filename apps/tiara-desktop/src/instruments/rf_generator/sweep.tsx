import { useId, useState } from "react";
import type { FileCommand } from "../controls/file";
import { Rsx } from "../Rsx";
import { quantity } from "../controls/units";
import type { RFSettings, RFScanEvent, RFScanStatus } from "../rfTypes";
import { RFScan } from "./scan";
import { readRFList } from "../rfList";

interface Props
{
  settings: RFSettings;
  disabled: boolean;
  point?: number | null;
  scan?: RFScanStatus | null;
  event: (event: RFScanEvent) => void;
  change: (patch: Partial<RFSettings>) => void;
}

type Command = { type: "change"; value: Partial<RFSettings> }
  | { type: "clear" }
  | { type: "file"; value: FileCommand; dwell: number };

export function RFSweep({ settings, disabled, point, change, scan, event }: Props)
{
  const id = useId();
  const [revision, setRevision] = useState(0);
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(false);
  const blocked = disabled || loading;
  function dispatch(command: Command)
  {
    if (command.type === "change") { return change(command.value); }
    if (command.type === "clear") { return setError(""); }
    const file = command.value;
    setLoading(file.type === "reading");
    if (file.type === "failed") { return setError(file.value); }
    if (file.type !== "loaded" || disabled) { return; }
    try
    {
      const rows = readRFList(file.value);
      if (rows.some(row => row.dwellSeconds < command.dwell))
      { throw new Error("Each point requires at least " + quantity(command.dwell, "s") + " dwell with this modulation."); }
      const axes = settings.program ?? { manner: "both", down: false, triangle: false } as const;
      change({ program: { ...axes, sequence: { type: "list", rows } } });
      setRevision(previous => previous + 1);
      setError("");
    }
    catch (why) { setError(why instanceof Error ? why.message : String(why)); }
  }
  return <Rsx view="RfSweep" send={dispatch} snapshot={{ id, settings, blocked, revision, point, error }} slots={{
    scan: <RFScan settings={settings.scan} status={scan} discrete={!!settings.program} disabled={blocked}
      change={scan => change({ scan })} event={event} />,
  }} />;
}
