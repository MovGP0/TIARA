import { usePanelState } from "../docking/panelState";
import { ForwardAnnotation } from "./ForwardAnnotation";
import { format, layers } from "./rules";
import type { DesignProps, FootprintAssignment, Send, Setup } from "./types";

function dimension(value: number)
{
  return Number.isFinite(value) && value > 0 ? String(Number(value.toPrecision(12))) : "";
}

function Assignment({ item, send }: { item: FootprintAssignment; send: Send })
{
  const [picked, setPicked] = usePanelState<{ id: number; label: string }>(`wizard.footprint.${item.name}.picked`);
  const [expanded, setExpanded] = usePanelState(`wizard.footprint.${item.name}.expanded`, false);
  const { name, ready, source, issue, choices = [] } = item;
  const selected = picked && choices.find(option => option.id === picked.id && option.label === picked.label);
  async function apply()
  {
    if (!selected) { return; }
    if (await send({ kind: "selectFootprint", name, id: selected.id }))
    {
      setExpanded(false);
      setPicked(undefined);
    }
  }
  return <div className="pcb-assignment" role="group" aria-label={name}>
    <div className="pcb-assignment-text">
      <strong>{name}</strong>
      {source && <small>{source}</small>}
      {issue && <small className="pcb-assignment-issue">{issue}</small>}
    </div>
    {ready ? <div className="pcb-assignment-ready">Ready
      {choices.length > 0 && <button type="button" aria-expanded={expanded} aria-label={"Change record for " + name}
        onClick={() => setExpanded(!expanded)}>{expanded ? "Hide" : "Change…"}</button>}
    </div> :
      <button type="button" aria-label={"Choose footprint " + name} title="Choose a KiCad .kicad_mod file"
        onClick={() => void send({ kind: "footprint", name })}>Choose…</button>}
    {(!ready || expanded) && choices.length > 0 && <div className="pcb-record">
      <select aria-label={"FPL record for " + name} value={selected?.id ?? ""} title={selected?.label}
        onChange={event => setPicked(choices.find(option => String(option.id) === event.target.value))}>
        <option value="">Select an FPL record…</option>
        {choices.map(option => <option value={option.id} key={option.id}>{option.label}</option>)}
      </select>
      <button type="button" aria-label={"Use record for " + name} disabled={!selected}
        onClick={() => void apply()}>Use record</button>
    </div>}
  </div>;
}

