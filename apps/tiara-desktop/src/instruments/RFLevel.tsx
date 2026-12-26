import { useLayoutEffect, useRef, useState } from "react";
import { Dial } from "./controls/Dial";
import { PanelKey } from "./controls/PanelControls";
import { quantity } from "./controls/units";
import type { RFLevelSettings, RFSettings } from "./rfTypes";
import { readFlatness } from "./rfFlatness";

interface Props
{
  settings: RFSettings;
  disabled: boolean;
  change: (patch: Partial<RFSettings>) => void;
}

type Unit = RFLevelSettings["unit"];
const initial: RFLevelSettings = { unit: "dbm", enabled: false, rows: [] };
const labels = { dbm: "dBm", dbmv: "dBmV", dbuv: "dBµV", volts: "V", watts: "W" };
// At 1 mW into 50 Ω, V² = 0.05. Changing the voltage reference to
// millivolts or microvolts adds 60 or 120 dB to 10 log10(V²).
const offsets = { dbm: 0, dbmv: 30 + 10 * Math.log10(50), dbuv: 90 + 10 * Math.log10(50) };

function nominal(unit: Unit, dbm: number)
{
  const power = 10 ** ((dbm - 30) / 10);
  if (unit === "watts") { return power; }
  if (unit === "volts") { return Math.sqrt(50 * power); }
  return dbm + offsets[unit];
}

function toDbm(unit: Unit, value: number)
{
  const result = unit === "watts" ? 10 * Math.log10(value * 1000) :
    unit === "volts" ? 10 * Math.log10(value ** 2 * 1000 / 50) : value - offsets[unit];
  // The dial validates against converted bounds and rounds at each detent.
  return Math.min(20, Math.max(-110, Number(result.toPrecision(14))));
}

export function nominalText(level: RFSettings["level"], dbm: number)
{
  const unit = level?.unit ?? "dbm";
  const value = Number(nominal(unit, dbm).toPrecision(8));
  return value + " " + labels[unit];
}

export function RFLevel({ settings, disabled, change }: Props)
{
  const level = settings.level ?? initial;
  const { unit, rows, enabled } = level;
  const [page, setPage] = useState(0);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");
  const linear = unit === "volts" || unit === "watts";
  const update = (patch: Partial<RFLevelSettings>) => change({ level: { ...level, ...patch } });
  // A file read must not undo changes made to the carrier while it was
  // pending, or update another instrument after this panel closes.
  const current = useRef<typeof update | null>(null);
  useLayoutEffect(() =>
  {
    current.current = disabled ? null : update;
    return () => { current.current = null; };
  });

  async function load(file: File)
  {
    setLoading(true);
    try
    {
      if (file.size > 8 * 1024 * 1024) { throw new Error("Use a flatness file up to 8 MiB."); }
      const rows = readFlatness(await file.text());
      current.current?.({ rows, enabled: false });
      setError("");
      setPage(0);
    }
    catch (why) { setError(why instanceof Error ? why.message : String(why)); }
    finally { setLoading(false); }
  }

  return <>
    <Dial key={unit} label={"Level (" + labels[unit] + ")"} unit={linear ? labels[unit] : ""}
      min={nominal(unit, -110)} max={nominal(unit, 20)} value={nominal(unit, settings.levelDbm)}
      disabled={disabled} logarithmic={linear} coarse={linear ? 2 : 1} fine={linear ? 1.01 : 0.1}
      onChange={value => change({ levelDbm: toDbm(unit, value) })} />
    <section className="rf-group" aria-label="RF level" style={{ flexBasis: "100%", minWidth: 0 }}>
      <div className="bench-keys">
        <label>Level unit<select value={unit} disabled={disabled || loading}
          onChange={e => update({ unit: e.target.value as Unit })}>
          <option value="dbm">dBm</option><option value="dbmv">dBmV</option><option value="dbuv">dBµV</option>
          <option value="volts">Volts RMS</option><option value="watts">Watts</option>
        </select></label>
        <label className="rf-file">Load flatness<input type="file" accept=".csv,.txt" aria-label="Load flatness"
          disabled={disabled || loading} onChange={e =>
          {
            const file = e.target.files?.[0];
            e.target.value = "";
            if (file) { void load(file); }
          }} /></label>
        <PanelKey pressed={enabled} disabled={disabled || loading || !rows.length}
          onPress={() => update({ enabled: !enabled })}>Flatness</PanelKey>
      </div>
      {error && <span role="alert">{error}</span>}
      {rows.length === 0 ? <small>Load frequency and correction pairs (Hz, dB) or a numbered RIGOL list.</small> : <>
        <table aria-label="Flatness list">
          <thead><tr><th>Point</th><th>Frequency</th><th>Correction</th></tr></thead>
          <tbody>{rows.slice(page * 6, (page + 1) * 6).map((row, i) =>
            <tr key={row.frequencyHz}>
              <td>{page * 6 + i + 1}</td><td>{quantity(row.frequencyHz, "Hz", 15)}</td>
              <td>{row.correctionDb > 0 && "+"}{row.correctionDb} dB</td>
            </tr>)}</tbody>
        </table>
        {rows.length > 6 && <div className="bench-keys">
          <PanelKey disabled={page === 0} onPress={() => setPage(page - 1)}>Previous points</PanelKey>
          <small>{rows.length} points</small>
          <PanelKey disabled={(page + 1) * 6 >= rows.length} onPress={() => setPage(page + 1)}>Next points</PanelKey>
        </div>}
        <div className="bench-keys">
          <small>{enabled ? "UF on · Output corrected. Display stays nominal." : "UF off · List loaded."}</small>
          <PanelKey disabled={disabled || loading} onPress={() =>
          {
            setError("");
            setPage(0);
            update({ enabled: false, rows: [] });
          }}>Clear list</PanelKey>
        </div>
      </>}
    </section>
  </>;
}
