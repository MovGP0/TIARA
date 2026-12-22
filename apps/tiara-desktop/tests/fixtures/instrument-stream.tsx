import { useState } from "react";
import { createRoot } from "react-dom/client";
import { instrumentPort } from "../../src/bridge";
import { InstrumentProvider, useInstrument } from "../../src/instruments/InstrumentProvider";
import type { Mode, Port } from "../../src/instruments/types";

const requested = new URLSearchParams(location.search).get("mode");
const mode: Mode = requested === "digital" ? { type: "digital", endSeconds: 1.5e-9, ideal: true } :
  requested === "impedance" ? { type: "impedance" } : { type: "transient" };

function Panel({ name }: { name: string })
{
  const [paused, pause] = useState(false);
  const [wire, connect] = useState(1);
  const [unsupported, change] = useState(false);
  const port: Port = mode.type === "impedance" ? {
    type: "impedance", leads: [{ type: "wire", value: wire }, { type: "ground" }], frequencyHz: 1000 * wire,
  } : unsupported || mode.type === "digital" ? { type: "logic", terminal: { type: "wire", value: wire } } :
    { type: "voltage", leads: [{ type: "wire", value: wire }, { type: "ground" }] };
  const view = useInstrument({ mode, stepPs: 1000, frames: 8,
    channels: wire ? [{ number: 0, port }] : [], paused });
  const samples = view.state === "live" ? view.frames.map(frame => frame.readings[0]) : [];
  return <section aria-label={name}>
    <output>{view.state === "live" ?
      view.measurements.length ? view.measurements.map(item => item.type).join(",") :
        samples.map(value => value.type === "voltage" ? value.volts : value.type === "logic" ? value.level : "?").join(",") :
      view.state === "error" ? view.message : view.state}</output>
    <button onClick={() => pause(!paused)}>{paused ? "Resume" : "Pause"}</button>
    <button onClick={() => connect(wire === 1 ? 2 : 1)}>Change wire</button>
    <button onClick={() => connect(0)}>Disconnect</button>
    <button onClick={() => change(!unsupported)}>Toggle logic</button>
  </section>;
}

function Fixture()
{
  const [owner, select] = useState("first");
  const [one, mountOne] = useState(true);
  const [two, mountTwo] = useState(true);
  return <InstrumentProvider owner={owner} port={instrumentPort}>
    <button onClick={() => select(owner === "first" ? "second" : "first")}>Switch document</button>
    <button onClick={() => mountOne(!one)}>Toggle A</button>
    <button onClick={() => mountTwo(!two)}>Toggle B</button>
    {one && <Panel name="Meter A" />}
    {two && <Panel name="Meter B" />}
  </InstrumentProvider>;
}

const root = document.getElementById("root");
if (root) { createRoot(root).render(<Fixture />); }
