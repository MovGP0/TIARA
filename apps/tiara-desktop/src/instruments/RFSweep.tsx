import { useState } from "react";
import { Dial } from "./controls/Dial";
import { PanelKey } from "./controls/PanelControls";
import { quantity } from "./controls/units";
import type { RFSettings, RFProgram, RFScanEvent, RFScanStatus } from "./rfTypes";
import { RFScan } from "./RFScan";
import { readRFList } from "./rfList";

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
  return <section className="rf-group" aria-label="RF sweep">
    <div className="bench-keys">
      <PanelKey disabled={blocked} pressed={sweep} onPress={() => change({ sweep: !sweep })}>Sweep</PanelKey>
      <label>Sweep type <select disabled={blocked} value={mode} onChange={e =>
      {
        const value = e.target.value;
        setFileError("");
        setList(value === "list");
        if (value === "chirp") { change({ program: null, scan: settings.scan && { ...settings.scan, point: "auto" } }); }
        if (value === "step") { update({ sequence: initial.sequence }); }
      }}>
        <option value="chirp">Continuous ramp</option><option value="step">Step</option><option value="list">List</option>
      </select></label>
      {mode === "list" && <label className="rf-file">Load list<input aria-label="Load list" type="file" accept=".csv,.txt,.lst"
        disabled={blocked} onChange={e =>
        {
          const file = e.target.files?.[0];
          e.target.value = "";
          if (file) { void load(file); }
        }} /></label>}
    </div>
    {fileError && <span role="alert">{fileError}</span>}
    {mode === "list" && !rows.length && <small>Load a text or CSV file with units, e.g. 1 MHz, −10 dBm, 200 ms. The current sweep stays unchanged until loaded.</small>}
    {program && (step || rows.length > 0) && <div className="bench-keys">
      <label>Sweep manner <select disabled={blocked} value={program.manner} onChange={e =>
      {
        const manner = e.target.value as RFProgram["manner"];
        update({ manner, ...(step && manner === "level" ? { sequence: { ...step, logarithmic: false } } : {}) });
      }}>
        <option value="frequency">Frequency</option><option value="level">Level</option><option value="both">Freq &amp; level</option>
      </select></label>
      <label>Direction <select disabled={blocked} value={program.down ? "down" : "forward"} onChange={e => update({ down: e.target.value === "down" })}>
        <option value="forward">Forward</option><option value="down">Down</option>
      </select></label>
      <label>Shape <select disabled={blocked} value={program.triangle ? "triangle" : "ramp"} onChange={e => update({ triangle: e.target.value === "triangle" })}>
        <option value="ramp">Ramp</option><option value="triangle">Triangle</option>
      </select></label>
    </div>}
    {step && <div className="bench-keys">
      <label>Spacing <select disabled={blocked || program?.manner === "level"} value={step.logarithmic ? "log" : "linear"}
        onChange={e => update({ sequence: { ...step, logarithmic: e.target.value === "log" } })}>
        <option value="linear">Linear</option><option value="log">Log frequency</option>
      </select></label>
      <small>Level spacing is linear in dBm.</small>
    </div>}
    {(step || (sweep && mode === "chirp")) && <div className="bench-fields">
      {program?.manner !== "level" && <Dial label="Stop frequency" unit="Hz" min={9e3} max={1.5e9} value={settings.stopHz} disabled={blocked}
        logarithmic coarse={2} fine={1.01} onChange={stopHz => change({ stopHz })} />}
      {!step ? <Dial label="Sweep time" unit="s" min={1e-6} max={500} value={settings.sweepSeconds} disabled={blocked}
        logarithmic coarse={2} fine={1.01} onChange={sweepSeconds => change({ sweepSeconds })} /> :
        <>
          {program?.manner !== "frequency" && <Dial label="Stop level (dBm)" unit="" min={-110} max={20} disabled={blocked}
            coarse={1} fine={0.1} value={step.stopDbm} onChange={stopDbm => update({ sequence: { ...step, stopDbm } })} />}
          <Dial label="Points" unit="" min={2} max={65535} value={step.points} disabled={blocked}
            coarse={10} fine={1} onChange={points => update({ sequence: { ...step, points } })} />
          <Dial label="Dwell time" unit="s" min={dwell} max={100} disabled={blocked} logarithmic
            coarse={2} fine={1.01} value={step.dwellSeconds} onChange={dwellSeconds => update({ sequence: { ...step, dwellSeconds } })} />
        </>}
    </div>}
    {rows.length > 0 && <>
      <table aria-label="Sweep list">
        <thead><tr><th>Point</th><th>Frequency</th><th>Level</th><th>Dwell</th></tr></thead>
        <tbody>{rows.slice(page * 8, (page + 1) * 8).map((row, i) =>
        {
          const index = page * 8 + i + 1;
          return <tr key={index} aria-current={index === point}>
            <td>{index}</td><td>{quantity(row.frequencyHz, "Hz")}</td>
            <td>{row.levelDbm} dBm</td><td>{quantity(row.dwellSeconds, "s")}</td>
          </tr>;
        })}</tbody>
      </table>
      {rows.length > 8 && <div className="bench-keys">
        <PanelKey disabled={page === 0} onPress={() => setPage(page - 1)}>Previous</PanelKey>
        <small>{rows.length} points</small>
        <PanelKey disabled={(page + 1) * 8 >= rows.length} onPress={() => setPage(page + 1)}>Next</PanelKey>
      </div>}
    </>}
    {sweep && <RFScan settings={settings.scan} status={scan} discrete={!!program} disabled={blocked}
      change={scan => change({ scan })} event={event} />}
  </section>;
}
