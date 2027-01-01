import { useState } from "react";
import { Dial } from "../controls/Dial";
import { Rsx } from "../Rsx";
import { quantity } from "../controls/units";
import type { RFSettings, RFProgram, RFScanEvent, RFScanStatus } from "../rfTypes";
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

const initial: RFProgram = { manner: "frequency", down: false, triangle: false,
  sequence: { type: "step", points: 91, dwellSeconds: 0.2, stopDbm: 0, logarithmic: false } };

export function RFSweep({ settings, disabled, point, change, scan, event }: Props)
{
  const { sweep, program } = settings;
  const [list, setList] = useState(false);
  const [fileError, setFileError] = useState("");
  const [page, setPage] = useState(0);
  const [loading, setLoading] = useState(false);
  const mode = list ? "list" : program?.sequence.type ?? "chirp";
  const update = (patch: Partial<RFProgram>) => change({ program: { ...(program ?? initial), ...patch } });
  const sequence = program?.sequence;
  const step = sequence?.type === "step" && mode === "step" ? sequence : null;
  const rows = sequence?.type === "list" ? sequence.rows : [];
  const dwell = !settings.modulationEnabled ? 0.02 : settings.modulation === "am" ? 0.03 :
    settings.modulation === "pulse" ? 0.05 : 0.2;
  const blocked = disabled || loading;
  async function load(file: File)
  {
    setLoading(true);
    try
    {
      if (file.size > 8 * 1024 * 1024) { throw new Error("Use a sweep file up to 8 MiB."); }
      const rows = readRFList(await file.text());
      if (settings.modulationEnabled && rows.some(row => row.dwellSeconds < dwell))
      { throw new Error("Each point requires at least " + quantity(dwell, "s") + " dwell with this modulation."); }
      setPage(0);
      setFileError("");
      update({ manner: program?.manner ?? "both", sequence: { type: "list", rows } });
      setList(false);
    }
    catch (why) { setFileError(why instanceof Error ? why.message : String(why)); }
    finally { setLoading(false); }
  }
  type SweepCommand = { type: "sweep" | "previous" | "next" } | { type: "mode"; value: typeof mode }
    | { type: "manner"; value: RFProgram["manner"] } | { type: "direction"; value: "forward" | "down" }
    | { type: "shape"; value: "ramp" | "triangle" } | { type: "spacing"; value: "log" | "linear" };
  function dispatch(command: SweepCommand) {
    switch (command.type) {
      case "sweep": return change({ sweep: !sweep });
      case "previous": return setPage(page - 1);
      case "next": return setPage(page + 1);
      case "mode":
        setFileError("");
        setList(command.value === "list");
        if (command.value === "chirp") { change({ program: null, scan: settings.scan && { ...settings.scan, point: "auto" } }); }
        if (command.value === "step") { update({ sequence: initial.sequence }); }
        return;
      case "manner":
        return update({ manner: command.value, ...(step && command.value === "level" ? { sequence: { ...step, logarithmic: false } } : {}) });
      case "direction": return update({ down: command.value === "down" });
      case "shape": return update({ triangle: command.value === "triangle" });
      case "spacing": if (step) { update({ sequence: { ...step, logarithmic: command.value === "log" } }); }
    }
  }
  const offset = page * 8;
  return <Rsx view="RfSweep" send={dispatch} snapshot={{
    sweep, blocked, mode, error: fileError, count: rows.length, offset, point,
    program: program && (step || rows.length) ? { manner: program.manner, down: program.down, triangle: program.triangle,
      logarithmic: !!step?.logarithmic } : null,
    rows: rows.slice(offset, offset + 8).map(row => [quantity(row.frequencyHz, "Hz"), row.levelDbm, quantity(row.dwellSeconds, "s")]),
  }} slots={{
    file: <label className="rf-file">Load list<input aria-label="Load list" type="file" accept=".csv,.txt,.lst"
        disabled={blocked} onChange={e =>
        {
          const file = e.target.files?.[0];
          e.target.value = "";
          if (file) { void load(file); }
        }} /></label>,
    frequency: program?.manner !== "level" && <Dial label="Stop frequency" unit="Hz" min={9e3} max={1.5e9} value={settings.stopHz} disabled={blocked}
        logarithmic coarse={2} fine={1.01} onChange={stopHz => change({ stopHz })} />,
    time: <Dial label="Sweep time" unit="s" min={1e-6} max={500} value={settings.sweepSeconds} disabled={blocked}
        logarithmic coarse={2} fine={1.01} onChange={sweepSeconds => change({ sweepSeconds })} />,
    level: step && program?.manner !== "frequency" && <Dial label="Stop level (dBm)" unit="" min={-110} max={20} disabled={blocked}
            coarse={1} fine={0.1} value={step.stopDbm} onChange={stopDbm => update({ sequence: { ...step, stopDbm } })} />,
    points: step && <Dial label="Points" unit="" min={2} max={65535} value={step.points} disabled={blocked}
            coarse={10} fine={1} onChange={points => update({ sequence: { ...step, points } })} />,
    dwell: step && <Dial label="Dwell time" unit="s" min={dwell} max={100} disabled={blocked} logarithmic
            coarse={2} fine={1.01} value={step.dwellSeconds} onChange={dwellSeconds => update({ sequence: { ...step, dwellSeconds } })} />,
    scan: <RFScan settings={settings.scan} status={scan} discrete={!!program} disabled={blocked}
      change={scan => change({ scan })} event={event} />,
  }} />;
}