export function Wizard({ view, busy, error, close, send, active }: DesignProps)
{
  const [existing, setExisting] = usePanelState("wizard.existing", false);
  const [all, setAll] = usePanelState("wizard.all", false);
  const [showAssignments, setShowAssignments] = usePanelState("wizard.showAssignments", false);
  const [filter, setFilter] = usePanelState("wizard.filter", "");
  const projects = view.projects.map((project, index) => ({ ...project, index })).filter(project => all || project.matching);
  const [selected, setSelected] = usePanelState<number>("wizard.selected");
  const project = projects.find(item => item.index === selected) ?? projects[0];
  const [setup, setSetup] = usePanelState("wizard.setup", view.setup);
  const [width, setWidth] = usePanelState("wizard.width", dimension(setup.width));
  const [height, setHeight] = usePanelState("wizard.height", dimension(setup.height));
  const factor = setup.unit === "mm" ? 1 : 25.4;
  const valid = [width, height].every(value => Number(value) * factor >= 1 && Number(value) * factor <= 2000);
  const automationError = setup.autoRoute && !setup.autoPlace;
  const missing = view.footprints.filter(item => !item.ready);
  const resolved = view.footprints.filter(item => item.ready && (item.source || item.issue || item.choices?.length));
  const selectable = missing.some(item => item.choices?.length);
  const canFilter = missing.length + resolved.length > 6;
  const needle = canFilter ? filter.trim().toLowerCase() : "";
  const assignments = [...missing, ...resolved].filter(item => !needle ||
    [item.name, item.source, item.issue].some(value => value?.toLowerCase().includes(needle)) ||
    item.choices?.some(choice => choice.label.toLowerCase().includes(needle)));
  function setTemplate(template: boolean, source = view.template)
  {
    setSetup({ ...setup, template,
      autoPlace: template ? source?.autoPlace ?? setup.autoPlace : setup.autoPlace,
      autoRoute: template ? source?.autoRoute ?? setup.autoRoute : setup.autoRoute });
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
  if (view.forward)
  {
    return active ? <ForwardAnnotation summary={view.forward} busy={busy} error={error} send={send} /> : null;
  }
  const canCompare = project?.format === "tiara" && project.matching;
  const disabled = busy || (existing ? !project : !valid || automationError || (setup.template && !view.template));
  return <form className="pcb-wizard" tabIndex={-1}
    onKeyDown={event =>
    {
      if (!active) { return; }
      if (event.key === "Escape" && !event.repeat) { event.preventDefault(); close(); }
      if (event.key === "F5" || ((event.ctrlKey || event.metaKey) && ["n", "o", "s", "p"].includes(event.key.toLowerCase()))) { event.preventDefault(); }
    }}
    onSubmit={event =>
    {
      event.preventDefault();
      if (disabled) { return; }
      void send({ kind: "start", ...setup, project: existing ? project.index : null,
        width: valid ? Number(width) : view.setup.width, height: valid ? Number(height) : view.setup.height });
    }}>
    <fieldset className="dialog-fields" disabled={busy}>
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
      {existing && canCompare && <>
        <div className="pcb-row">
          <button type="button" onClick={() => void send({ kind: "previewForward", project: project.index })}>Compare schematic…</button>
          <button type="button" aria-expanded={showAssignments} onClick={() => setShowAssignments(!showAssignments)}>
            {showAssignments ? "Hide footprints" : "Choose footprints…"}</button>
        </div>
        <small>Compare before updating a changed schematic. OK opens an exact match.</small>
      </>}
    </section>
    <fieldset disabled={existing}>
      <legend>Board outline</legend>
      <div className="pcb-row">
        <label><input type="radio" name="dimensions" checked={!setup.template} onChange={() => setTemplate(false)} />No template</label>
        <label><input type="radio" name="dimensions" checked={setup.template} onChange={() => setTemplate(true)} />Use board template</label>
        <button type="button" disabled={!setup.template} onClick={() => void browseTemplate()}>Browse…</button>
      </div>
      {setup.template && <small>{view.template?.name ?? "Choose a TIARA board template (.tiaratemplate) or a rectangular .tpc outline."}</small>}
      {setup.template && view.template?.rules && <div className="pcb-template-summary">
        <strong>{layers.find(layer => layer.count === view.template?.rules?.layers)?.label}</strong>
        <span>Grid {format(view.template.rules.grid)} mm · Clearance {format(view.template.rules.clearance)} mm · Track width {format(view.template.rules.width)} mm</span>
        {view.template.rules.classes.length > 0 && <span>Classes · {view.template.rules.classes.map(item => item.name + " " + format(item.width) + " mm").join(", ")}</span>}
      </div>}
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
    {(!existing || (canCompare && showAssignments)) && <section>
      {existing && <small>Choose footprints for new or changed packages. Existing pad geometry is kept for unchanged packages.</small>}
      <h3>Footprints <span>{view.footprints.length - missing.length} of {view.footprints.length} ready</span></h3>
      {!!missing.length && <small>{selectable ? "Use a matching FPL record or choose a KiCad .kicad_mod file."
        : "Choose the matching KiCad .kicad_mod file for each missing footprint."}</small>}
      {canFilter && <input type="search" aria-label="Filter footprints" placeholder="Filter by footprint or source"
        value={filter} onChange={event => setFilter(event.target.value)}
        onKeyDown={event => { if (event.key === "Enter") { event.preventDefault(); } }} />}
      {(!!missing.length || !!resolved.length) && <div className="pcb-assignments">
        {assignments.map(item => <Assignment key={item.name} item={item} send={send}/>)}
        {!assignments.length && <small>No matching footprints.</small>}
      </div>}
    </section>}
    {view.message && <small role="status">{view.message}</small>}
    </fieldset>
    {error && <p className="dialog-error" role="alert">{error}</p>}
    <footer>
      <button type="button" disabled={busy} onClick={close}>Cancel</button>
      <button type="submit" className="primary" disabled={disabled}>{busy ? "Running…" : "OK"}</button>
    </footer>
  </form>;
}
