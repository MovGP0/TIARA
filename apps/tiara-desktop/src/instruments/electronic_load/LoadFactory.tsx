import { Rsx } from "../Rsx";
import { useEffect, useState } from "react";
import { LoadField } from "../LoadField";
import { readingText } from "../controls/units";
import type { LoadTest, TestStatus } from "../loadTypes";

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
  type FactoryCommand = { type: "ModeCommand"; mode: Factory["mode"] }
    | { type: "PreferenceCommand"; key: "passTip" | "failTip" | "passSound" | "failSound"; checked: boolean };
  return <Rsx key={test.mode} view="FactoryControls" snapshot={test}
    send={(command: FactoryCommand) => command.type === "ModeCommand"
      ? choose(command.mode) : change({ ...test, [command.key]: command.checked })}
    slots={{
      working: <LoadField label={cc ? "Working current" : "Working voltage"} value={test.value} unit={cc ? "A" : "V"}
        min={0} max={max} change={value => change({ ...test, value })} />,
      minimum: <LoadField label="Window minimum" value={test.minimum} unit={unit} min={0} max={test.maximum}
        change={minimum => change({ ...test, minimum })} />,
      maximum: <LoadField label="Window maximum" value={test.maximum} unit={unit} min={test.minimum} max={cc ? 150 : 40}
        change={maximum => change({ ...test, maximum })} />
    }} />;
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
  return <Rsx view="FactoryAlert" snapshot={{ passed, message, prompt: prompt && !dismissed, muted }}
    send={() => dismiss(true)} />;
}

export function FactoryStatus({ test, status }: { test: Factory; status?: TestStatus })
{
  if (!status || !status.reason) { return null; }
  const { reason, measured } = status;
  if (reason === "interrupted") { return <Rsx view="FactoryResult" snapshot={{}} />; }
  const passed = reason === "pass";
  const unit = test.mode === "cc" ? "V" : "A";
  const message = reason === "protection" ? "Load protection tripped" :
    passed ? "Reading within limits" : reason === "below" ? "Reading below minimum" : "Reading above maximum";
  return <>
    <Rsx view="FactoryResult" snapshot={{ passed, measured: measured == null ? null : readingText(measured, unit),
      window: readingText(test.minimum, unit) + " – " + readingText(test.maximum, unit) }} />
    <FactoryAlert key={reason} passed={passed} prompt={passed ? test.passTip : test.failTip}
      sound={passed ? test.passSound : test.failSound} message={message} />
  </>;
}
