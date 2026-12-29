import { useEffect, useRef, useState } from "react";
import * as bridge from "../bridge";
import { Dialog } from "../shared/Dialog";
import { trapFocus, useModal } from "../shared/modal";
import { Author } from "./Author";
import { Student } from "./Student";
import { Supervisor } from "./Supervisor";
import { Results, Unlock } from "./Results";
import type { LessonAction, LessonState, Mode, TaskSet } from "./types";
import "./lessons.css";

export type Send = (action: LessonAction, accept?: (reply: LessonState) => void) => void;
type Confirm = "load" | "close" | "reset" | "finish";
const emptySet: TaskSet = { title: "", tasks: [] };

export function Lessons({ owner, close }: { owner: string; close: () => void })
{
  const dialog = useModal();
  const pending = useRef(false);
  const [state, setState] = useState<LessonState>();
  const [draft, setDraft] = useState(emptySet);
  const [dirty, setDirty] = useState(false);
  const [revision, setRevision] = useState(0);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [confirm, setConfirm] = useState<Confirm>();
  const [setup, setSetup] = useState(false);
  const [access, setAccess] = useState(false);
  const [code, setCode] = useState("");

  async function send(action: LessonAction, accept?: (reply: LessonState) => void)
  {
    if (pending.current) { return; }
    pending.current = true;
    setError("");
    setBusy(true);
    try
    {
      const reply = await bridge.lesson(owner, state?.token ?? null, action);
      if (action.type === "close") { close(); return; }
      if (!reply) { return; } // A dismissed native file picker leaves the draft intact.
      setState(reply);
      setAccess(false);
      setCode("");
      if (action.type === "start") { setDraft(emptySet); }
      if (reply.stage === "author" && action.type !== "browse")
      {
        setDraft(reply.set ?? emptySet);
        if (action.type === "load" || action.type === "reset") { setRevision(r => r + 1); }
        if (action.type !== "back") { setDirty(false); }
      }
      setSetup(false);
      accept?.(reply);
    }
    catch (why) { setError(String(why)); }
    finally { pending.current = false; setBusy(false); }
  }

  useEffect(() => { void send({ type: "open" }); }, []);
  useEffect(() =>
  {
    const target = dialog.current?.querySelector<HTMLElement>(setup ? "form [data-lesson-focus]" : "[data-lesson-focus]");
    target?.focus();
  }, [state?.stage, setup]);

  function request(type: Confirm)
  {
    if (pending.current) { return; }
    if (type === "finish" || dirty) { setConfirm(type); }
    else { void send({ type }); }
  }

  function cancel()
  {
    if (pending.current) { return; }
    if (setup) { setSetup(false); setError(""); }
    else if (!state) { close(); }
    else if (state.stage === "author") { request("close"); }
  }

  const view = state?.view;
  const remaining = view?.tasks.filter(task => !task.submitted).length ?? 0;
  return <dialog ref={dialog} className="workbench-dialog lesson-dialog" aria-label="Task sets" aria-modal="true"
    data-stage={state?.stage} aria-busy={busy} tabIndex={-1} onCancel={event =>
    {
      event.preventDefault();
      if (event.target === event.currentTarget) { cancel(); }
    }}
    onKeyDown={event =>
    {
      event.stopPropagation();
      trapFocus(event, event.currentTarget);
      if (event.key === "F5" || ((event.ctrlKey || event.metaKey) && ["n", "o", "s", "p", "r"].includes(event.key.toLowerCase())))
      { event.preventDefault(); }
    }}>
    <fieldset disabled={busy}>
      {!state && <header><h2>{busy ? "Opening task sets…" : "Task sets"}</h2><button onClick={cancel}>Close</button></header>}
      {state?.stage === "author" && <div hidden={setup}>
          <Author key={revision} state={state} draft={draft} dirty={dirty} send={send} request={request}
            change={next => { setDraft(next); setDirty(true); setError(""); }}
            start={() => { setError(""); setSetup(true); }} />
      </div>}
      {setup && <Setup set={draft} cancel={cancel} send={send} />}
      {state?.stage === "student" && state.view && state.sheet &&
        <Student key={state.view.student} view={state.view} sheet={state.sheet} elapsed={state.elapsed ?? 0} measurements={state.measurements}
          send={send} finish={() => request("finish")} supervise={() => { setError(""); setAccess(true); }} />}
      {state?.stage === "supervisor" && state.roster && <Supervisor roster={state.roster} send={send} />}
      {state?.stage === "finished" && <Unlock send={send} />}
      {state?.stage === "report" && state.report && <Results report={state.report} elapsed={state.elapsed ?? 0} send={send}
        classSize={state.classSize ?? 1} />}
    </fieldset>
    {error && !access && <p className="dialog-error" role="alert">{error}</p>}
    {access && <Dialog title="Supervisor access" busy={busy} error={error} showHelp={false} helpAvailable={false}
      initialFocus="input" submitLabel="Class overview"
      onCancel={() => { setCode(""); setAccess(false); setError(""); }}
      onSubmit={() => { void send({ type: "supervise", code }); setCode(""); }}>
      <label className="dialog-field">Supervisor code<input type="password" autoComplete="off" maxLength={64}
        required value={code} onChange={event => setCode(event.target.value)} /></label>
      <p>The timer pauses in the class overview. Your circuit changes are kept. Unsubmitted answers are discarded.</p>
    </Dialog>}
    {confirm && <Dialog title={confirm === "finish" ? "Finish this session?" : "Discard unsaved changes?"}
      busy={false} error="" showHelp={false} helpAvailable={false} initialFocus="footer button"
      submitLabel={confirm === "finish" ? "Finish session" : "Discard"}
      onCancel={() => setConfirm(undefined)}
      onSubmit={() => { setConfirm(undefined); void send({ type: confirm }); }}>
      {confirm === "finish"
        ? <p>{remaining ? `${remaining} of ${view?.tasks.length} tasks unanswered. ` : ""}Your last submitted answers will be final. Return the computer to your supervisor.</p>
        : <p>Changes to this task set since the last save will be lost.</p>}
    </Dialog>}
  </dialog>;
}

