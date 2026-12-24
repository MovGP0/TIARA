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

function Receiver({ data }: { data: IbisDetails })
{
  const { power, ground, inputLow, inputHigh } = data;
  return <section className="ibis-info" aria-label="Receiver details">
    <h3>Connections</h3>
    <dl className="ibis-terminals">
      <dt>SIG</dt><dd>Signal net</dd>
      <dt>LO</dt><dd>Ground · {readingText(ground, "V")}</dd>
      {power !== null && <><dt>HI</dt><dd>Supply · {readingText(power, "V")}</dd></>}
    </dl>
    <h3>Electrical values</h3>
    <dl>
      <dt>Pin resistance</dt><dd>{readingText(data.resistance, "Ω")}</dd>
      <dt>Pin inductance</dt><dd>{readingText(data.inductance, "H")}</dd>
      <dt>Pin capacitance</dt><dd>{readingText(data.capacitance, "F")}</dd>
      <dt>Die capacitance</dt><dd>{readingText(data.dieCapacitance, "F")}</dd>
      {inputLow !== null && <><dt>Input low</dt><dd>{readingText(inputLow, "V")}</dd></>}
      {inputHigh !== null && <><dt>Input high</dt><dd>{readingText(inputHigh, "V")}</dd></>}
    </dl>
  </section>;
}

export function IbisDialog({ draft, inspect, place, cancel }: Props)
{
  const catalog = useMemo(() =>
  {
    const types = new Map(draft.models);
    const selectors = new Map(draft.selectors.map(s => [s.name, s.choices]));
    const inputs = new Set(draft.models.filter(([, type]) => type.toLowerCase() === "input").map(([name]) => name));
    const preferred = new Map(draft.selectors.map(s => [s.name, s.choices.findIndex(([model]) => inputs.has(model))]));
    const pickPin = (component: number) =>
      Math.max(0, draft.components[component].pins.findIndex(p => inputs.has(p.model) || (preferred.get(p.model) ?? -1) >= 0));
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
  return <Dialog title="Import IBIS input" className="ibis-dialog" busy={busy} submitLabel="Place receiver"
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
      {active?.details ? <Receiver data={active.details} /> :
        <section className="ibis-info" role="status">{active?.error ? "Choose a supported input model." : "Checking input model…"}</section>}
    </div>
    <p className="ibis-hint">TIARA embeds an analog input load in the draft. DC operating points require voltages within the measured clamp ranges.</p>
  </Dialog>;
}
