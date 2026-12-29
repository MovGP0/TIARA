import { useState } from "react";
import { Icon } from "../Icon";
import type { Send } from "./Lessons";
import type { Kind, LessonState, Task, TaskSet } from "./types";

const kinds = { choice: "Multiple choice", dc: "DC", ac: "AC", troubleshooting: "Troubleshooting" };
export const units = ["V", "A", "Ohm", "W", "Hz", "F", "H"];

function kindFor(type: Kind["type"], current: Kind): Kind
{
  if (type === "choice" || type === "troubleshooting") { return { type }; }
  const { unit, value, tolerance } = current.type === "dc" || current.type === "ac"
    ? current : { unit: "V", value: NaN, tolerance: 1 };
  return type === "ac" ? { type, value, unit, tolerance, phase: 0 } : { type, value, unit, tolerance };
}

function incomplete({ kind, name, file, version, prompt, points }: Task)
{
  if (!name.trim() || !prompt.trim()) { return "Enter a name and a question."; }
  if (!file) { return "Choose a saved circuit."; }
  if (!Number.isInteger(version) || version < 0 || (version === 0 && kind.type === "troubleshooting" && !kind.random))
  { return "Choose a valid circuit version."; }
  if (!Number.isInteger(points) || points < 1 || points > 1000) { return "Assign 1 to 1000 points."; }
  if (kind.type === "dc" || kind.type === "ac")
  {
    if (!Number.isFinite(kind.value) || (kind.type === "ac" && (kind.value < 0 || !Number.isFinite(kind.phase))))
    { return "Enter the expected answer."; }
    if (!(kind.tolerance >= 0 && kind.tolerance <= 100)) { return "Enter a tolerance from 0 to 100%."; }
  }
  return "";
}

interface Props
{
  state: LessonState;
  draft: TaskSet;
  dirty: boolean;
  send: Send;
  request: (type: "close" | "load" | "reset") => void;
  change: (draft: TaskSet) => void;
  start: () => void;
}