function Setup({ set, cancel, send }: { set: TaskSet; cancel: () => void; send: Send })
{
  const [mode, setMode] = useState<Mode>("training");
  const [student, setStudent] = useState("");
  const [code, setCode] = useState("");
  return <form autoComplete="off" onSubmit={event =>
  {
    event.preventDefault();
    send({ type: "start", student: student.trim(), code, mode, set });
  }}>
    <header><h2>Start session</h2></header>
    <div className="lesson-pad lesson-access">
      <h3>{set.title}</h3>
      <label>Student name<input data-lesson-focus value={student} maxLength={100} required onChange={event => setStudent(event.target.value)} /></label>
      <label>Mode<select value={mode} onChange={event => setMode(event.target.value as Mode)}>
        <option value="training">Training</option><option value="exam">Examination</option>
      </select></label>
      <p className="lesson-muted">{mode === "training" ? "The student sees feedback after each submission."
        : "The student sees submission status only. The supervisor can review scores after the session."}</p>
      <label>Set supervisor code<input type="password" autoComplete="new-password" value={code}
        minLength={4} maxLength={64} required onChange={event => setCode(event.target.value)} /></label>
      <p className="lesson-muted">Use 4 to 64 characters without spaces. Keep this code to unlock the report and return to the editor.
        This is a local exercise. Closing TIARA ends the session.</p>
    </div>
    <footer><span className="toolbar-spacer" /><button type="button" onClick={cancel}>Back</button>
      <button className="primary" disabled={!student.trim() || !/^\S{4,64}$/u.test(code)}>Start {mode === "exam" ? "exam" : "training"}</button>
    </footer>
  </form>;
}
