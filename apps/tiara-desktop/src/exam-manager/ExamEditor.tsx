import { useState } from "react";
import type { ExamAction, ExamManagerState } from "../types";
import { Dialog } from "../shared/Dialog";

export type Editor =
  | { kind: "answer"; index: number | null }
  | { kind: "hint"; index: number | null; insert: boolean }
  | { kind: "fault"; id: number }
  | { kind: "delete" };

interface Props
{
  editor: Editor;
  state: ExamManagerState;
  part?: { label: string; value: string };
  busy: boolean;
  error: string;
  submit: (action: ExamAction) => void;
  cancel: () => void;
}

export function ExamEditor({ editor, state, part, busy, error, submit, cancel }: Props)
{
  const [token] = useState(state.token);
  const stale = state.token !== token;
  const answer = editor.kind === "answer" && editor.index !== null ? state.answers[editor.index] : undefined;
  const hint = editor.kind === "hint" && editor.index !== null && !editor.insert ? state.hints[editor.index] : undefined;
  const fault = editor.kind === "fault" ? state.faults.find(row => row.id === editor.id) : undefined;
  const [text, setText] = useState(answer?.text ?? hint?.text ?? fault?.value ?? "");
  const [correct, setCorrect] = useState(answer?.correct ?? false);
  const [penalty, setPenalty] = useState(String(hint?.penalty ?? 0));
  const available = 100 - state.hints.reduce((sum, item) => sum + item.penalty, 0) + (hint?.penalty ?? 0);
  const invalidPenalty = editor.kind === "hint" && (!/^\d+$/.test(penalty) || Number(penalty) > available);
  const invalidFault = editor.kind === "fault" && (!part || !state.eligible.includes(editor.id));
  const problem = stale ? "The circuit changed. Cancel and reopen this editor."
    : invalidPenalty ? `Enter a whole number from 0 to ${available}%. Total penalties cannot exceed 100%.`
    : invalidFault ? "This component cannot receive a fault." : error;

  function accept()
  {
    switch (editor.kind)
    {
      case "answer": submit({ type: "saveAnswer", index: editor.index, text: text.trim(), correct }); break;
      case "hint": submit({ type: "saveHint", index: editor.index, insert: editor.insert, text: text.trim(), penalty: Number(penalty) }); break;
      case "fault": submit({ type: "setFault", id: editor.id, value: text.trim() }); break;
      case "delete": submit({ type: "deleteVersion" }); break;
    }
  }

  const title = editor.kind === "delete" ? `Delete version ${state.version}?`
    : editor.kind === "answer" ? (answer ? "Edit answer" : "Add answer")
    : editor.kind === "hint" ? (editor.insert ? "Insert hint" : hint ? "Edit hint" : "Add hint")
    : (fault ? "Edit fault" : "Insert fault");
  return <Dialog title={title} className="exam-editor" error={problem} busy={busy}
    submitLabel={editor.kind === "delete" ? "Delete version" : "OK"}
    submitDisabled={stale || invalidPenalty || invalidFault || (editor.kind !== "delete" && !text.trim())}
    initialFocus={editor.kind === "delete" ? "footer button" : "textarea, input"}
    showHelp={false} helpAvailable={false} onSubmit={accept} onCancel={cancel}>
    {editor.kind === "delete" ? <p>This removes the version’s faults, answers and hints. The original circuit stays unchanged.</p>
      : editor.kind === "fault" ? <>
        <p><strong>{part?.label}</strong> · Original value {part?.value}</p>
        <label className="dialog-field">Replacement value<input value={text} onChange={event => setText(event.target.value)} maxLength={256} /></label>
        <small>Enter a different numeric value. Engineering suffixes such as k and m are allowed.</small>
      </> : <>
        <label>{editor.kind === "hint" ? "Hint" : "Answer"}
          <textarea rows={4} value={text} onChange={event => setText(event.target.value)} />
        </label>
        {editor.kind === "answer" ? <>
          <label className="exam-correct"><input type="checkbox" checked={correct}
            onChange={event => setCorrect(event.target.checked)} />Correct answer</label>
          {correct && !answer?.correct && state.answers.some(row => row.correct) &&
            <small>This replaces the previous correct answer.</small>}
        </> : <>
          <label className="dialog-field">Penalty (%)<input type="number" min={0} max={available} step={1}
            value={penalty} aria-invalid={invalidPenalty} onChange={event => setPenalty(event.target.value)} /></label>
          <small>Up to {available}% available. Enter 0 for a free hint.</small>
        </>}
      </>}
  </Dialog>;
}
