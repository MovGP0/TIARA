import { PanelKey } from "../controls/PanelControls";
import { defaults, names, ordered, unit, type Edge, type Quantity, type Signal, type Thresholds } from "./measurements";
import { move, track } from "./tracking";
import { formatted, name, Entry, Source } from "./Fields";
import { paired, type Session, type results } from "./session";
import { Statistics } from "./accumulate";

function ThresholdBank({ model, source, label }: { model: Session; source: number; label: string })
{
  const t = model.levels[source];
  const apply = (changes: Partial<Thresholds>) => model.update(() =>
  {
    model.levels[source] = { ...t, ...changes };
    for (const { choice, stats } of model.items)
    {
      if (choice.a === source || (paired(choice.key) && choice.b === source)) { stats.reset(); }
    }
  });
  return <details>
    <summary>{name(source)} thresholds · {t.percent ? "%" : label}</summary>
    <div className="sa-grid">
      <label>Threshold type<select value={t.percent ? "%" : "absolute"} onChange={event =>
        apply(event.target.value === "%" ? { percent: true, lower: 10, middle: 50, upper: 90 } :
          { percent: false, lower: -1, middle: 0, upper: 1 })}>
        <option value="%">Percent</option><option value="absolute">Absolute</option>
      </select></label>
      <label>Top / base<select value={t.method} onChange={event => apply({ method: event.target.value as Thresholds["method"] })}>
        <option value="auto">Plateaus</option><option value="extrema">Extrema</option><option value="manual">Manual</option>
      </select></label>
      {(["lower", "middle", "upper", "base", "top"] as const).map(key =>
      {
        const absolute = key === "top" || key === "base";
        return absolute && t.method !== "manual" ? null :
          <Entry key={key} label={key[0].toUpperCase() + key.slice(1)} value={t[key]} unit={absolute || !t.percent ? label : "%"}
            set={value => apply({ [key]: value })} accept={value => ordered({ ...t, [key]: value })} />;
      })}
      <PanelKey onPress={() => apply(defaults)}>Defaults</PanelKey>
    </div>
    <small>Keep lower &lt; middle &lt; upper. Percent thresholds span base to top.</small>
  </details>;
}

