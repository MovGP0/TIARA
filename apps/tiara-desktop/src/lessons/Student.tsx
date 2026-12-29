import { useEffect, useState } from "react";
import { Dialog } from "../shared/Dialog";
import type { Snapshot } from "../types";
import { LessonCircuit, Replacement } from "./LessonCircuit";
import { StudentInterpreter } from "./StudentInterpreter";
import { units } from "./Author";
import type { Send } from "./Lessons";
import type { Answer, StudentView } from "./types";
import { duration } from "./Results";

function Timer({ elapsed }: { elapsed: number })
{
  const [seconds, setSeconds] = useState(elapsed);
  useEffect(() =>
  {
    const start = performance.now();
    const tick = () => setSeconds(elapsed + Math.floor((performance.now() - start) / 1000));
    tick();
    const timer = window.setInterval(tick, 1000);
    return () => window.clearInterval(timer);
  }, [elapsed]);
  return <span role="timer" aria-label="Time elapsed">{duration(seconds)}</span>;
}

function Advisor({ view, send }: { view: StudentView; send: Send })
{
  const { hints, nextPenalty, penalty } = view;
  const [confirm, setConfirm] = useState(false);
  const [index, setIndex] = useState(hints.length - 1);
  if (!hints.length && nextPenalty === null) { return null; }

  function reveal()
  {
    setConfirm(false);
    send({ type: "reveal", index: hints.length, confirm: !!nextPenalty }, () => setIndex(hints.length));
  }

  return <section className="lesson-advisor" aria-label="Advisor">
    <div className="lesson-row">
      <strong>Advisor</strong><span className="toolbar-spacer" />
      {penalty > 0 && <span className="lesson-cost">{penalty}% penalty</span>}
    </div>
    {hints.length > 0 && <>
      <p className="lesson-pre" aria-live="polite">{hints[index]}</p>
      <div className="lesson-row">
        <small>Hint {index + 1} of {hints.length} opened</small>
        <span className="toolbar-spacer" />
        <button disabled={!index} onClick={() => setIndex(index - 1)}>Previous</button>
        <button disabled={index >= hints.length - 1} onClick={() => setIndex(index + 1)}>Next</button>
      </div>
    </>}
    {nextPenalty !== null && <button onClick={() => nextPenalty ? setConfirm(true) : reveal()}>
      Open hint {hints.length + 1} · {nextPenalty ? `${nextPenalty}% penalty` : "Free"}
    </button>}
    {confirm && <Dialog title="Open hint?" onCancel={() => setConfirm(false)} onSubmit={reveal}
      submitLabel="Open hint" initialFocus="footer button" busy={false} error="" showHelp={false} helpAvailable={false}>
      <p>This will deduct {nextPenalty}% of this task’s points. You can read the hint again for free.</p>
    </Dialog>}
  </section>;
}

function initial(view: StudentView): Answer
{
  if (view.answer) { return view.answer; }
  switch (view.kind)
  {
    case "choice": return { type: "choice", index: -1 };
    case "troubleshooting": return { type: "troubleshooting", ids: [] };
    case "dc": return { type: "dc", value: NaN, unit: "" };
    case "ac": return { type: "ac", value: NaN, phase: NaN, unit: "" };
  }
}

function complete(answer: Answer)
{
  switch (answer.type)
  {
    case "choice": return answer.index >= 0;
    case "troubleshooting": return answer.ids.length > 0;
    case "dc": return Number.isFinite(answer.value) && !!answer.unit;
    case "ac": return Number.isFinite(answer.value) && answer.value >= 0 && Number.isFinite(answer.phase) && !!answer.unit;
  }
}

interface FieldsProps { view: StudentView; sheet: Snapshot; answer: Answer; change: (answer: Answer) => void }

function AnswerFields({ view, sheet, answer, change }: FieldsProps)
{
  if (answer.type === "choice")
  {
    return <div className="lesson-options">{view.choices.map((choice, index) =>
      <label key={index} className="lesson-check"><input type="radio" name="choice" checked={answer.index === index}
        onChange={() => change({ type: "choice", index })} /><span className="lesson-pre">{choice}</span></label>)}</div>;
  }
  if (answer.type === "troubleshooting")
  {
    const { ids } = answer;
    const labels = new Map(sheet.parts.map(part => [part.id, part.label]));
    return <><strong>Select all originally faulty components</strong>
      <div className="lesson-options">{view.candidates.map(id =>
        <label key={id} className="lesson-check"><input type="checkbox" checked={ids.includes(id)}
          onChange={event => change({ type: "troubleshooting", ids: event.target.checked ? [...ids, id] : ids.filter(i => i !== id) })} />
          {labels.get(id) || `Part ${id}`}</label>)}</div>
    </>;
  }
  return <div className="lesson-row">
    <label>{answer.type === "ac" ? "Peak amplitude" : "Value"}
      <input type="number" step="any" min={answer.type === "ac" ? 0 : undefined}
        value={Number.isNaN(answer.value) ? "" : answer.value} onChange={event => change({ ...answer, value: event.target.valueAsNumber })} />
    </label>
    <label>Unit<select value={answer.unit} onChange={event => change({ ...answer, unit: event.target.value })}>
      <option value="">Select</option>{units.map(unit => <option key={unit}>{unit}</option>)}
    </select></label>
    {answer.type === "ac" && <label>Phase (°)<input type="number" step="any" value={Number.isNaN(answer.phase) ? "" : answer.phase}
      onChange={event => change({ ...answer, phase: event.target.valueAsNumber })} /></label>}
  </div>;
}

