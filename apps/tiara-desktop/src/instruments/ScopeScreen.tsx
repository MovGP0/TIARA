import { PanelKey } from "./controls/PanelControls";
import { readingText } from "./controls/units";
import { Numeric, XYControls, type ViewProps } from "./ScopeMath";
import { type Screen, standardScreen, zoomSettings } from "./scopeProjection";
import { origin, palette, path, xyPath, type Result, type ScopeView } from "./scopeView";
import { useScopeSession } from "./scopeSession";
import { Traces } from "./ScopeTraces";
import type { Scope, ScopeSettings } from "./scopeTypes";

export function ScreenTools({ view, edit, roll, segments }: ViewProps & { roll: boolean; segments: boolean })
{
  const { screen } = view;
  const session = useScopeSession();
  const set = (patch: Partial<Screen>) => edit({ screen: { ...screen, ...patch } });
  return <>
    <details open><summary>Time and X/Y</summary>
      {!roll && !segments ? <XYControls view={view} edit={edit} /> : <small>X/Y unavailable in roll and segmented modes.</small>}
      {!roll && <>
        <label>Zoom<select value={screen.zoom} onChange={event => set({ zoom: Number(event.target.value) })}>
          {[1, 2, 5, 10, 20, 50, 100].map(n => <option value={n} key={n}>{n === 1 ? "Off" : n + "×"}</option>)}
        </select></label>
        {screen.zoom > 1 && <>
          <label>Expand around<select value={screen.anchor} onChange={event =>
            set({ anchor: event.target.value as Screen["anchor"], pan: 0 })}>
            {["Left", "Center", "Trigger", "Right"].map(name => <option key={name}>{name}</option>)}
          </select></label>
          <label>Pan · {screen.pan}%<input type="range" min={-100} max={100} step={0.1} value={screen.pan}
            onChange={event => set({ pan: Number(event.target.value) })} /></label>
        </>}
      </>}
    </details>
    <details><summary>Panes</summary>
      <div className="scope-pair">
        <PanelKey pressed={screen.main} onPress={() => set({ main: !screen.main })}>Main view</PanelKey>
        <PanelKey disabled={roll || segments} pressed={screen.sideXY} onPress={() => set({ sideXY: !screen.sideXY })}>X/Y pane</PanelKey>
        <PanelKey pressed={screen.mathPane} onPress={() => set({ mathPane: !screen.mathPane })}>Math pane</PanelKey>
        <PanelKey pressed={screen.table} onPress={() => set({ table: !screen.table })}>Result table</PanelKey>
      </div>
      <Numeric label="Pane height (px)" min={120} max={600} value={screen.height} change={height => set({ height })} />
      <PanelKey onPress={() => set({ main: true, sideXY: false, mathPane: false, table: false, zoom: 1,
        height: standardScreen.height })}>Restore layout</PanelKey>
    </details>
    <details><summary>Trace appearance</summary>
      <div className="scope-pair">
        <PanelKey pressed={screen.dots} onPress={() => set({ dots: !screen.dots })}>Dots</PanelKey>
        <PanelKey pressed={screen.scales} onPress={() => set({ scales: !screen.scales })}>Scale labels</PanelKey>
      </div>
      <label>Grid<select value={screen.grid} onChange={e => set({ grid: e.target.value as Screen["grid"] })}>
        {["Full", "Axes", "None"].map(g => <option key={g}>{g}</option>)}
      </select></label>
      <label>Intensity<input type="range" min={0.05} max={1} step={0.05} value={screen.intensity}
        onChange={e => set({ intensity: Number(e.target.value) })} /></label>
      <label>Persistence<select disabled={roll} value={screen.persistence}
        onChange={e => set({ persistence: Number(e.target.value) })}>
        {[0, 0.001, 0.01, 0.1, 1, 10, -1].map(n =>
          <option value={n} key={n}>{n < 0 ? "Infinite" : n ? readingText(n, "s") : "Off"}</option>)}
      </select></label>
      {screen.persistence !== 0 && <>
        <small>Brightness follows repeated hits. Decay follows simulation time. Stop freezes the display.</small>
        <div className="scope-pair">
          <PanelKey pressed={screen.grade} onPress={() => set({ grade: !screen.grade })}>Color grade</PanelKey>
          <PanelKey onPress={() => { session.history = {}; set({}); }}>Clear trails</PanelKey>
        </div>
      </>}
    </details>
  </>;
}

export function ExtraPanes({ view, results, settings, scope, zoom }: {
  view: ScopeView; results: Result[]; settings: ScopeSettings; scope?: Scope; zoom?: [number, number];
})
{
  const { screen, xy, math } = view;
  const record = scope?.capture;
  const height = screen.height;
  const active = results.some(r => r.values);
  return <>
    {record && zoom && <section className="scope-extra">
      Zoom · {readingText((zoom[1] - zoom[0]) * record.stepSeconds / 10, "s")}/div
      <svg viewBox="0 0 1000 800" preserveAspectRatio="none" style={{ height }} role="img" aria-label="Enlarged interval">
        <Traces capture={record} settings={zoomSettings(record, settings, zoom)} screen={screen} />
      </svg>
    </section>}
    {screen.sideXY && <section className="scope-extra">
      X CH{xy.x + 1} · Y CH{xy.y + 1}
      <svg viewBox="0 0 1000 800" preserveAspectRatio="none" style={{ height }} role="img" aria-label="Linked X/Y">
        <path d="M500 0v800M0 400h1000" stroke="#455965" />
        <path d={xyPath(record, xy, settings.channels) ?? ""} stroke="#8ef2bb" fill="none" />
      </svg>
    </section>}
    {screen.mathPane && <section className="scope-extra">
      {active ? "Math · " + readingText(settings.secondsPerDiv, "s") + "/div" : "Enable a time-domain math trace"}
      {record && active && <svg viewBox="0 0 1000 800" preserveAspectRatio="none" style={{ height }} role="img" aria-label="Linked math">
        <path d="M500 0v800M0 400h1000" stroke="#455965" />
        {results.map(({values}, i) => values && <path key={i} fill="none" stroke={palette[i]}
          d={path(values.length, j => 500 + 100 * (settings.positionDiv + (j * record.stepSeconds - origin(record, values.length)) / settings.secondsPerDiv),
            j => 400 - 100 * (values[j] + math[i].offset) / math[i].scale)} />)}
      </svg>}
    </section>}
    {screen.table && <section className="scope-extra">
      <table aria-label="Channel results"><thead><tr>{["Source","Min","Max","Mean","RMS","Frequency"].map(h => <th key={h}>{h}</th>)}</tr></thead>
        <tbody>{record?.channels.map((t, i) => {
          if (!t) { return null; }
          const m = t.measurements;
          return <tr key={i}><th>{settings.channels[i].label || "CH" + (i + 1)}</th>
            {[m.minVolts, m.maxVolts, m.meanVolts, m.rmsVolts, m.frequencyHz].map((v,j) =>
              <td key={j}>{v == null ? "—" : readingText(v, j === 4 ? "Hz" : settings.channels[i].unit ?? "V")}</td>)}
          </tr>;
        })}</tbody>
      </table>
    </section>}
  </>;
}
