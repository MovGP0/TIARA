import { useState } from "react";
import { Icon } from "../Icon";
import type { Send } from "./Lessons";
import type { Answer, Grade, Report } from "./types";

export function duration(seconds: number)
{
  return [Math.floor(seconds / 3600), Math.floor(seconds / 60) % 60, seconds % 60]
    .map(value => String(value).padStart(2, "0")).join(":");
}

export function Unlock({ send }: { send: Send })
{
  const [code, setCode] = useState("");
  return <form autoComplete="off" onSubmit={event =>
  {
    event.preventDefault();
    send({ type: "review", code });
    setCode("");
  }}>
    <header><h2>Session finished</h2></header>
    <div className="lesson-pad lesson-access">
      <h3>Return this computer to your supervisor</h3>
      <p className="lesson-muted">This session is local. Review the report before closing TIARA or the results will be lost.</p>
      <label>Supervisor code<input type="password" autoComplete="off" required maxLength={64} data-lesson-focus
        value={code} onChange={event => setCode(event.target.value)} /></label>
      <button className="primary" disabled={!code}><Icon name="locked" />Review results</button>
    </div>
  </form>;
}

function describe(answer: Answer | null, task: Grade)
{
  if (!answer) { return "No submission"; }
  switch (answer.type)
  {
    case "choice": return task.choices[answer.index];
    case "troubleshooting": return answer.ids.map(id => task.labels[id] || `Part ${id}`).join(", ");
    case "dc": return `${answer.value} ${answer.unit}`;
    case "ac": return `${answer.value} ${answer.unit} ∠ ${answer.phase}°`;
  }
}

const points = new Intl.NumberFormat(undefined, { maximumFractionDigits: 2 });

export function GradeTable({ report }: { report: Report })
{
  const { tasks } = report;
  return (
    <div className="lesson-table" tabIndex={0}>
      <table aria-label="Task results">
        <thead><tr><th>Task</th><th>Last answer</th><th>Expected</th><th>Attempts</th><th>Hints</th><th>Penalty</th><th>Score</th></tr></thead>
        <tbody>{tasks.map((task, index) => <tr key={index}>
          <th scope="row">{index + 1}. {task.name}
            {task.version != null && <small>Fault version {task.version}</small>}
          </th>
          <td>{describe(task.answer, task)}
            {task.answer && <small className={task.correct ? "lesson-correct" : "lesson-cost"}>
              {task.correct ? "Correct" : "Incorrect"}
            </small>}
            {!!task.replacements?.length && <small>Replaced {task.replacements.map(id => task.labels[id] || `Part ${id}`).join(", ")}</small>}
          </td>
          <td>{describe(task.expected, task)}</td>
          <td>{task.attempts}</td><td>{task.hints}</td><td>{task.penalty}%</td>
          <td><strong>{points.format(task.earned)} / {task.points}</strong></td>
        </tr>)}</tbody>
      </table>
    </div>
  );
}

export function Results({ report, elapsed, send, classSize }: { report: Report; elapsed: number; send: Send; classSize: number })
{
  const { title, mode, student, earned, possible, tasks } = report;
  return <>
    <header><h2>Supervisor report · {title}</h2><strong>{mode === "exam" ? "Examination" : "Training"}</strong></header>
    <div className="lesson-pad">
      <div className="lesson-row">
        <h3>{student}</h3>
        <span className="toolbar-spacer" />
        <span>{tasks.filter(t => t.answer).length} of {tasks.length} submitted</span>
        <span className="lesson-muted">· {duration(elapsed)}</span>
        <strong className="lesson-score">{points.format(earned)} / {possible} points</strong>
      </div>
      <GradeTable report={report} />
    </div>
    <footer><small>Export results from the class overview before ending the class.</small>
      <span className="toolbar-spacer" />
      <button className="primary" data-lesson-focus onClick={() => send({ type: "roster" })}>Class overview</button>
      {classSize === 1 && <button onClick={() => send({ type: "back" })}>Back to task set</button>}
    </footer>
  </>;
}
