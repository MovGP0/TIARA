import { Rsx } from "../Rsx";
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
  type ThresholdCommand = { type: "DefaultsCommand" } | { type: "PercentCommand"; percent: boolean }
    | { type: "MethodCommand"; method: Thresholds["method"] };
  function send(command: ThresholdCommand)
  {
    switch (command.type)
    {
      case "DefaultsCommand": apply(defaults); break;
      case "PercentCommand": apply(command.percent ? { percent: true, lower: 10, middle: 50, upper: 90 } :
        { percent: false, lower: -1, middle: 0, upper: 1 }); break;
      case "MethodCommand": apply({ method: command.method }); break;
    }
  }
  const slots = Object.fromEntries((["lower", "middle", "upper", "base", "top"] as const).map(key =>
  {
    const absolute = key === "top" || key === "base";
    return [key, <Entry label={key[0].toUpperCase() + key.slice(1)} value={t[key]} unit={absolute || !t.percent ? label : "%"}
      set={value => apply({ [key]: value })} accept={value => ordered({ ...t, [key]: value })} />];
  }));
  return <Rsx view="AnalysisThresholds" snapshot={{ source: name(source), label, percent: t.percent, method: t.method }}
    send={send} slots={slots} />;
}

export function Measurements({ model, traces, rows, zoom, stamp }: {
  model: Session; traces: (Signal | undefined)[]; rows: ReturnType<typeof results>; zoom: boolean; stamp?: number;
})
{
  const { choice, update } = model;
  const pair = paired(choice.key);
  const added = model.items.some(({ choice: c }) => c.key === choice.key && c.a === choice.a &&
    (!pair || (c.b === choice.b && c.first === choice.first && c.second === choice.second)));
  type MeasurementCommand = { type: "QuantityCommand"; quantity: Quantity }
    | { type: "EdgeCommand"; field: "first" | "second"; edge: Edge }
    | { type: "RegionCommand"; zoom: boolean }
    | { type: "AddCommand" | "ResetCommand" } | { type: "RemoveCommand"; index: number };
  function send(command: MeasurementCommand)
  {
    update(() =>
    {
      switch (command.type)
      {
        case "QuantityCommand": choice.key = command.quantity; break;
        case "EdgeCommand": choice[command.field] = command.edge; break;
        case "RegionCommand": model.zoom = command.zoom; model.reset(); break;
        case "AddCommand": model.items.push({ choice: { ...choice }, stats: new Statistics() }); break;
        case "ResetCommand": model.reset(stamp); break;
        case "RemoveCommand": model.items.splice(command.index, 1); break;
      }
    });
  }
  const readings = rows.map(({ choice: c, stats, value }) =>
  {
    const symbol = unit(c.key, traces[c.a]?.unit ?? "V");
    const fmt = (v?: number) => formatted(v, symbol);
    const title = names[c.key] + " · " + name(c.a) + (paired(c.key) ?
      (c.first === "rising" ? "↑" : "↓") + " " + name(c.b) + (c.second === "rising" ? "↑" : "↓") : "");
    const data = stats.result;
    return { title, value: fmt(value), data: data && { count: data.count, min: fmt(data.min), max: fmt(data.max),
      mean: fmt(data.mean), deviation: fmt(data.ac) } };
  });
  const bank = (source: number) => <ThresholdBank key={source} model={model} source={source} label={traces[source]?.unit ?? "V"} />;
  return <Rsx view="AnalysisMeasurements" send={send} snapshot={{
    quantity: choice.key, names: Object.entries(names), pair, first: choice.first, second: choice.second, added,
    zoom: model.zoom, available: zoom, readings,
  }} slots={{
    a: <Source label="Source A" value={choice.a} traces={traces} set={v => update(() => { choice.a = v; })} />,
    b: <Source label="Source B" value={choice.b} traces={traces} set={v => update(() => { choice.b = v; })} />,
    primary: bank(choice.a), secondary: pair && choice.a !== choice.b && bank(choice.b),
    window: <Entry label="Statistics window" value={model.window} accept={n => Number.isInteger(n) && n >= 2 && n <= 100000}
      set={n => update(() => { model.window = n; model.reset(); })} />,
  }} />;
}

export function Tracking({ model, traces }: { model: Session; traces: (Signal | undefined)[] })
{
  const { tracking, update } = model;
  const { axis, linked } = tracking;
  const points = tracking.cursors.map(c => track(traces[c.source], axis, c));
  const [a, b] = points;
  type TrackingCommand = { type: "AxisCommand"; axis: typeof axis } | { type: "LinkCommand" };
  function send(command: TrackingCommand)
  {
    update(() =>
    {
      if (command.type === "LinkCommand") { tracking.linked = !linked; return; }
      points.forEach((point, i) =>
      {
        if (point) { Object.assign(tracking.cursors[i], { seconds: point.seconds, value: point.value }); }
      });
      tracking.axis = command.axis;
    });
  }
  const slots = Object.fromEntries(tracking.cursors.map((cursor, i) =>
  {
    const label = i ? "B" : "A";
    return ["cursor" + i, axis !== "off" && <>
      <Source label={"Cursor " + label} value={cursor.source} traces={traces} set={v => update(() => { cursor.source = v; })} />
      <Entry label={label + (axis === "seconds" ? " time" : " level")} value={cursor[axis]}
        unit={axis === "seconds" ? "s" : traces[cursor.source]?.unit ?? "V"} set={n => update(() => move(tracking, i, n))} />
      {axis === "value" && <Entry label={label + " nearest to"} value={cursor.seconds} unit="s"
        set={v => update(() => { cursor.seconds = v; })} />}
    </>];
  }));
  return <Rsx view="AnalysisTracking" snapshot={{
    axis, linked, hits: points.map(hit => hit ? formatted(hit.seconds, "s") + " · " + formatted(hit.value, hit.unit) : "No intersection"),
    delta: a && b && formatted(b.seconds - a.seconds, "s") +
      (a.unit === b.unit ? " · ΔY " + formatted(b.value - a.value, a.unit) : ""),
  }} send={send} slots={slots} />;
}
