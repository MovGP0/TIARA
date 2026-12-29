import { useState } from "react";
import { Icon } from "../Icon";
import { Dialog } from "../shared/Dialog";
import type { Send } from "./Lessons";
import { duration, GradeTable } from "./Results";
import type { Report, Roster } from "./types";
import "./supervisor.css";

const statusNames = { ready: "Ready", paused: "Paused", finished: "Finished" };
const points = new Intl.NumberFormat(undefined, { maximumFractionDigits: 2 });
const submitted = (report: Report) => report.tasks.filter(task => task.answer).length;

export function Supervisor({ roster, send }: { roster: Roster; send: Send })
{
  const { students, mode, title, exported } = roster;
  const [selected, select] = useState(roster.active);
  const [name, setName] = useState("");
  const [confirmation, confirm] = useState<"finalize" | "end">();
  const [saved, setSaved] = useState("");
  const student = name.trim();
  const duplicate = students.some(s => s.report.student.toLowerCase() === student.toLowerCase());
  const { status, elapsed, current, visited, report } = students[selected];
  const finished = students.filter(s => s.status === "finished").length;
  const finalizing = confirmation === "finalize";

  function enroll()
  {
    if (!student || duplicate) { return; }
    send({ type: "enroll", student }, reply =>
    {
      const index = reply.roster?.students.findIndex(s => s.report.student === student);
      if (index !== undefined && index >= 0) { select(index); }
      setName("");
      setSaved("");
    });
  }

  function save(format: "csv" | "json")
  {
    setSaved("");
    send({ type: "export", format }, reply =>
    {
      if (reply.roster?.exported) { setSaved(`Class results saved as ${format.toUpperCase()}.`); }
    });
  }

  return <>
    <header>
      <h2>Class overview · {title}</h2>
      <strong>{mode === "exam" ? "Examination" : "Training"}</strong>
      <small>· {finished} of {students.length} finished</small>
    </header>
    <div className="lesson-columns supervisor">
      <section className="lesson-sidebar" aria-label="Students">
        <div className="lesson-pad">
          <h3>Students</h3>
          <form onSubmit={event => { event.preventDefault(); enroll(); }}>
            <div className="lesson-row">
              <input aria-label="New student name" placeholder="Student name" maxLength={100}
                value={name} onChange={event => setName(event.target.value)} />
              <button aria-label="Add student" disabled={!student || duplicate}>Add</button>
            </div>
            {duplicate && <small className="lesson-cost" role="alert">This name is already in the class.</small>}
          </form>
        </div>
        <ol className="lesson-task-list">
          {students.map(({ report: entry, status: state }, index) =>
            <li key={entry.student}>
              <button aria-current={index === selected} data-lesson-focus={index === selected ? "" : undefined}
                onClick={() => select(index)}>
                <strong>{entry.student}</strong>
                <span className="supervisor-state" data-state={state}>{statusNames[state]}</span>
                <small>{submitted(entry)} of {entry.tasks.length} submitted · {points.format(entry.earned)} / {entry.possible} pts</small>
              </button>
            </li>)}
        </ol>
      </section>
      <section className="lesson-pad supervisor-detail" aria-label="Student progress">
        <div className="lesson-row">
          <h3>{report.student}</h3>
          <span className="supervisor-state" data-state={status}>{statusNames[status]}</span>
          <strong className="lesson-score">{points.format(report.earned)} / {report.possible} points</strong>
        </div>
        <div className="lesson-row lesson-muted">
          {status !== "ready" && <span>Last task · {report.tasks[current].name}</span>}
          <span className="toolbar-spacer" />
          <span>{visited.filter(Boolean).length} visited</span>
          <span>· {submitted(report)} submitted</span>
          <span>· {duration(elapsed)}</span>
        </div>
        <GradeTable report={report} />
        {status !== "finished" && <div className="lesson-row supervisor-controls">
          <small>Hand over this computer after opening the student view.</small>
          {status === "paused" && <button onClick={() => confirm("finalize")}>Finish attempt</button>}
          <button className="primary" onClick={() => send({ type: "resume", index: selected })}>
            <Icon name="run" />{status === "ready" ? "Start attempt" : "Resume attempt"}
          </button>
        </div>}
      </section>
    </div>
    <footer className="supervisor-footer">
      <small role="status">{saved || (exported ? "Class results saved." : "Export all student results before ending the class.")}</small>
      <button onClick={() => save("csv")}><Icon name="save" />Export CSV…</button>
      <button onClick={() => save("json")}><Icon name="save" />Export JSON…</button>
      <button onClick={() => confirm("end")}>End class</button>
    </footer>
    {confirmation && <Dialog title={finalizing ? "Finish this attempt?" : "End this class?"}
      busy={false} showHelp={false} helpAvailable={false} error="" initialFocus="footer button"
      submitLabel={finalizing ? "Finish attempt" : "End class"}
      onCancel={() => confirm(undefined)}
      onSubmit={() =>
      {
        confirm(undefined);
        if (finalizing) { send({ type: "finalize", index: selected }, () => setSaved("")); }
        else { send({ type: "back" }); }
      }}>
      {finalizing
        ? <p>{report.student} has submitted {submitted(report)} of {report.tasks.length} answers.
          The last submitted answers will be final. This attempt cannot be resumed.</p>
        : <p>{students.length - finished} of {students.length} students have unfinished attempts.
          Returning to the task set clears all local attempts and results.
          {!exported && " The current results have not been exported."}</p>}
    </Dialog>}
  </>;
}
