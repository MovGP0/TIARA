import { useState } from "react";
import { createRoot } from "react-dom/client";
import { Dial } from "../../src/instruments/controls/Dial";
import { Connector, Indicator, PanelKey, TraceLabel } from "../../src/instruments/controls/PanelControls";
import { quantity } from "../../src/instruments/controls/units";
import { useInstrumentPreferences } from "../../src/instruments/useInstrumentPreferences";

function Controls({ frequency, change }: { frequency: number; change: (value: number) => void })
{
  const [positive, connect] = useState(true);
  const [common, ground] = useState(true);
  const [hold, freeze] = useState(false);
  const [stop, pause] = useState(false);
  const [error, fail] = useState(false);
  const state = error ? "error" : !positive || !common ? "disconnected" : stop ? "stopped" : hold ? "held" : "live";
  return <article>
    <header><strong>Test source</strong><Indicator state={state} detail={error ? "No excitation" : undefined} /></header>
    <aside><TraceLabel channel="ch1">CH 1 · Frequency</TraceLabel>
      <output>{state === "live" || state === "held" ? quantity(frequency, "Hz") : "—"}</output>
    </aside>
    <Dial label="Frequency" unit="Hz" min={0.001} max={100000} coarse={100} fine={1}
      value={frequency} onChange={change} disabled={hold} />
    <section>
      <PanelKey pressed={hold} channel="ch1" onPress={() => freeze(!hold)}>Hold</PanelKey>
      <PanelKey onPress={() => pause(!stop)} disabled={hold}>{stop ? "Run" : "Stop"}</PanelKey>
      <PanelKey pressed={error} onPress={() => fail(!error)}>Fault</PanelKey>
    </section>
    <footer>
      <Connector label="HI" channel="positive" connection={positive ? "Node 1" : undefined} onPress={() => connect(!positive)} />
      <Connector label="COM" channel="common" connection={common ? "Ground" : undefined} onPress={() => ground(!common)} />
    </footer>
  </article>;
}

function Fixture({ initial = 1000, save }: { initial?: number; save?: (value: number) => void })
{
  const [frequency, change] = useState(initial);
  return <Controls frequency={frequency} change={value => { change(value); save?.(value); }} />;
}

function Restored()
{
  const prefs = useInstrumentPreferences("impedance", 1);
  if (prefs.state === "loading") { return <Indicator state="connecting" />; }
  if (prefs.state === "error") { return <Indicator state="error" detail={prefs.message} />; }
  return <Fixture initial={prefs.settings.mode === "impedance" ? prefs.settings.frequencyHz : undefined}
    save={frequencyHz => prefs.save(() => ({ mode: "impedance", frequencyHz }))} />;
}

const root = document.getElementById("root");
if (root) { createRoot(root).render(location.search === "?restore" ? <Restored /> : <Fixture />); }
