import type { FlowAction, FlowBlock, FlowView } from "./bridge";
import { branches, description, fields, names, valueLimit, type Fields } from "./blocks";

interface Props {
  block: FlowBlock;
  view: FlowView;
  draft: Fields | null;
  edit: (draft: Fields | null) => void;
  busy: boolean;
  propertiesOnly: boolean;
  run: (action?: FlowAction) => void;
}

export function Inspector({ block, view, draft, edit, busy, propertiesOnly, run }: Props) {
  const values = draft ?? fields(block);
  const spec = block.spec;
  const set = (patch: Partial<Fields>) => {
    const next = { ...values, ...patch };
    const saved = fields(block);
    edit((Object.keys(next) as (keyof Fields)[]).some(k => next[k] !== saved[k]) ? next : null);
  };
  function number(key: "value" | "duration" | "mask" | "bit", label: string, max: number) {
    return <label>{label}<input type="number" min={0} max={max} required value={values[key]}
      onChange={event => set({ [key]: event.target.value })} /></label>;
  }
  const outputs = view.connections.filter(edge => edge.source === block.id);
  const targets = branches(block.kind);

  return <aside className="fc-inspector" aria-label="Block properties">
    <header><strong>{names[block.kind]}</strong><span>#{block.id}</span></header>
    <form onSubmit={event => { event.preventDefault(); if (draft) { run(); } }}>
      <fieldset disabled={busy}>
        <label>User label<input type="text" value={values.label} placeholder={block.label}
          onChange={event => set({ label: event.target.value })} /></label>
        {spec?.kind === "delay" && <div className="fc-pair">
          {number("duration", "Duration", 0xffffffff)}
          <label>Unit<select value={values.micros ? "us" : "ms"} onChange={event => set({ micros: event.target.value === "us" })}>
            <option value="ms">ms</option><option value="us">µs</option>
          </select></label>
        </div>}
        {spec && "variable" in spec && <label>Variable<input required value={values.variable}
          onChange={event => set({ variable: event.target.value })} /></label>}
        {spec && "source" in spec && <label>Source<input required value={values.source}
          onChange={event => set({ source: event.target.value })} /></label>}
        {spec?.kind === "testBit" && number("bit", "Bit", 7)}
        {spec && "port" in spec && <div className="fc-pair">
          <label>Port<select value={values.port} onChange={event => set({ port: event.target.value })}>
            <option>PORTA</option><option>PORTB</option>
            {(view.target === "PIC16F73" || values.port === "PORTC") && <option>PORTC</option>}
          </select></label>
          {number("mask", "Mask", 255)}
        </div>}
        {spec && "value" in spec && number("value", "Value", spec.kind === "write" ? valueLimit(values.port, view.target) : 255)}
        {spec?.kind === "code" && <label>Assembly<textarea rows={6} spellCheck={false} value={values.code}
          onChange={event => set({ code: event.target.value })} /></label>}
        {!spec && <p>Only the label can be edited for this imported operation.</p>}
        {draft && <div className="fc-buttons">
          <button type="button" onClick={() => edit(null)}>Revert</button>
          <button type="submit" className="fc-primary">Apply</button>
        </div>}
      </fieldset>
    </form>
    {targets.length > 0 && <fieldset className="fc-targets" disabled={busy || !!draft || propertiesOnly}>
      <legend>Connections</legend>
      {targets.map((label, branch) => {
        const to = outputs.find(edge => edge.branch === branch)?.destination;
        const second = outputs.some(edge => edge.branch === 1);
        return <label key={label}>{label}<select value={to ?? ""}
          disabled={branch === 1 && !outputs.some(edge => edge.branch === 0)}
          onChange={({ target }) => run(target.value === "" ? { type: "disconnect", source: block.id, branch }
            : { type: "connect", source: block.id, branch, destination: Number(target.value) })}>
          <option value="" disabled={branch === 0 && second}>Unconnected</option>
          {view.blocks.filter(b => b.id === to || (b.id !== block.id && b.kind !== "start")).map(b =>
            <option key={b.id} value={b.id}>{description(b)}</option>)}
        </select></label>;
      })}
    </fieldset>}
    <div className="fc-buttons">
      <button type="button" disabled={busy || !!draft || propertiesOnly} onClick={() => run({ type: "delete", id: block.id })}>Delete block</button>
    </div>
  </aside>;
}
