import { useEffect, useState } from "react";
import { previewDraftSource } from "../bridge";
import { Dialog } from "../shared/Dialog";
import type { GeneratorPreview } from "../types";
import { composeDraft, draftShapes, draftValueLimit, fieldIncomplete, fieldLabel, fieldProblem, keptClauses, parseDraftValue } from "./draftSource";
import type { DraftShape } from "./draftSource";
import "./signal-editor.css";
import "./draft-source-editor.css";

interface Props
{
  session: string; value: string; unit: "V" | "A"; helpAvailable: boolean;
  onAccept: (value: string) => void; onCancel: () => void; onHelp: () => void;
}

type Choice = DraftShape | "none";
type PreviewResult = { value: string; duration: string } & ({ preview: GeneratorPreview } | { error: string });

// Initial preview window shown in the editable "Preview time" field; it only
// affects the plot and is never written to the source value.
const initialDuration = "1m";

export function DraftSourceEditor({ session, value, unit, helpAvailable, onAccept, onCancel, onHelp }: Props)
{
  const [parsed] = useState(() => parseDraftValue(value));
  const [shape, setShape] = useState<Choice>(parsed.supported ? parsed.shape ?? "none" : "pulse");
  const [drafts, setDrafts] = useState<Partial<Record<DraftShape, string[]>>>(
    parsed.supported && parsed.shape ? { [parsed.shape]: parsed.args } : {});
  // Open the advanced group when the parsed function uses any non-zero advanced field.
  const [advanced, setAdvanced] = useState(() =>
  {
    if (!parsed.supported || parsed.shape === undefined) { return false; }
    const args = parsed.args;
    return draftShapes[parsed.shape].fields.some((field, index) => field.advanced && args[index] !== "0");
  });
  const [replace, setReplace] = useState(false);
  const [duration, setDuration] = useState(initialDuration);
  const [result, setResult] = useState<PreviewResult>();

  const values = shape === "none" ? [] : drafts[shape] ?? draftShapes[shape].starter;
  const fields = shape === "none" ? [] : draftShapes[shape].fields;
  const editable = parsed.supported || replace;
  const composed = composeDraft(parsed, shape, values);
  const durationText = duration.trim();
  const localProblem = !editable ? ""
    : (shape !== "none" && fieldProblem(shape, values, unit))
    || (composed.length > draftValueLimit ? `The value has ${composed.length} characters; the limit is ${draftValueLimit}.` : "")
    || (!durationText ? "Enter a preview time." : /\s/.test(durationText) ? "Preview time must be one value such as 2m." : "");
  const ready = editable && !localProblem;
  const current = ready && result?.value === composed && result.duration === durationText ? result : undefined;
  const preview = current && "preview" in current ? current.preview : undefined;
  const hasAdvanced = fields.some((field) => field.advanced);
  const advancedIncomplete = fields.some((field, index) => field.advanced && fieldIncomplete(field, values[index]));
  const showAdvanced = advanced || advancedIncomplete;
  const kept = keptClauses(parsed);

  useEffect(() =>
  {
    if (!ready) { return; }
    let active = true;
    const timer = window.setTimeout(() =>
    {
      void previewDraftSource(session, composed, durationText).then(
        (sampled) => { if (active) { setResult({ value: composed, duration: durationText, ...checkPreview(sampled, unit) }); } },
        (reason) => { if (active) { setResult({ value: composed, duration: durationText, error: String(reason) }); } }
      );
    }, 100);
    return () => { active = false; window.clearTimeout(timer); };
  }, [session, composed, durationText, ready, unit]);

  function update(index: number, text: string)
  {
    if (shape === "none") { return; }
    setDrafts((previous) => ({ ...previous, [shape]: values.map((old, at) => at === index ? text : old) }));
  }

  const field = (index: number) =>
  {
    const label = fieldLabel(fields[index], unit);
    return <label key={label}>{label}
      <input value={values[index]} maxLength={draftValueLimit} spellCheck={false} onChange={(event) => update(index, event.target.value)} />
    </label>;
  };

  return <Dialog title="Signal Editor" className="signal-editor" busy={false} submitDisabled={!preview}
    error={localProblem || (current && "error" in current ? current.error : "")}
    onCancel={onCancel} onSubmit={() => { if (preview) { onAccept(composed); } }}
    helpAvailable={helpAvailable} onHelp={onHelp} initialFocus="select">
    <label className="dialog-field signal-shape">Waveform
      <select value={shape} onChange={(event) => setShape(event.target.value as Choice)}>
        {parsed.supported && <option value="none">None (DC/AC only)</option>}
        {Object.entries(draftShapes).map(([key, { label }]) => <option key={key} value={key}>{label}</option>)}
      </select>
    </label>
    {parsed.supported ? kept && <p className="draft-kept">Kept with the signal: <code>{kept}</code></p>
      : <div className="draft-unsupported">
        <p>The current value has text this editor cannot keep ({parsed.reason}):</p>
        <code>{value}</code>
        <label><input type="checkbox" checked={replace} onChange={(event) => setReplace(event.target.checked)} /> Replace the entire value with this signal</label>
      </div>}
    <div className="signal-preview" aria-busy={ready && !current}>
      {preview ? <DraftPreviewPlot preview={preview} />
        : <p role="status">{!editable ? "Choose Replace to preview a new signal" : !ready || current ? "Preview unavailable" : "Updating preview…"}</p>}
    </div>
    <fieldset className="draft-signal-fields" disabled={!editable}>
      <div className="signal-fields">
        {fields.map((spec, index) => !spec.advanced && field(index))}
      </div>
      {hasAdvanced && <>
        <label className="pwl-repeat">
          <input type="checkbox" checked={showAdvanced} disabled={advancedIncomplete} onChange={(event) => setAdvanced(event.target.checked)} />
          Advanced parameters
        </label>
        {showAdvanced && <div className="signal-fields" role="group" aria-label="Advanced parameters">
          {fields.map((spec, index) => spec.advanced && field(index))}
        </div>}
      </>}
      <div className="signal-fields">
        <label>Preview time [s]
          <input value={duration} maxLength={64} spellCheck={false} onChange={(event) => setDuration(event.target.value)} />
        </label>
      </div>
    </fieldset>
    <label className="dialog-field draft-result">Resulting value
      <output aria-live="polite">{editable ? composed : value}</output>
    </label>
  </Dialog>;
}

