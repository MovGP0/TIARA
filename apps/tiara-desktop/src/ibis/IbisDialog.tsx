import { useEffect, useMemo, useState } from "react";
import { readingText } from "../instruments/controls/units";
import { Dialog } from "../shared/Dialog";
import type { IbisDetails, IbisDraft, IbisSelection } from "./types";
import "./ibis.css";

interface Props
{
  draft: IbisDraft;
  inspect: (spec: IbisSelection) => Promise<IbisDetails>;
  place: (spec: IbisSelection) => Promise<void>;
  cancel: () => void;
}

type Preview = { spec: IbisSelection; details?: IbisDetails; error?: string };

const message = (error: unknown) => error instanceof Error ? error.message : String(error);

function ModelDetails({ data }: { data: IbisDetails })
{
  const { power, ground } = data;
  return <section className="ibis-info" aria-label="Model details">
    <h3>Connections</h3>
    <dl className="ibis-terminals">
      <dt>SIG</dt><dd>Signal net</dd>
      <dt>LO</dt><dd>Ground · {readingText(ground, "V")}</dd>
      {power !== null && <><dt>HI</dt><dd>Supply · {readingText(power, "V")}</dd></>}
      {data.kind === "driver" && <>
        <dt>DATA</dt><dd>{data.inverting ? "Inverting" : "Non-inverting"}</dd>
        {data.enableActiveHigh !== null && <><dt>EN</dt><dd>{data.enableActiveHigh ? "Active high" : "Active low"}</dd></>}
        {data.groundClamp !== null && <><dt>GC</dt><dd>Low clamp · {readingText(data.groundClamp, "V")}</dd></>}
        {data.powerClamp !== null && <><dt>PC</dt><dd>High clamp · {readingText(data.powerClamp, "V")}</dd></>}
      </>}
      {data.kind === "terminator" && data.groundReference !== null &&
        <><dt>GREF</dt><dd>Low reference · {readingText(data.groundReference, "V")}</dd></>}
    </dl>
    <h3>Electrical values</h3>
    <dl>
      <dt>Pin resistance</dt><dd>{readingText(data.resistance, "Ω")}</dd>
      <dt>Pin inductance</dt><dd>{readingText(data.inductance, "H")}</dd>
      <dt>Pin capacitance</dt><dd>{readingText(data.capacitance, "F")}</dd>
      <dt>Die capacitance</dt><dd>{readingText(data.dieCapacitance, "F")}</dd>
      {(data.kind === "receiver" || (data.kind === "driver" && data.bidirectional)) && <>
        {data.inputLow !== null && <><dt>Input low</dt><dd>{readingText(data.inputLow, "V")}</dd></>}
        {data.inputHigh !== null && <><dt>Input high</dt><dd>{readingText(data.inputHigh, "V")}</dd></>}
      </>}
      {data.kind === "driver" && <>
        <dt>Rise (20–80%)</dt><dd>{readingText(data.riseSeconds, "s")}</dd>
        <dt>Fall (80–20%)</dt><dd>{readingText(data.fallSeconds, "s")}</dd>
        <dt>Ramp test load</dt><dd>{readingText(data.loadOhms, "Ω")}</dd>
      </>}
      {data.kind === "terminator" && <>
        {data.rgnd !== null && <><dt>Rgnd</dt><dd>{readingText(data.rgnd, "Ω")}</dd></>}
        {data.rpower !== null && <><dt>Rpower</dt><dd>{readingText(data.rpower, "Ω")}</dd></>}
        {data.rac !== null && <><dt>Rac</dt><dd>{readingText(data.rac, "Ω")}</dd></>}
        {data.cac !== null && <><dt>Cac</dt><dd>{readingText(data.cac, "F")}</dd></>}
      </>}
    </dl>
  </section>;
}

function connectionHint(data: IbisDetails)
{
  switch (data.kind)
  {
    case "driver":
      if (data.bidirectional)
      {
        return `Drive DATA and EN with 0 V or 1 V relative to LO. Set EN to ${data.enableActiveHigh ? "0 V" : "1 V"} to receive on SIG. The input load and clamps stay connected.`;
      }
      return data.enableActiveHigh === null
        ? "Drive DATA with 0 V or 1 V relative to LO. The output follows a first-order approximation of the measured ramp."
        : `Drive DATA and EN with 0 V or 1 V relative to LO. Set EN to ${data.enableActiveHigh ? "0 V" : "1 V"} for high impedance. The clamps remain connected.`;
    case "terminator": return data.packageOnly
      ? "This pin has package parasitics only. The model declares no termination resistor or clamp."
      : "Connect the signal to SIG and the return to LO. Wire each additional reference to the indicated voltage.";
    case "receiver": return "Use voltages within the measured clamp ranges. TIARA embeds the input load in the draft.";
  }
}