export function Measurements({ model, traces, rows, zoom, stamp }: {
  model: Session; traces: (Signal | undefined)[]; rows: ReturnType<typeof results>; zoom: boolean; stamp?: number;
})
{
  const { choice, update } = model;
  const pair = paired(choice.key);
  const added = model.items.some(({ choice: c }) => c.key === choice.key && c.a === choice.a &&
    (!pair || (c.b === choice.b && c.first === choice.first && c.second === choice.second)));
  return <>
    <div className="sa-grid">
      <Source label="Source A" value={choice.a} traces={traces} set={v => update(() => { choice.a = v; })} />
      <label>Measurement<select value={choice.key} onChange={event => update(() => { choice.key = event.target.value as Quantity; })}>
        {Object.entries(names).map(([key, title]) => <option key={key} value={key}>{title}</option>)}
      </select></label>
      {pair && <>
        <Source label="Source B" value={choice.b} traces={traces} set={v => update(() => { choice.b = v; })} />
        {(["first", "second"] as const).map((edge, i) => <label key={edge}>Edge {i ? "B" : "A"}
          <select value={choice[edge]} onChange={event => update(() => { choice[edge] = event.target.value as Edge; })}>
            <option value="rising">Rising</option><option value="falling">Falling</option>
          </select>
        </label>)}
      </>}
      <PanelKey disabled={added} onPress={() => update(() =>
        model.items.push({ choice: { ...choice }, stats: new Statistics() }))}>Add result</PanelKey>
      <label>Measure region<select value={model.zoom ? "zoom" : "main"} onChange={event => update(() =>
        { model.zoom = event.target.value === "zoom"; model.reset(); })}>
        <option value="main">Main</option><option value="zoom" disabled={!zoom}>Zoom</option>
      </select></label>
    </div>
    {pair && <small>First complete edges, B minus A. Phase uses A’s first cycle, wrapped to [−180°, 180°).</small>}
    {model.zoom && !zoom && <small>Enable zoom or switch to Main.</small>}
    <ThresholdBank key={choice.a} model={model} source={choice.a} label={traces[choice.a]?.unit ?? "V"} />
    {pair && choice.a !== choice.b &&
      <ThresholdBank key={choice.b} model={model} source={choice.b} label={traces[choice.b]?.unit ?? "V"} />}
    {!!rows.length && <>
      <div className="sa-grid">
        <Entry label="Statistics window" value={model.window} accept={n => Number.isInteger(n) && n >= 2 && n <= 100000}
          set={n => update(() => { model.window = n; model.reset(); })} />
        <PanelKey onPress={() => update(() => model.reset(stamp))}>Reset statistics</PanelKey>
      </div>
      {rows.map(({ choice: c, stats, value }, i) =>
      {
        const symbol = unit(c.key, traces[c.a]?.unit ?? "V");
        const fmt = (v?: number) => formatted(v, symbol);
        const title = names[c.key] + " · " + name(c.a) + (paired(c.key) ?
          (c.first === "rising" ? "↑" : "↓") + " " + name(c.b) + (c.second === "rising" ? "↑" : "↓") : "");
        const data = stats.result;
        return <div key={i} className="sa-result">
          <button type="button" aria-label={"Remove " + title} onClick={() => update(() => model.items.splice(i, 1))}>×</button>
          {title}<output>{fmt(value)}</output>
          {data ? <small>n {data.count} · Min {fmt(data.min)} · Max {fmt(data.max)}<br />
            Mean {fmt(data.mean)} · σ {fmt(data.ac)}</small> : <small>No samples</small>}
        </div>;
      })}
      <small>Times relative to trigger or record centre. Pulses need both edges. A dash means insufficient data.</small>
    </>}
  </>;
}

export function Tracking({ model, traces }: { model: Session; traces: (Signal | undefined)[] })
{
  const { tracking, update } = model;
  const { axis, linked } = tracking;
  const points = tracking.cursors.map(c => track(traces[c.source], axis, c));
  const [a, b] = points;
  return <>
    <div className="sa-grid">
      <label>Tracking<select value={axis} onChange={event => update(() =>
      {
        points.forEach((point, i) =>
        {
          if (point) { Object.assign(tracking.cursors[i], { seconds: point.seconds, value: point.value }); }
        });
        tracking.axis = event.target.value as typeof axis;
      })}>
        <option value="off">Off</option><option value="seconds">X → Y</option><option value="value">Y → X</option>
      </select></label>
      <PanelKey disabled={axis === "off"} pressed={linked} onPress={() => update(() => { tracking.linked = !linked; })}>
        Link cursors
      </PanelKey>
    </div>
    {axis !== "off" && tracking.cursors.map((cursor, i) =>
    {
      const label = i ? "B" : "A";
      const hit = points[i];
      return <div key={label} className="sa-result">
        <div className="sa-grid">
          <Source label={"Cursor " + label} value={cursor.source} traces={traces} set={v => update(() => { cursor.source = v; })} />
          <Entry label={label + (axis === "seconds" ? " time" : " level")} value={cursor[axis]}
            unit={axis === "seconds" ? "s" : traces[cursor.source]?.unit ?? "V"} set={n => update(() => move(tracking, i, n))} />
          {axis === "value" && <Entry label={label + " nearest to"} value={cursor.seconds} unit="s"
            set={v => update(() => { cursor.seconds = v; })} />}
        </div>
        <output>{hit ? formatted(hit.seconds, "s") + " · " + formatted(hit.value, hit.unit) : "No intersection"}</output>
      </div>;
    })}
    {a && b && <small>Δt {formatted(b.seconds - a.seconds, "s")}
      {a.unit === b.unit && " · ΔY " + formatted(b.value - a.value, a.unit)}</small>}
    <small>Times relative to trigger or record centre. Y → X chooses the nearest intersection, earlier on a tie.</small>
  </>;
}