export function Author({ state, draft, dirty, send, request, change, start }: Props)
{
  const { title, tasks } = draft;
  const [selected, setSelected] = useState(0);
  const [known, setKnown] = useState<Record<string, number[]>>({});
  const current = Math.min(selected, Math.max(0, tasks.length - 1));
  const task = tasks[current];
  const kind = task?.kind;
  const random = kind?.type === "troubleshooting" && kind.random;
  const versions = task && known[task.file];
  const invalid = tasks.findIndex(incomplete);
  const total = tasks.reduce((sum, item) => sum + (item.points || 0), 0);
  const disabled = !title.trim() || !tasks.length || invalid !== -1;

  function update(patch: Partial<Task>)
  {
    change({ title, tasks: tasks.map((item, index) => index === current ? { ...item, ...patch } : item) });
  }

  function browse()
  {
    send({ type: "browse" }, ({ picked }) =>
    {
      if (!picked) { return; }
      setKnown({ ...known, [picked.file]: picked.versions });
      const version = picked.versions.includes(task.version) ? task.version : 0;
      update({ file: picked.file, version });
    });
  }

  function add()
  {
    const next: Task = { name: `Task ${tasks.length + 1}`, prompt: "", version: task?.version ?? 0,
      file: task?.file ?? "", points: 10, advisor: true, kind: { type: "choice" } };
    change({ title, tasks: [...tasks, next] });
    setSelected(tasks.length);
  }

  function move(to: number)
  {
    const reordered = [...tasks];
    reordered.splice(current, 1);
    reordered.splice(to, 0, task);
    change({ title, tasks: reordered });
    setSelected(to);
  }

  return <>
    <header>
      <h2>Task sets{dirty && <small> · Unsaved changes</small>}</h2>
      <button onClick={() => request("reset")}>New</button>
      <button onClick={() => request("load")}><Icon name="open" />Open…</button>
      <button disabled={disabled} onClick={() => send({ type: "save", set: draft })}><Icon name="save" />Save as…</button>
      <button aria-label="Close task sets" onClick={() => request("close")}>×</button>
    </header>
    <div className="lesson-columns">
      <section className="lesson-sidebar" aria-label="Task order">
        <div className="lesson-pad">
          <label>Set title<input data-lesson-focus value={title} onChange={event => change({ ...draft, title: event.target.value })} /></label>
          <div className="lesson-row"><h3>Tasks</h3><span className="toolbar-spacer" /><small>{tasks.length} / 15</small></div>
        </div>
        <ol className="lesson-task-list">
          {tasks.map((item, index) => <li key={index}>
            <button aria-current={index === current} onClick={() => setSelected(index)}>
              <span>{index + 1}</span><span>{item.name || "Untitled"}<small>{kinds[item.kind.type]} · {item.points || 0} pts</small></span>
            </button>
          </li>)}
        </ol>
        <div className="lesson-pad">
          <button onClick={add} disabled={tasks.length >= 15}>Add task</button>
          {task && <div className="lesson-row">
            <button disabled={!current} onClick={() => move(current - 1)}>Move up</button>
            <button disabled={current === tasks.length - 1} onClick={() => move(current + 1)}>Move down</button>
          </div>}
        </div>
      </section>
      {task ? <section className="lesson-pad" aria-label="Task editor">
        <div className="lesson-row">
          <h3>Task {current + 1} of {tasks.length}</h3>
          <span className="toolbar-spacer" />
          <button onClick={() => change({ title, tasks: tasks.filter((_, index) => index !== current) })}>Remove task</button>
        </div>
        <div className="lesson-row">
          <label>Task name<input value={task.name} maxLength={30} onChange={event => update({ name: event.target.value })} /></label>
          <label>Type<select value={kind.type} onChange={event => update({ kind: kindFor(event.target.value as Kind["type"], kind) })}>
            {Object.entries(kinds).map(([type, label]) => <option key={type} value={type}>{label}</option>)}
          </select></label>
          <label>Points<input type="number" min={1} max={1000} value={Number.isNaN(task.points) ? "" : task.points}
            onChange={event => update({ points: event.target.valueAsNumber })} /></label>
        </div>
        <label>Question<textarea rows={3} value={task.prompt} onChange={event => update({ prompt: event.target.value })} /></label>
        <div className="lesson-row lesson-source">
          <div className="lesson-file"><label htmlFor="lesson-file">Circuit</label><div className="lesson-row">
            <input id="lesson-file" value={task.file} placeholder="Choose a saved .tsm" readOnly />
            <button onClick={browse}>Browse…</button>
          </div></div>
          {random ? <label>Version<select disabled value="random"><option value="random">Random</option></select></label>
          : versions ? <label>Version<select value={task.version} onChange={event => update({ version: Number(event.target.value) })}>
            {versions.map(version => <option key={version} value={version}>{version ? `Version ${version}` : "Original"}</option>)}
          </select></label> : <label>Version (0 for original)<input type="number" min={0} disabled={!task.file}
            value={Number.isNaN(task.version) ? "" : task.version} onChange={event => update({ version: event.target.valueAsNumber })} /></label>}
        </div>
        <small>{state.folder ? `Circuit folder · ${state.folder}` : "The first saved circuit sets the folder for links in this task set."}</small>
        {(kind.type === "dc" || kind.type === "ac") ? <>
          <div className="lesson-row">
            <label>{kind.type === "ac" ? "Peak amplitude" : "Expected value"}
              <input type="number" step="any" min={kind.type === "ac" ? 0 : undefined} value={Number.isNaN(kind.value) ? "" : kind.value}
                onChange={event => update({ kind: { ...kind, value: event.target.valueAsNumber } })} />
            </label>
            <label>Unit<select value={kind.unit} onChange={event => update({ kind: { ...kind, unit: event.target.value } })}>
              {units.map(unit => <option key={unit}>{unit}</option>)}
            </select></label>
            {kind.type === "ac" && <label>Phase (°)<input type="number" step="any" value={Number.isNaN(kind.phase) ? "" : kind.phase}
              onChange={event => update({ kind: { ...kind, phase: event.target.valueAsNumber } })} /></label>}
            <label>Tolerance (%)<input type="number" min={0} max={100} step="any" value={Number.isNaN(kind.tolerance) ? "" : kind.tolerance}
              onChange={event => update({ kind: { ...kind, tolerance: event.target.valueAsNumber } })} /></label>
          </div>
          {kind.type === "ac" && <small>The tolerance also sets the allowed phase error in degrees.</small>}
        </> : kind.type === "choice"
          ? <small>Select a version with at least two answers and one correct choice in Exam Manager.</small>
          : <fieldset className="lesson-fault-settings">
            <legend>Troubleshooting</legend>
            <label className="lesson-check"><input type="checkbox" checked={!!kind.random}
              onChange={event => update({ kind: { ...kind, random: event.target.checked },
                version: Number.isInteger(task.version) && task.version > 0 ? task.version : 0 })} />
              Random fault version per attempt</label>
            <small>{random ? "Each student keeps the same fault version when returning to this task."
              : "Choose a numbered version with faults in Exam Manager."}</small>
            <div className="lesson-row">
              <label className="lesson-check"><input type="checkbox" checked={kind.faultsEnabled ?? true}
                onChange={event => update({ kind: { ...kind, faultsEnabled: event.target.checked } })} />
                Enable faults at start</label>
              <label className="lesson-check"><input type="checkbox" checked={kind.locked ?? true}
                onChange={event => update({ kind: { ...kind, locked: event.target.checked } })} />
                Lock fault switch</label>
            </div>
            <label className="lesson-check"><input type="checkbox" checked={!!kind.editing}
              onChange={event => update({ kind: { ...kind, editing: event.target.checked } })} />
              Allow meters, wires and component replacement</label>
          </fieldset>}
        <label className="lesson-check"><input type="checkbox" checked={task.advisor}
          onChange={event => update({ advisor: event.target.checked })} />Allow Advisor hints from this version</label>
      </section> : <div className="lesson-pad lesson-empty">
        <Icon name="library" />
        <h3>Create a task set</h3>
        <p>Enter a title and add a task. Link each question to a saved TIARA circuit and choose a version from Exam Manager.</p>
        <p className="lesson-muted">To use an existing set, open a .tiara-exam file.</p>
      </div>}
    </div>
    <footer>
      <strong>{total} points</strong>
      {invalid !== -1 && <small>Task {invalid + 1} · {incomplete(tasks[invalid])}</small>}
      <span className="toolbar-spacer" />
      <button className="primary" disabled={disabled} onClick={start}><Icon name="run" />Start session…</button>
    </footer>
  </>;
}
