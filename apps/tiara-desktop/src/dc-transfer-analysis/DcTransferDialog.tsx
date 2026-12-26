import { useState } from "react";
import type { DcTransferSettings, SweepSettings } from "../analysis";
import { Dialog } from "../shared/Dialog";

interface Props
{
  settings: DcTransferSettings; initialTab: number; sources: string[]; busy: boolean; helpAvailable: boolean;
  onSubmit: (settings: DcTransferSettings, tab: number) => Promise<string | null>; onCancel: () => void; onHelp: () => void;
}

export function DcTransferDialog({ settings, initialTab, sources, busy, helpAvailable, onSubmit, onCancel, onHelp }: Props)
{
  const [draft, setDraft] = useState<DcTransferSettings>(() =>
  {
    const restored = structuredClone(settings);
    for (const sweep of [restored.main, restored.nested])
    {
      if (sweep === restored.nested && !sweep.input) { continue; }
      sweep.input = sources.find(name => name.toUpperCase() === sweep.input.toUpperCase()) ?? sources[0] ?? "";
    }
    return restored;
  });
  const [tab, setTab] = useState(initialTab);
  const [error, setError] = useState("");
  const sweep = tab === 0 ? draft.main : draft.nested;
  function change(changes: Partial<SweepSettings>)
  {
    setError(""); setDraft({ ...draft, [tab === 0 ? "main" : "nested"]: { ...sweep, ...changes } });
  }
  return <Dialog title="DC Transfer Characteristic" busy={busy} error={error} onCancel={onCancel} onHelp={onHelp} helpAvailable={helpAvailable}
    onSubmit={() => { void onSubmit(draft, tab).then((why) => { if (why) { setError(why); } }); }}>
    <div className="dialog-tabs" role="tablist" aria-label="DC sweep settings">
      {["Main sweep", "Nested sweep"].map((name, index) => <button type="button" key={name} role="tab" aria-selected={tab === index} onClick={() => { setTab(index); setError(""); }}>{name}</button>)}
    </div>
    <DcSweepFields sweep={sweep} nested={tab === 1} sources={sources} change={change} />
    <label className="dialog-check"><input type="checkbox" checked={draft.hysteresis} onChange={(event) => { setError(""); setDraft({ ...draft, hysteresis: event.target.checked }); }} />Enable hysteresis run</label>
    <label className="dialog-check"><input type="checkbox" checked={draft.fineDc} onChange={(event) => { setError(""); setDraft({ ...draft, fineDc: event.target.checked }); }} />Enable fine DC</label>
  </Dialog>;
}

export function DcSweepFields({ sweep, nested, sources, change, batch = false }: {
  sweep: SweepSettings; nested: boolean; sources: string[]; change: (update: Partial<SweepSettings>) => void; batch?: boolean;
})
{
  const unit = sweep.input === "TEMP" ? "°C" : ({ V: "V", I: "A", R: "Ω" } as Record<string, string>)[sweep.input.charAt(0).toUpperCase()];
  return <section role="tabpanel" aria-label={nested ? "Nested sweep" : "Main sweep"}>
      {([['Start value', 'start'], ['End value', 'end'], ['Number of points', 'points']] as const).map(([label, key]) => <label className="dialog-field" key={key}>{label}<input aria-label={label} value={sweep[key]} maxLength={256} onChange={(event) => change({ [key]: event.target.value })} />{key !== "points" && unit && <span>{unit}</span>}</label>)}
      <fieldset className="dialog-options"><legend>Sweep type</legend>{(["linear", "logarithmic"] as const).map((type) => <label key={type}><input type="radio" name="dc-spacing" checked={sweep.sweepType === type} onChange={() => change({ sweepType: type })} />{type === "linear" ? "Linear" : "Logarithmic"}</label>)}</fieldset>
      <label className="dialog-field">Input<select aria-label="Input" value={sweep.input} onChange={(event) => change({ input: event.target.value })}>
        <option value="">{nested && !batch ? "(No nested sweep)" : "Select an input"}</option>
        {sweep.input && !sources.includes(sweep.input) && <option value={sweep.input}>{sweep.input} (unavailable)</option>}
        {sources.map((source) => <option key={source} value={source}>{source}</option>)}
      </select></label>
    </section>;
}
