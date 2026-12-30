import { useRef, useState } from "react";
import type { ExamAction, ExamManagerState, Snapshot } from "../types";
import { Icon } from "../Icon";
import { readFaultMapping, type FaultMapping } from "../bridge";
import { ExamEditor, type Editor } from "./ExamEditor";
import { FaultMappingDialog } from "./FaultMappingDialog";
import "./exam-manager.css";

type Tool = "insert" | "revert" | null;
interface Props
{
  owner?: string;
  state: ExamManagerState;
  parts: Snapshot["parts"];
  busy: boolean;
  run: (action: ExamAction) => Promise<void>;
  tool: Tool;
  arm: (tool: Tool) => void;
  target: number | null;
  clearTarget: () => void;
  openLessons: () => void;
}

export function ExamManager({ owner, state, parts, busy, run, tool, arm, target, clearTarget, openLessons }: Props)
{
  const { version, versions, answers, hints, faults } = state;
  const [advisor, setAdvisor] = useState(false);
  const [answerIndex, selectAnswer] = useState(0);
  const [hintIndex, selectHint] = useState(0);
  const [draft, setDraft] = useState<Editor>();
  const [reading, setReading] = useState(false);
  const [mapping, setMapping] = useState<{ token: string; version: number; info: FaultMapping }>();
  const [error, setError] = useState("");
  const pending = useRef(false);
  const editor: Editor | undefined = target === null ? draft : { kind: "fault", id: target };
  const answer = Math.min(answerIndex, answers.length - 1);
  const hint = Math.min(hintIndex, hints.length - 1);
  const original = version === 0;
  const partIndex = new Map(parts.map(part => [part.id, part]));

  function reset()
  {
    setError("");
    setDraft(undefined);
    setMapping(undefined);
    clearTarget();
    arm(null);
  }

  function edit(next: Editor)
  {
    reset();
    setDraft(next);
  }

  async function openMapping()
  {
    if (!owner || busy || pending.current) { return; }
    reset();
    pending.current = true;
    setReading(true);
    try
    {
      const info = await readFaultMapping(owner, state.token);
      setMapping({ token: state.token, version, info });
    }
    catch (why) { setError(String(why)); }
    finally { pending.current = false; setReading(false); }
  }

  async function send(action: ExamAction)
  {
    if (busy || pending.current) { return; }
    pending.current = true;
    setError("");
    try
    {
      await run(action);
      reset();
      switch (action.type)
      {
        case "saveAnswer": selectAnswer(action.index ?? answers.length); break;
        case "saveHint": selectHint(action.index ?? hints.length); break;
        case "newVersion": case "selectVersion": case "deleteVersion": selectAnswer(0); selectHint(0); break;
      }
    }
    catch (why) { setError(String(why)); }
    finally { pending.current = false; }
  }

  const toggle = (mode: Tool) => { setError(""); arm(tool === mode ? null : mode); };
  const instructions = original ? "Create a version to insert faults. The original stays unchanged."
    : tool === "insert" ? "Click a component on the sheet to change its value. Esc cancels."
    : tool === "revert" ? "Click a highlighted component to restore it. Esc cancels."
    : !state.eligible.length ? "Add an editable R, L, C, V or I component to insert faults."
    : !faults.length ? "Choose Insert fault, then click a component on the sheet."
    : "Analysis here uses the original values. Test this version in a new tab to apply the faults.";
  const tabs = ["Selection", "Advisor"];

  return <div className="exam-manager" onKeyDown={event =>
  {
    if (event.key === "Escape" && tool) { arm(null); }
    // Panel button activations must not rotate or delete the schematic selection.
    if (!event.ctrlKey && !event.metaKey && !event.altKey && event.key !== "F1") { event.stopPropagation(); }
  }}>
    <header className="panel-heading">
      <strong>Exam Manager</strong>
      <button className="lesson-open" disabled={busy || reading} onClick={openLessons}>Task sets</button>
      <button disabled={busy || reading} aria-label="Close Exam Manager" onClick={() => void send({ type: "toggle" })}><Icon name="close" /></button>
    </header>
    <fieldset className="exam-controls" disabled={busy || reading}>
      <section aria-label="Fault insertion">
        <h3>Current circuit</h3>
        <div className="exam-actions">
          <select aria-label="Current circuit" value={version}
            onChange={event => void send({ type: "selectVersion", version: Number(event.target.value) })}>
            <option value={0}>Original</option>
            {versions.map(id => <option key={id} value={id}>Version {id}</option>)}
          </select>
          <button aria-label="New version" onClick={() => void send({ type: "newVersion" })}>New</button>
          <button aria-label="Delete version" disabled={original} onClick={() => edit({ kind: "delete" })}>Delete</button>
        </div>
        <div className="exam-actions">
          <button disabled={original || !state.eligible.length} aria-pressed={tool === "insert"} onClick={() => toggle("insert")}>Insert fault</button>
          <button disabled={!faults.length} aria-pressed={tool === "revert"} onClick={() => toggle("revert")}>Revert</button>
          <button disabled={!faults.length} onClick={() => void send({ type: "revertAll" })}>Revert all</button>
        </div>
        {instructions && <p className={tool ? "exam-guidance" : ""} role="status">{instructions}</p>}
        {!!faults.length && <ul aria-label="Component faults" className="exam-list exam-faults">
          {faults.map(({ id, value }) =>
          {
            const part = partIndex.get(id);
            return <li key={id}><button title="Edit fault" onClick={() => edit({ kind: "fault", id })}>
              <strong>{part?.label}</strong><span>{part?.value}</span><span>→</span><b>{value}</b>
            </button></li>;
          })}
        </ul>}
        <div className="exam-actions">
          <button disabled={!owner} onClick={() => void openMapping()}>{reading ? "Loading mapping…" : "Map to hardware…"}</button>
        </div>
        <button className="exam-test" onClick={() => void send({ type: "testVersion" })} title="Open a separate copy for analysis">
          <Icon name="run" />Test version in new tab
        </button>
      </section>

      <div role="tablist" aria-label="Exam content">
        {tabs.map((name, index) => <button key={name} role="tab" id={`exam-tab-${index}`} aria-controls="exam-content"
          aria-selected={advisor === !!index} tabIndex={advisor === !!index ? 0 : -1}
          onClick={() => { toggle(null); setAdvisor(!!index); }}
          onKeyDown={event =>
          {
            if (event.key === "ArrowRight" || event.key === "ArrowLeft")
            {
              event.preventDefault();
              const other = document.getElementById(`exam-tab-${1 - index}`);
              other?.focus(); other?.click();
            }
          }}>{name}</button>)}
      </div>
      <section role="tabpanel" id="exam-content" aria-labelledby={advisor ? "exam-tab-1" : "exam-tab-0"}>
        {!advisor ? <>
          <h3>Answer choices</h3>
          {!answers.length ? <p>Add possible answers and mark the correct one.</p>
            : <ol className="exam-list" aria-label="Answer choices">
              {answers.map((item, index) => <li key={index}>
                <button aria-pressed={answer === index} onClick={() => selectAnswer(index)}
                  onDoubleClick={() => edit({ kind: "answer", index })}>
                  <span>{index + 1}</span><span>{item.text}</span>{item.correct && <b>Correct</b>}
                </button>
              </li>)}
            </ol>}
          <div className="exam-actions">
            <button onClick={() => edit({ kind: "answer", index: null })}>Add answer</button>
            <button disabled={answer < 0} onClick={() => edit({ kind: "answer", index: answer })}>Edit</button>
            <button disabled={answer < 0} onClick={() => void send({ type: "deleteAnswer", index: answer })}>Delete</button>
          </div>
        </> : <>
          <div className="exam-position"><h3>Hint {hint + 1} of {hints.length}</h3>
            {hint >= 0 && <strong>{hints[hint].penalty}% penalty</strong>}
          </div>
          {hint >= 0 ? <div className="exam-hint" tabIndex={0}>{hints[hint].text}</div>
            : <p>Add hints in the order students should see them.</p>}
          <div className="exam-actions">
            <button disabled={hint <= 0} onClick={() => selectHint(hint - 1)}>Previous</button>
            <button disabled={hint + 1 >= hints.length} onClick={() => selectHint(hint + 1)}>Next</button>
          </div>
          <div className="exam-actions">
            <button onClick={() => edit({ kind: "hint", index: null, insert: false })}>Add hint</button>
            <button disabled={hint < 0} title="Insert before this hint" onClick={() => edit({ kind: "hint", index: hint, insert: true })}>Insert</button>
            <button disabled={hint < 0} onClick={() => edit({ kind: "hint", index: hint, insert: false })}>Edit</button>
            <button disabled={hint < 0} onClick={() => void send({ type: "deleteHint", index: hint })}>Delete</button>
          </div>
          <p>Using all hints costs {hints.reduce((sum, item) => sum + item.penalty, 0)}%.</p>
        </>}
      </section>
      {error && !editor && !mapping && <p role="alert">{error}</p>}
    </fieldset>
    {mapping && <FaultMappingDialog version={mapping.version} info={mapping.info} stale={mapping.token !== state.token}
      busy={busy} error={error} submit={send} cancel={reset} />}
    {editor && <ExamEditor editor={editor} state={state} part={editor.kind === "fault" ? partIndex.get(editor.id) : undefined}
      busy={busy} error={error} submit={send} cancel={reset} />}
  </div>;
}
