import { useState } from "react";
import { createRoot } from "react-dom/client";
import { useInstrumentPreferences } from "../../src/instruments/useInstrumentPreferences";

function Panel({ slot }: { slot: number })
{
  const prefs = useInstrumentPreferences("impedance", slot);
  if (prefs.state === "loading") { return <output>Loading</output>; }
  if (prefs.state === "error")
  {
    return <><div role="alert">{prefs.message}</div><button onClick={prefs.reload}>Reload</button></>;
  }
  return <>
    <output>{prefs.settings.mode === "impedance" ? prefs.settings.frequencyHz + " Hz" : "DC"}</output>
    <span>{prefs.state}</span>
    <button onClick={() => prefs.save(old => ({
      mode: "impedance", frequencyHz: old.mode === "impedance" ? old.frequencyHz + 100 : 100,
    }))}>Increase</button>
    <button onClick={() => prefs.save(() => ({ mode: "resistance" }))}>Resistance</button>
    <button onClick={prefs.reset}>Reset</button>
  </>;
}

function Fixture()
{
  const [slot, setSlot] = useState(1);
  const [open, toggle] = useState(true);
  return <>
    <button onClick={() => setSlot(slot === 1 ? 2 : 1)}>Switch slot</button>
    <button onClick={() => toggle(!open)}>Toggle meter</button>
    {open && <Panel slot={slot} />}
  </>;
}

const root = document.getElementById("root");
if (root) { createRoot(root).render(<Fixture />); }