function checkPreview(preview: GeneratorPreview, unit: "V" | "A"): { preview: GeneratorPreview } | { error: string }
{
  if (preview.unit !== unit) { return { error: `The preview is in ${preview.unit}, but this source is in ${unit}.` }; }
  const { points } = preview;
  if (points.length < 2 || points.some(([time, level]) => !Number.isFinite(time) || !Number.isFinite(level))
    || points[points.length - 1][0] <= points[0][0])
  {
    return { error: "The preview returned no plottable samples." };
  }
  return { preview };
}

function DraftPreviewPlot({ preview: { unit, points } }: { preview: GeneratorPreview })
{
  const start = points[0][0]; const end = points[points.length - 1][0];
  const levels = points.map((point) => point[1]);
  const min = Math.min(...levels); const max = Math.max(...levels);
  const span = max - min;
  const left = 78; const top = 18; const width = 446; const height = 140;
  const x = (time: number) => left + (time - start) / (end - start) * width;
  const y = (level: number) => top + (span === 0 ? 0.5 : 0.95 - 0.9 * (level - min) / span) * height;
  const number = (value: number) => Number(value.toPrecision(4)).toString();
  return <svg role="img" aria-label={`Signal preview in ${unit}`} viewBox="0 0 546 196">
    <title>{`Source ${unit} from ${number(start)} to ${number(end)} seconds`}</title>
    <rect x={left} y={top} width={width} height={height} className="signal-grid" />
    {min < 0 && max > 0 && <path d={`M${left} ${y(0)}h${width}`} className="signal-grid" />}
    <polyline className="signal-curve" points={points.map(([time, level]) => `${x(time)},${y(level)}`).join(" ")} />
    <text x={left - 8} y={y(max)} textAnchor="end" dominantBaseline="middle">{number(max)} {unit}</text>
    {min !== max && <text x={left - 8} y={y(min)} textAnchor="end" dominantBaseline="middle">{number(min)} {unit}</text>}
    <text x={left} y={top + height + 20}>{number(start)} s</text>
    <text x={left + width} y={top + height + 20} textAnchor="end">{number(end)} s</text>
  </svg>;
}