export function IbisDialog({ draft, inspect, place, cancel }: Props)
{
  const catalog = useMemo(() =>
  {
    const types = new Map(draft.models);
    const selectors = new Map(draft.selectors.map(s => [s.name, s.choices]));
    const inputs = new Set(draft.models.filter(([, type]) => type.toLowerCase() === "input").map(([name]) => name));
    const supported = new Set(draft.models.filter(([, type]) => ["input", "output", "3-state", "i/o", "terminator"].includes(type.toLowerCase())).map(([name]) => name));
    const inputModels = new Set(inputs);
    const preferred = new Map(draft.selectors.map(s =>
    {
      const input = s.choices.findIndex(([model]) => inputs.has(model));
      if (input >= 0) { inputModels.add(s.name); }
      return [s.name, input >= 0 ? input : s.choices.findIndex(([model]) => supported.has(model))] as const;
    }));
    const pickPin = (component: number) =>
    {
      const pins = draft.components[component].pins;
      const input = pins.findIndex(p => inputModels.has(p.model));
      if (input >= 0) { return input; }
      return Math.max(0, pins.findIndex(p => supported.has(p.model) || (preferred.get(p.model) ?? -1) >= 0));
    };
    const pickModel = (key: string) => Math.max(0, preferred.get(key) ?? 0);
    return { types, selectors, pickPin, pickModel };
  }, [draft]);
  const [componentIndex, setComponent] = useState(0);
  const component = draft.components[componentIndex];
  const [pinIndex, setPin] = useState(() => catalog.pickPin(0));
  const pin = component.pins[pinIndex];
  const [choice, setChoice] = useState(() => catalog.pickModel(pin.model));
  const [corner, setCorner] = useState<IbisSelection["corner"]>("typical");
  const choices = catalog.selectors.get(pin.model) ?? [[pin.model, ""]];
  const [model, description] = choices[choice] ?? ["", ""];
  const spec = useMemo<IbisSelection>(() => ({ token: draft.token, component: component.name, pin: pin.number, model, corner }),
    [draft.token, component.name, pin.number, model, corner]);
  const [preview, setPreview] = useState<Preview>();
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState("");
  useEffect(() =>
  {
    let current = true;
    setFailure("");
    inspect(spec).then(
      details => { if (current) { setPreview({ spec, details }); } },
      error => { if (current) { setPreview({ spec, error: message(error) }); } });
    return () => { current = false; };
  }, [spec, inspect]);
  const active = preview?.spec === spec ? preview : undefined;
  function selectPin(index: number, part = component)
  {
    setPin(index);
    setChoice(catalog.pickModel(part.pins[index].model));
  }
  async function submit()
  {
    if (!active?.details || busy) { return; }
    setBusy(true);
    setFailure("");
    try { await place(spec); }
    catch (error) { setBusy(false); setFailure(message(error)); }
  }
  const data = active?.details;
  const label = data?.kind === "driver" && data.bidirectional ? "I/O buffer" : data?.kind ?? "model";
  return <Dialog title="Import IBIS model" className="ibis-dialog" busy={busy} submitLabel={`Place ${label}`}
    submitDisabled={!active?.details} error={failure || active?.error || ""} onCancel={cancel}
    onSubmit={() => void submit()} showHelp={false} helpAvailable={false}>
    <p className="ibis-file" title={draft.file}>{draft.file}</p>
    <div className="ibis-columns">
      <div className="ibis-choices">
        <label>Component
          <select value={componentIndex} onChange={event =>
          {
            const index = Number(event.target.value);
            setComponent(index);
            selectPin(catalog.pickPin(index), draft.components[index]);
          }}>
            {draft.components.map((part, i) => <option key={i} value={i}>{part.name}</option>)}
          </select>
        </label>
        <label>Pin and signal
          <select value={pinIndex} onChange={event => selectPin(Number(event.target.value))}>
            {component.pins.map((p, i) => <option key={i} value={i}>{p.number} · {p.signal}</option>)}
          </select>
        </label>
        <label>Model
          <select value={choice} onChange={event => setChoice(Number(event.target.value))}>
            {choices.map(([name], i) => <option key={i} value={i}>{name}{catalog.types.has(name) ? " · " + catalog.types.get(name) : ""}</option>)}
          </select>
        </label>
        {description && <span className="ibis-description">{description}</span>}
        <label>Process corner
          <select value={corner} onChange={event => setCorner(event.target.value as IbisSelection["corner"])}>
            <option value="typical">Typical</option><option value="minimum">Minimum</option><option value="maximum">Maximum</option>
          </select>
        </label>
      </div>
      {data ? <ModelDetails data={data} /> :
        <section className="ibis-info" role="status">{active?.error ? "Choose a supported model and corner." : "Checking model…"}</section>}
    </div>
    {data && <p className="ibis-hint">{connectionHint(data)}</p>}
  </Dialog>;
}
