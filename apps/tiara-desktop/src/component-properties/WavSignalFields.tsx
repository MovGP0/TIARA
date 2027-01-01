import { useState } from "react";
import { convertWavSignalPath, openWavSignal } from "../bridge";
import { Rsx } from "../instruments/Rsx";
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

type FileQuery = { absolute: boolean; values: string[] };
type WaveCommand = { Choose: FileQuery } | { Convert: FileQuery } | { Change: string[] };

export function WavSignalFields({ session, values, unit, channels, onChange, setBusy, setError }: Props) {
  const [selection, setSelection] = useState(0);
  const [rollback, setRollback] = useState(0);

  async function send(command: WaveCommand) {
    setError("");
    if ("Change" in command) { onChange(command.Change); return; }
    setBusy(true);
    try {
      if ("Choose" in command) {
        const { absolute, values: next } = command.Choose;
        const file = await openWavSignal(session, absolute);
        if (!file) { return; }
        next[0] = file.path;
        next[3] = String(Number(file.absolute));
        setSelection(previous => previous + 1);
        onChange(next);
      } else {
        const { absolute, values: next } = command.Convert;
        next[0] = await convertWavSignalPath(session, next[0], absolute);
        onChange(next);
      }
    } catch (why) {
      if ("Convert" in command) { setRollback(previous => previous + 1); }
      setError(String(why));
    }
    finally { setBusy(false); }
  }

  return <Rsx view="WavSignalFields" snapshot={{ values, unit, channels, rollback }} send={send}
    slots={{ player: <WavAudioPlayer key={selection} session={session} path={values[0]} absolute={values[3] === "1"} setError={setError} /> }} />;
}
