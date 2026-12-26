import { useState, useSyncExternalStore } from "react";
import { multimeterCharacteristics } from "../bridge";
import { useUnit } from "./DeviceContext";
import { axes, CharacteristicSession, preset, type Device, type Draft, type Mode } from "./characteristics";
import { CharacteristicPlot } from "./CharacteristicPlot";
import { PanelKey } from "./controls/PanelControls";
import "./curve-tracer.css";

const modes: Record<Mode, string> = {
  diode: "Diode I–V", input: "Input · IB vs VBE", output: "Output · IC vs VCE", transfer: "Transfer · IC vs VBE",
};

export function useCharacteristicSession()
{
  const runtime = useUnit()?.runtime;
  const [fallback] = useState(() => new CharacteristicSession());
  return runtime ? (runtime.characteristics ??= new CharacteristicSession()) : fallback;
}

function Ports({ device }: { device: Device })
{
  const diode = device === "diode";
  const pnp = device === "pnp";
  return <div className="dmm-port-map">
    <svg viewBox="0 0 170 82" width="170" role="img"
      aria-label={diode ? "Anode to cathode" : "Base–emitter input and collector–emitter output, shared emitter"}>
      <g fill="none" stroke="currentColor" strokeWidth="2" strokeLinejoin="round">
        {diode ? <>
          <path d="M22 40H148M69 22V58L101 40ZM101 22V58" />
          <circle cx="18" cy="40" r="4" /><circle cx="152" cy="40" r="4" />
        </> : <>
          <path d="M22 40H72M72 21V59M72 31L102 12H148M72 49L102 68H148M102 68H22" />
          <path fill="currentColor" d={pnp ? "M79 54L92 56L87 64Z" : "M98 65L86 63L90 55Z"} />
          <circle cx="18" cy="40" r="4" /><circle cx="18" cy="68" r="4" />
          <circle cx="152" cy="12" r="4" /><circle cx="152" cy="68" r="4" />
          <circle cx="102" cy="68" r="2" fill="currentColor" />
        </>}
      </g>
      <g fill="currentColor" fontSize="13" fontWeight="bold">
        <text x="1" y="44">{diode ? "A" : "B"}</text>
        <text x="160" y={diode ? 44 : 16}>{diode ? "K" : "C"}</text>
        {!diode && <><text x="1" y="72">E</text><text x="160" y="72">E</text></>}
      </g>
    </svg>
    <div><strong>{diode ? "Two terminals" : "Common emitter · two ports"}</strong>
      <p>{diode ? "Sweep anode to cathode." : "Input B–E · Output C–E"}</p>
      {!diode && <small>{pnp ? "Use negative voltages and base currents." : "Use positive voltages and base currents."}</small>}
    </div>
  </div>;
}

export function CurveTracer({ session, back }: { session: CharacteristicSession; back: () => void })
{
  const { draft, capture, busy, error } = useSyncExternalStore(session.subscribe, session.snapshot);
  const { device, mode } = draft;
  const diode = device === "diode";
  const changeDevice = (next: Device) =>
  {
    if (device === next) { return; }
    const nextMode = next === "diode" ? "diode" : diode ? "output" : mode;
    const updated = preset(next, nextMode, !diode && next !== "diode" ? draft : undefined);
    session.edit({ ...updated, temperaturesC: draft.temperaturesC, points: draft.points });
  };
  const field = (name: Exclude<keyof Draft, "device" | "mode">, label: string) =>
    <label>{label}<input type="text" spellCheck={false} autoComplete="off" value={draft[name]}
      onChange={event => session.edit({ ...draft, [name]: event.target.value })} /></label>;
  return <div className="dmm-tracer">
    <div className="dmm-trace-row"><PanelKey onPress={back}>← Meter</PanelKey>
      <strong>Device characteristics</strong><small>Isolated virtual fixture</small>
    </div>
    <div className="dmm-trace-body">
      <form onSubmit={event => { event.preventDefault(); void session.measure(multimeterCharacteristics); }}>
        <div className="dmm-trace-row">
          {(["diode", "npn", "pnp"] as const).map(d =>
            <PanelKey key={d} pressed={d === device} onPress={() => changeDevice(d)}>{d === "diode" ? "Diode" : d.toUpperCase()}</PanelKey>)}
        </div>
        {!diode && <label>Characteristic<select aria-label="Characteristic" value={mode}
          onChange={event => session.edit(preset(device, event.target.value as Mode, draft))}>
          {(["output", "input", "transfer"] as const).map(m => <option value={m} key={m}>{modes[m]}</option>)}
        </select></label>}
        <div className="dmm-trace-fields">
          {field("startV", axes[mode].x + " start (V)")}{field("stopV", axes[mode].x + " stop (V)")}
        </div>
        {!diode && field("biases", mode === "output" ? "Base currents IB (A)" : "Collector voltages VCE (V)")}
        {field("temperaturesC", "Junction temperatures (°C)")}
        <small>Separate values with commas. Up to eight per list. The first temperature is the reference.</small>
        <details><summary>Model and resolution</summary>
          <div className="dmm-trace-fields">
            {field("saturationA", "IS (A)")}{field("emission", "Emission N")}
            {!diode && <>{field("beta", "Gain β")}{field("betaExponent", "Gain exponent XTB")}{field("earlyV", "Early VAF (V)")}</>}
            {field("points", "Samples")}
          </div>
          <small>Nominal 27 °C. {diode ? "" : "Set VAF to 0 to disable the Early effect. "}No breakdown or self-heating.</small>
        </details>
        {error && <span role="alert">{error}</span>}
        <button type="submit" className="vi-key dmm-sweep" disabled={busy}>{busy ? "Sweeping…" : "Trace curves"}</button>
      </form>
      <div className="dmm-curve-display">
        {capture ? <CharacteristicPlot capture={capture} /> : <div className="dmm-trace-empty">
          <strong>{modes[mode]}</strong>
          <p>Choose the bias and temperature steps, then trace the device.</p>
        </div>}
        <Ports device={device} />
      </div>
    </div>
    <small>Uses the model values above. No current is injected into the schematic. The curve CSV is separate from the live meter log.</small>
  </div>;
}