interface Props
{
  view: StudentView; sheet: Snapshot; measurements?: string; elapsed: number; send: Send; finish: () => void; supervise: () => void;
}

export function Student({ view, sheet, measurements, elapsed, send, finish, supervise }: Props)
{
  const [drafts, setDrafts] = useState<Record<number, Answer | undefined>>({});
  const [programs, setPrograms] = useState<Record<number, string>>({});
  const { current, tasks, mode, student, title } = view;
  const answer = drafts[current] ?? initial(view);
  const task = tasks[current];

  function changeAnswer(next?: Answer)
  {
    setDrafts(previous => ({ ...previous, [current]: next }));
  }

  return <>
    <header>
      <h2>{mode === "exam" ? "Examination" : "Training"} · {title}</h2>
      <strong>{student}</strong>
      <Timer elapsed={elapsed} />
    </header>
    <div className="lesson-study">
      <section className="lesson-sidebar" aria-label="Tasks">
        <div className="lesson-pad">
          <h3>Tasks</h3>
          <small>{tasks.filter(t => t.submitted).length} of {tasks.length} submitted</small>
        </div>
        <ol className="lesson-task-list">{tasks.map(({ name, submitted, visited }, index) =>
          <li key={index}>
            <button data-lesson-focus={current === index ? "" : undefined} aria-current={current === index}
              onClick={() => send({ type: "select", index })}>
              <span>{index + 1}</span><span>{name}
                <small>{drafts[index] ? "Unsubmitted edit" : submitted ? "Submitted" : visited ? "Visited" : "Not started"}</small>
              </span>
            </button>
          </li>)}
        </ol>
      </section>
      <section className="lesson-diagram" aria-label="Task circuit">
        <div className="lesson-pad">
          <div className="lesson-row">
            <h3>{task.name}</h3>
            <span className="toolbar-spacer" />
            <strong>{task.points} pts</strong>
          </div>
          <p className="lesson-pre">{view.prompt}</p>
          {view.kind === "troubleshooting" && <div className="lesson-row">
            {view.troubleshooting && <label className="lesson-check">
              <input type="checkbox" checked={view.troubleshooting.enabled} disabled={view.troubleshooting.locked}
                onChange={event => send({ type: "faults", enabled: event.target.checked })} />
              Faults enabled
            </label>}
            {view.troubleshooting?.locked && <small>Locked by teacher</small>}
            <small>The diagram shows nominal values.</small>
          </div>}
        </div>
        <LessonCircuit key={current} sheet={sheet} editing={!!view.troubleshooting?.editing} send={send} />
        {measurements && <pre tabIndex={0} aria-label="Measurements" aria-live="polite">{measurements}</pre>}
      </section>
      <section className="lesson-pad lesson-responses" aria-label="Your answer">
        <h3>Your answer</h3>
        <form onSubmit={event =>
        {
          event.preventDefault();
          if (complete(answer)) { send({ type: "submit", answer }, () => changeAnswer()); }
        }}>
          <AnswerFields view={view} sheet={sheet} answer={answer} change={changeAnswer} />
          <button className="primary" disabled={!complete(answer)}>Submit answer</button>
        </form>
        {task.submitted && <p role="status" className={drafts[current] || mode === "exam" ? "" : view.feedback ? "lesson-correct" : "lesson-cost"}>
          {drafts[current] ? "Submit to replace your previous answer."
            : mode === "exam" || view.feedback === null ? "Answer submitted." : view.feedback ? "Correct." : "Incorrect. Try again."}
        </p>}
        {(view.kind === "dc" || view.kind === "ac") && <StudentInterpreter key={`interpreter-${current}`} kind={view.kind}
          source={programs[current] ?? ""} change={source => setPrograms(previous => ({ ...previous, [current]: source }))}
          send={send} changeAnswer={changeAnswer} />}
        {view.troubleshooting?.editing && <Replacement key={`replacement-${current}`} sheet={sheet} send={send}
          candidates={view.candidates} replacements={view.troubleshooting.replacements} />}
        <Advisor key={current} view={view} send={send} />
      </section>
    </div>
    <footer><small>Only your last submitted answer for each task counts.</small>
      <span className="toolbar-spacer" />
      <button onClick={supervise}>Supervisor</button>
      <button onClick={finish}>Finish session</button>
    </footer>
  </>;
}
