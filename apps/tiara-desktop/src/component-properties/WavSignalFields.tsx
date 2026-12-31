import { useState } from "react";
import { convertWavSignalPath, openWavSignal } from "../bridge";
import { WavAudioPlayer } from "./WavAudioPlayer";

interface Props {
  session: string;
  values: string[];
  unit: "V" | "A";
  channels?: number;
  onChange: (values: string[]) => void;
  setBusy: (busy: boolean) => void;
  setError: (message: string) => void;
}

export function WavSignalFields({ session, values, unit, channels, onChange, setBusy, setError }: Props)
{
  const [path, level, channel, absolute, repeat, embed] = values;
  const stored = path === "<embedded>";
  const [selection, setSelection] = useState(0);

  function change(index: number, value: string)
  {
    setError("");
    onChange(values.map((field, at) => at === index ? value : field));
  }

  async function load()
  {
    setBusy(true);
    setError("");
    try
    {
      const file = await openWavSignal(session, absolute === "1");
      if (file)
      {
        setSelection((previous) => previous + 1);
        onChange([file.path, level, "0", Number(file.absolute).toString(), repeat, embed]);
      }
    }
    catch (why) { setError(String(why)); }
    finally { setBusy(false); }
  }

  // FUN_01127b00 acts on user edits only. An empty field sets the next
  // picker's preference. Embedded bytes have no file path to convert.
  async function changePathType(checked: boolean)
  {
    if (stored || checked === (absolute === "1")) { return; }
    if (!path) { change(3, checked ? "1" : "0"); return; }
    setBusy(true);
    setError("");
    try
    {
      const next = await convertWavSignalPath(session, path, checked);
      onChange([next, level, channel, checked ? "1" : "0", repeat, embed]);
    }
    catch (why) { setError(String(why)); }
    finally { setBusy(false); }
  }

  return <div className="wav-fields">
    <div className="pwl-file-actions" role="group" aria-label="WAV file">
      <button type="button" onClick={() => { void load(); }}>Choose WAV…</button>
      <span>{stored ? "Embedded WAV" : path}</span>
    </div>
    <WavAudioPlayer key={selection} session={session} path={path} absolute={absolute === "1"} setError={setError} />
    <div className="signal-fields">
      <label>Maximum level [{unit}]<input value={level} onChange={(event) => change(1, event.target.value)} /></label>
      <label>Channel
        <select value={channel} onChange={(event) => change(2, event.target.value)}>
          <option value="0">Mono</option>
          <option value="1" disabled={channels === 1}>Left</option>
          <option value="2" disabled={channels === 1}>Right</option>
        </select>
      </label>
    </div>
    <label className="pwl-repeat">
      <input type="checkbox" checked={absolute === "1"} disabled={stored}
        onChange={(event) => { void changePathType(event.target.checked); }} />
      Use absolute path
    </label>
    <label className="pwl-repeat">
      <input type="checkbox" checked={embed === "1"} disabled={stored}
        onChange={(event) => change(5, event.target.checked ? "1" : "0")} />
      Embed WAV in circuit
    </label>
    <label className="pwl-repeat">
      <input type="checkbox" checked={repeat === "1"}
        onChange={(event) => change(4, event.target.checked ? "1" : "0")} />
      Repeat waveform
    </label>
  </div>;
}
