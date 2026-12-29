import { useId, useRef, useState } from "react";
import { Icon } from "../Icon";
import type { Send } from "./Lessons";
import type { Answer } from "./types";
import "./student-interpreter.css";

interface Props
{
  kind: "dc" | "ac";
  source: string;
  change: (source: string) => void;
  send: Send;
  changeAnswer: (next?: Answer) => void;
}

export function StudentInterpreter({ kind, source, change, send, changeAnswer }: Props)
{
  const area = useRef<HTMLTextAreaElement>(null);
  const id = useId();
  const [open, setOpen] = useState(!!source);
  const ac = kind === "ac";
  const suffix = ac ? "2" : "";
  const example = ac ? "peak := 6 / 2\nResult2(peak [V], 45 [deg])" : "v := 2 * 3\nResult(v [V])";

  function run()
  {
    if (!source.trim()) { return; }
    send({ type: "interpret", source }, ({ interpreted }) =>
    {
      // Submit and Submit2 have already been graded. Use the returned student
      // view as the sole record of submissions and never send a second attempt.
      if (interpreted) { changeAnswer(interpreted.submit ? undefined : interpreted.answer); }
    });
  }

  return <section className="student-interpreter">
    <button aria-controls={id} aria-expanded={open} onClick={() =>
    {
      setOpen(!open);
      if (!open) { requestAnimationFrame(() => area.current?.focus()); }
    }}>
      <Icon name="compile" />Interpreter<span className="toolbar-spacer" /><Icon name="chevron" />
    </button>
    <div id={id} hidden={!open}>
      <textarea ref={area} aria-label="Interpreter program" aria-describedby={id + "-help"}
        rows={6} placeholder={example} value={source} spellCheck={false} autoCorrect="off" autoCapitalize="off"
        onChange={event => change(event.target.value)} onKeyDown={event =>
        {
          if (event.key !== "Enter" || !(event.ctrlKey || event.metaKey) || event.nativeEvent.isComposing) { return; }
          event.preventDefault();
          if (!event.repeat) { run(); }
        }} />
      <small id={id + "-help"}>
        <code>Result{suffix}</code> fills the fields above for review. <code>Submit{suffix}</code> submits immediately.
        {ac && " Use [deg] or [rad] for phase."}
      </small>
      <button type="button" aria-keyshortcuts="Control+Enter Meta+Enter" disabled={!source.trim()} onClick={run}>
        <Icon name="run" />Run program<span className="toolbar-spacer" /><kbd>Ctrl+Enter</kbd>
      </button>
    </div>
  </section>;
}
