import { useEffect, useState } from "react";
import { LoadField } from "./LoadField";
import { readingText } from "./controls/units";
import type { LoadTest, TestStatus } from "./loadTypes";

type Factory = Extract<LoadTest, { kind: "factory" }>;

export function factoryDefaults(): Factory
{
  return { kind: "factory", mode: "cc", value: 1, minimum: 4.75, maximum: 5.25,
    passTip: true, failTip: true, passSound: false, failSound: false };
}

export function FactoryControls({ test, max, change }: {
  test: Factory; max: number; change: (next: Factory) => void;
})
{
  const cc = test.mode === "cc";
  const unit = cc ? "V" : "A";
  function choose(mode: Factory["mode"])
  {
    const defaults = mode === "cc" ? factoryDefaults() : { value: 4, minimum: 0.9, maximum: 1.1 };
    const { value, minimum, maximum } = defaults;
    change({ ...test, mode, value, minimum, maximum });
  }
  function preference(key: "passTip" | "failTip" | "passSound" | "failSound", label: string)
  {
    return <label className="load-check">
      <input type="checkbox" checked={test[key]} onChange={event => change({ ...test, [key]: event.target.checked })} />
      {label}
    </label>;
  }
  return <>
    <div className="load-grid" key={test.mode}>
      <label>Factory mode<select value={test.mode} onChange={event => choose(event.target.value as Factory["mode"])}>
        <option value="cc">CC · Check voltage</option>
        <option value="cv">CV · Check current</option>
      </select></label>
      <LoadField label={cc ? "Working current" : "Working voltage"} value={test.value} unit={cc ? "A" : "V"}
        min={0} max={max} change={value => change({ ...test, value })} />
      <LoadField label="Window minimum" value={test.minimum} unit={unit} min={0} max={test.maximum}
        change={minimum => change({ ...test, minimum })} />
      <LoadField label="Window maximum" value={test.maximum} unit={unit} min={test.minimum} max={cc ? 150 : 40}
        change={maximum => change({ ...test, maximum })} />
    </div>
    <div className="load-grid">
      {preference("passTip", "Pass prompt")}{preference("failTip", "Fail prompt")}
      {preference("passSound", "Pass sound")}{preference("failSound", "Fail sound")}
    </div>
    <small>Each settled {cc ? "voltage" : "current"} is checked against both limits. The input stays on until stopped or protected.</small>
  </>;
}

// A short instrument beep per change of result, independent of the prompt.
function FactoryAlert({ passed, sound, prompt, message }: {
  passed: boolean; sound: boolean; prompt: boolean; message: string;
})
{
  const [dismissed, dismiss] = useState(false);
  const [muted, mute] = useState(false);
  useEffect(() =>
  {
    if (!sound) { return; }
    let context: AudioContext | undefined;
    try
    {
      const audio = new AudioContext();
      context = audio;
      if (audio.state === "suspended") { void audio.resume().catch(() => mute(true)); }
      const beep = audio.createOscillator();
      const gain = audio.createGain();
      const now = audio.currentTime;
      beep.frequency.value = passed ? 880 : 220;
      gain.gain.setValueAtTime(0, now);
      gain.gain.linearRampToValueAtTime(0.08, now + 0.005);
      gain.gain.linearRampToValueAtTime(0, now + 0.12);
      beep.connect(gain).connect(audio.destination);
      beep.onended = () => { if (audio.state !== "closed") { void audio.close(); } };
      beep.start(now);
      beep.stop(now + 0.13);
    }
    catch { mute(true); }
    return () => { if (context && context.state !== "closed") { void context.close(); } };
  }, [sound, passed]);
  return <>
    {prompt && !dismissed && <div role={passed ? "status" : "alert"} className="load-status" data-failure={!passed}>
      <b>{message}</b>
      <button type="button" onClick={() => dismiss(true)}>Dismiss</button>
    </div>}
    {muted && <small>Factory sound unavailable</small>}
  </>;
}

export function FactoryStatus({ test, status }: { test: Factory; status?: TestStatus })
{
  if (!status || !status.reason) { return null; }
  const { reason, measured } = status;
  if (reason === "interrupted") { return <div className="load-status">Factory test stopped</div>; }
  const passed = reason === "pass";
  const unit = test.mode === "cc" ? "V" : "A";
  const message = reason === "protection" ? "Load protection tripped" :
    passed ? "Reading within limits" : reason === "below" ? "Reading below minimum" : "Reading above maximum";
  return <>
    <div className="load-status" data-failure={!passed}>
      <b>{passed ? "PASS" : "FAIL"}</b>
      {measured != null && <span>{readingText(measured, unit)}</span>}
      <span>{readingText(test.minimum, unit)} – {readingText(test.maximum, unit)}</span>
    </div>
    <FactoryAlert key={reason} passed={passed} prompt={passed ? test.passTip : test.failTip}
      sound={passed ? test.passSound : test.failSound} message={message} />
  </>;
}
