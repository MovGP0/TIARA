import { Rsx } from "../instruments/Rsx";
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
  type SessionCommand = { type: "Cancel" } | { type: "Start"; mode: Mode; student: string; code: string };
  function dispatch(command: SessionCommand)
  {
    if (command.type === "Cancel") { cancel(); }
    else { void send({ ...command, type: "start", set: draft }); }
  }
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
    <Rsx view="Lessons" send={dispatch} snapshot={{
      stage: state?.stage, busy, setup, title: draft.title, error: access ? "" : error,
    }} slots={{
      author: state && <Author key={revision} state={state} draft={draft} dirty={dirty} send={send} request={request}
        change={next => { setDraft(next); setDirty(true); setError(""); }}
        start={() => { setError(""); setSetup(true); }} />,
      student: view && state?.sheet &&
        <Student key={view.student} view={view} sheet={state.sheet} elapsed={state.elapsed ?? 0} measurements={state.measurements}
          send={send} finish={() => request("finish")} supervise={() => { setError(""); setAccess(true); }} />,
      supervisor: state?.roster && <Supervisor roster={state.roster} send={send} />,
      unlock: <Unlock send={send} />,
      results: state?.report && <Results report={state.report} elapsed={state.elapsed ?? 0} send={send}
        classSize={state.classSize ?? 1} />,
    }} />
    {access && <Dialog title="Supervisor access" busy={busy} error={error} showHelp={false} helpAvailable={false}
      initialFocus="input" submitLabel="Class overview"
      onCancel={() => { setCode(""); setAccess(false); setError(""); }}
      onSubmit={() => { void send({ type: "supervise", code }); setCode(""); }}>
      <Rsx<{ code: string }> view="LessonAccess" snapshot={{ code }} send={event => setCode(event.code)} />
    </Dialog>}
    {confirm && <Dialog title={confirm === "finish" ? "Finish this session?" : "Discard unsaved changes?"}
      busy={false} error="" showHelp={false} helpAvailable={false} initialFocus="footer button"
      submitLabel={confirm === "finish" ? "Finish session" : "Discard"}
      onCancel={() => setConfirm(undefined)}
      onSubmit={() => { setConfirm(undefined); void send({ type: confirm }); }}>
      <Rsx view="LessonConfirmation" snapshot={{ finish: confirm === "finish", submitted: view?.tasks.map(task => task.submitted) ?? [] }} />
    </Dialog>}
  </dialog>;
}
