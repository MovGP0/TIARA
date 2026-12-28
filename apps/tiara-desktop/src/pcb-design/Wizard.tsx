import { useState } from "react";
import { Dialog } from "../shared/Dialog";
import type { DesignProps, Setup } from "./types";

function dimension(value: number)
{
  return Number.isFinite(value) && value > 0 ? String(Number(value.toPrecision(12))) : "";
}

export function Wizard({ view, busy, error, close, send }: DesignProps)
{
  const [existing, setExisting] = useState(false);
  const [all, setAll] = useState(false);
  const projects = view.projects.map((project, index) => ({ ...project, index })).filter(project => all || project.matching);
  const [selected, setSelected] = useState<number>();
  const project = projects.find(item => item.index === selected) ?? projects[0];
  const [setup, setSetup] = useState(view.setup);
  const [width, setWidth] = useState(dimension(setup.width));
  const [height, setHeight] = useState(dimension(setup.height));
  const factor = setup.unit === "mm" ? 1 : 25.4;
  const valid = [width, height].every(value => Number(value) * factor >= 1 && Number(value) * factor <= 2000);
  const automationError = setup.autoRoute && !setup.autoPlace;
  const missing = view.footprints.filter(item => !item.ready);
  function setTemplate(template: boolean, source = view.template)
  {
    setSetup({ ...setup, template });
    if (template && source)
    {
      setWidth(dimension(source.width / factor));
      setHeight(dimension(source.height / factor));
    }
  }
  async function browseTemplate()
  {
    const result = await send({ kind: "browse" });
    if (result?.template && result.revision !== view.revision) { setTemplate(true, result.template); }
  }
  async function browseProject()
  {
    const result = await send({ kind: "openProject" });
    if (result && result.revision !== view.revision)
    {
      setAll(!result.projects[0]?.matching);
      setSelected(0);
    }
  }
  function changeUnit(unit: Setup["unit"])
  {
    const convert = factor / (unit === "mm" ? 1 : 25.4);
    setWidth(dimension(Number(width) * convert));
    setHeight(dimension(Number(height) * convert));
    setSetup({ ...setup, unit });
  }
  return <Dialog title="PCB Design" className="pcb-wizard" busy={busy} error={error} showHelp={false} helpAvailable={false}
    initialFocus="input[type=radio]:checked" onCancel={close}
    submitDisabled={existing ? !project : !valid || automationError || (setup.template && !view.template)}
    onKeyDown={event => { if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "p") { event.preventDefault(); } }}
    onSubmit={() => void send({ kind: "start", ...setup, project: existing ? project.index : null,
      width: valid ? Number(width) : view.setup.width, height: valid ? Number(height) : view.setup.height })}>
    <section>
      <h3>{view.name}</h3>
      <div className="pcb-row">
        <label><input type="radio" name="project" checked={!existing} onChange={() => setExisting(false)} />Start new project</label>
        <label><input type="radio" name="project" checked={existing} onChange={() => setExisting(true)} />Modify existing project</label>
      </div>
      <fieldset disabled={!existing} className="pcb-row">
        <select aria-label="Existing project" value={project?.index ?? ""} onChange={event => setSelected(Number(event.target.value))}>
          {projects.length === 0 && <option value="">No matching projects</option>}
          {projects.map(item => <option key={item.index} value={item.index}>{item.name}{item.format === "tpc" ? " (legacy)" : ""}</option>)}
        </select>
        <button type="button" onClick={() => void browseProject()}>Open project…</button>
        <label><input type="checkbox" checked={all} onChange={event => { setAll(event.target.checked); setSelected(undefined); }} />Show all projects</label>
      </fieldset>
    </section>
    <fieldset disabled={existing}>
      <legend>Board outline</legend>
      <div className="pcb-row">
        <label><input type="radio" name="dimensions" checked={!setup.template} onChange={() => setTemplate(false)} />No template</label>
        <label><input type="radio" name="dimensions" checked={setup.template} onChange={() => setTemplate(true)} />Use board template</label>
        <button type="button" disabled={!setup.template} onClick={() => void browseTemplate()}>Browse…</button>
      </div>
      {setup.template && <small>{view.template?.name ?? "Choose a rectangular .tpc template to read its dimensions."}</small>}
      <div className="pcb-row pcb-size">
        <label>Board width<input type="number" step="any" value={width} onChange={event => setWidth(event.target.value)} /></label>
        <label>Board height<input type="number" step="any" value={height} onChange={event => setHeight(event.target.value)} /></label>
        <label>Units<select value={setup.unit} onChange={event => changeUnit(event.target.value as Setup["unit"])}>
          <option value="mm">mm</option><option value="inch">inch</option>
        </select></label>
      </div>
      {!existing && !valid && <small role="alert">Board width and height must each be between 1 and 2,000 mm.</small>}
      <div className="pcb-row">
        <label><input type="checkbox" checked={setup.autoPlace} onChange={event => setSetup({ ...setup, autoPlace: event.target.checked })} />Autoplacement</label>
        <label><input type="checkbox" checked={setup.autoRoute} onChange={event => setSetup({ ...setup, autoRoute: event.target.checked })} />Autorouting</label>
      </div>
      {!existing && automationError && <small role="alert">Enable autoplacement to route a new board, or route it after manual placement.</small>}
    </fieldset>
    {!existing && <section>
      <h3>Footprints <span>{view.footprints.length - missing.length} of {view.footprints.length} ready</span></h3>
      {!!missing.length && <small>Choose the matching KiCad .kicad_mod file for each missing footprint.</small>}
      <div className="pcb-missing">{missing.map(item => <div key={item.name} className="pcb-row">
        <span>{item.name}</span>
        <button type="button" aria-label={"Choose footprint " + item.name}
          onClick={() => void send({ kind: "footprint", name: item.name })}>Choose…</button>
      </div>)}</div>
    </section>}
    {view.message && <small role="status">{view.message}</small>}
  </Dialog>;
}
