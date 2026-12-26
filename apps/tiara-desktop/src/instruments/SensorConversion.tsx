import { useState } from "react";
import { useUnit } from "./DeviceContext";
import { PanelKey } from "./controls/PanelControls";
import { unit, type References } from "./meterMath";
import { curveError, newCurve, SensorLibrary, sensorValue, type SensorCurve } from "./sensorCurve";
import type { BenchMeter } from "./types";

function saved(library: SensorLibrary)
{
  try { return { list: library.load(), error: "" }; }
  catch { return { list: [], error: "Cannot read this meter’s saved sensors." }; }
}

export function SensorConversion({ refs, change, reading, slot }: {
  refs: References; change: (next: References) => void; reading?: BenchMeter["reading"]; slot: number;
})
{
  const owner = useUnit()?.runtime.slot ?? slot;
  const [library] = useState(() => new SensorLibrary(owner, refs.mode));
  const [catalog, setCatalog] = useState(() => saved(library));
  const active = catalog.list.find(item => item.name === refs.sensor);
  const [draft, setDraft] = useState<SensorCurve>(() => active ?? newCurve());
  const [edit, setEdit] = useState(!active);
  const [failure, setFailure] = useState("");
  const message = curveError(draft);
  const input = reading?.type === "value" && reading.unit === unit(refs.mode) ? reading.value : undefined;
  const result = input === undefined || message ? undefined : sensorValue(draft, input);

  function recall(name: string)
  {
    const item = catalog.list.find(curve => curve.name === name);
    setDraft(item ?? newCurve());
    change({ ...refs, sensor: name });
    setFailure("");
    setEdit(!item);
  }

  function save()
  {
    try
    {
      setCatalog({ list: library.save(draft, refs.sensor), error: "" });
      change({ ...refs, sensor: draft.name.trim() });
      setFailure("");
      setEdit(false);
    }
    catch (error) { setFailure(error instanceof Error ? error.message : "Unable to save this sensor."); }
  }

  function update(index: number, column: "input" | "quantity", value: string)
  {
    setDraft({ ...draft, pairs: draft.pairs.map((pair, i) => i === index ? { ...pair, [column]: value } : pair) });
  }

  return <>
    <strong aria-label="Sensor reading">{input === undefined || message ? "—" : result === undefined
      ? "Outside curve" : Number(result.toPrecision(6)) + " " + draft.unit.trim()}</strong>
    <label>Saved sensor
      <select value={refs.sensor} onChange={event => recall(event.target.value)}>
        <option value="">New sensor</option>
        {catalog.list.map(curve => <option key={curve.name}>{curve.name}</option>)}
      </select>
    </label>
    {edit ? <>
      <small>Linear interpolation · preview</small>
      <label>Sensor name<input maxLength={48} value={draft.name}
        onChange={event => setDraft({ ...draft, name: event.target.value })} /></label>
      <label>Output unit<input value={draft.unit} placeholder="°C"
        onChange={event => setDraft({ ...draft, unit: event.target.value })} /></label>
      <div className="dmm-pairs">
        <span>Measured ({unit(refs.mode)})</span><span>Quantity</span><span />
        {draft.pairs.map((pair, i) => <div key={i}>
          <input type="number" step="any" aria-label={"Measured " + (i + 1)} value={pair.input}
            onChange={event => update(i, "input", event.target.value)} />
          <input type="number" step="any" aria-label={"Quantity " + (i + 1)} value={pair.quantity}
            onChange={event => update(i, "quantity", event.target.value)} />
          <button type="button" aria-label={"Remove pair " + (i + 1)} disabled={draft.pairs.length <= 2}
            onClick={() => setDraft({ ...draft, pairs: draft.pairs.filter((_, n) => n !== i) })}>×</button>
        </div>)}
      </div>
      <PanelKey onPress={() => setDraft({ ...draft, pairs: [...draft.pairs, { input: "", quantity: "" }] })}>Add pair</PanelKey>
      <div>
        <PanelKey disabled={!!message || !!catalog.error} onPress={save}>Save</PanelKey>
        {active && <PanelKey onPress={() => recall(refs.sensor)}>Cancel</PanelKey>}
      </div>
      <small className="dmm-sensor-help">DCV, DCI and two-wire Ω only. Frequency, four-wire, thermocouple and nonlinear conversion are unavailable.</small>
    </> : <PanelKey onPress={() => setEdit(true)}>Edit sensor</PanelKey>}
    {(catalog.error || failure || (edit && message)) && <small role="alert">{catalog.error || failure || message}</small>}
  </>;
}
