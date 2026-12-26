import { SensorConversion } from "./SensorConversion";
import { PanelKey } from "./controls/PanelControls";
import { readingText } from "./controls/units";
import { compareLimits, derivedReading, unit, voltageMode, type Operation, type References } from "./meterMath";
import type { BenchMeter, StatisticsControl } from "./types";

export function MeterMath({ refs, change, reading, held, statistics, control, slot, secondary }: {
  secondary?: References["mode"];
  slot: number;
  refs: References; change: (next: References) => void; reading?: BenchMeter["reading"]; held: boolean;
  statistics: BenchMeter["statistics"]; control: (action: StatisticsControl) => void;
})
{
  const alternate = !!secondary && secondary !== refs.mode;
  const verdict = compareLimits(refs, reading);
  const label = unit(refs.mode);
  const result = derivedReading(refs, reading);
  const relative = refs.operation === "relative";
  const canCapture = reading?.type === "value" && reading.unit === unit(refs.mode) && Number.isFinite(reading.value);
  const display = result && "value" in result
    ? relative ? readingText(result.value, result.unit) :
      (result.value === -Infinity ? "−∞" : Number(result.value.toFixed(5))) + " " + result.unit
    : "—";

  return <fieldset className="dmm-math" disabled={held}>
    <label>Math
      <select value={refs.operation} onChange={event => change({ ...refs, operation: event.target.value as Operation })}>
        <option value="off">Off</option>
        <option value="relative">REL</option>
        <option disabled={alternate} value="statistics">Statistics</option>
        <option disabled={!!secondary} value="limits">Pass / Fail</option>
        <option value="sensor" disabled={alternate || !["dcVolts", "dcAmperes", "resistance"].includes(refs.mode)}>Sensor</option>
        {!alternate && voltageMode(refs.mode) && <><option>dBm</option><option>dB</option></>}
      </select>
    </label>
    {refs.operation === "sensor"
      ? <SensorConversion refs={refs} change={change} reading={reading} slot={slot} />
      : refs.operation === "statistics" ? <>
      <strong aria-label="Sample count">{statistics?.count ?? 0} samples</strong>
      <dl>
        {(["minimum", "average", "maximum"] as const).map(field =>
          <div key={field}><dt>{field}</dt><dd>{statistics?.count ? readingText(statistics[field], label) : "—"}</dd></div>)}
      </dl>
      <div>
        <PanelKey disabled={held || !statistics} onPress={() => control(statistics?.paused ? "resume" : "pause")}>
          {statistics?.paused ? "Resume" : "Pause"}
        </PanelKey>
        <PanelKey disabled={held || !statistics} onPress={() => control("clear")}>Clear</PanelKey>
      </div>
    </> : refs.operation === "limits" ? <>
      <strong aria-label="Limit result">{verdict}</strong>
      <label>Lower ({label})
        <input type="number" step="any" value={refs.lower} onChange={event => change({ ...refs, lower: event.target.value })} />
      </label>
      <label>Upper ({label})
        <input type="number" step="any" value={refs.upper} onChange={event => change({ ...refs, upper: event.target.value })} />
      </label>
      {verdict === "Invalid" && <small role="alert">Enter both limits with the lower limit at or below the upper.</small>}
    </> : refs.operation !== "off" && <>
      <strong aria-label="Math reading">{relative ? "REL " : ""}{display}</strong>
      {relative ? <>
        <label>Reference ({unit(refs.mode)})
          <input type="number" step="any" value={refs.zero}
            onChange={event => change({ ...refs, zero: event.target.value })} />
        </label>
        <div>
          <PanelKey disabled={!canCapture || held} onPress={() =>
          {
            if (canCapture) { change({ ...refs, zero: String(reading.value) }); }
          }}>Capture</PanelKey>
          <PanelKey disabled={held} onPress={() => change({ ...refs, zero: "", operation: "off" })}>Clear</PanelKey>
        </div>
      </> : <>
        <label>Reference (Ω)
          <input type="number" min="2" max="8000" step="any" value={refs.resistance}
            onChange={event => change({ ...refs, resistance: event.target.value })} />
        </label>
        {refs.operation === "dB" ? <label>Reference (dBm)
          <input type="number" min="-120" max="120" step="any" value={refs.level}
            onChange={event => change({ ...refs, level: event.target.value })} />
        </label> : <small>Calculation only. Input load unchanged.</small>}
      </>}
      {result && "error" in result && <small role="alert">{result.error}</small>}
    </>}
  </fieldset>;
}
