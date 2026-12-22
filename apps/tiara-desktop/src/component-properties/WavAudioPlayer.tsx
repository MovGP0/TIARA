import { useEffect, useRef, useState } from "react";
import { readWavSignalAudio } from "../bridge";

interface Props {
  session: string;
  path: string;
  absolute: boolean;
  setError: (message: string) => void;
}

export function WavAudioPlayer({ session, path, absolute, setError }: Props)
{
  const player = useRef<HTMLAudioElement>(null);
  const request = useRef(0);
  const objectUrl = useRef<string | null>(null);
  const [status, setStatus] = useState<"idle" | "loading" | "playing" | "paused">("idle");

  useEffect(() =>
  {
    const audio = player.current;
    return () =>
    {
      request.current += 1;
      releaseAudio(audio, objectUrl.current);
      objectUrl.current = null;
    };
  }, []);

  function stop()
  {
    request.current += 1;
    const url = objectUrl.current;
    objectUrl.current = null;
    releaseAudio(player.current, url);
    setStatus("idle");
  }

  async function play()
  {
    const audio = player.current;
    if (!audio || !path) { return; }
    const pending = ++request.current;
    setError("");
    setStatus("loading");
    try
    {
      if (!objectUrl.current)
      {
        const bytes = await readWavSignalAudio(session, path, absolute);
        if (request.current !== pending) { return; }
        objectUrl.current = URL.createObjectURL(new Blob([bytes], { type: "audio/wav" }));
        audio.src = objectUrl.current;
      }
      await audio.play();
      if (request.current === pending) { setStatus("playing"); }
    }
    catch (why)
    {
      if (request.current === pending)
      {
        stop();
        setError(`Cannot play WAV audio. ${String(why)}`);
      }
    }
  }

  function pause()
  {
    player.current?.pause();
    setStatus("paused");
  }

  return <div className="pwl-file-actions" role="group" aria-label="WAV playback">
    <audio ref={player} preload="none" onEnded={stop} onError={() =>
    {
      if (objectUrl.current && player.current?.error)
      {
        stop();
        setError("The WAV file could not be played.");
      }
    }} />
    <button type="button" disabled={!path || status === "loading" || status === "playing"} onClick={() => { void play(); }}>Play</button>
    <button type="button" disabled={status !== "playing"} onClick={pause}>Pause</button>
    <button type="button" disabled={status === "idle"} onClick={stop}>Stop</button>
  </div>;
}

function releaseAudio(audio: HTMLAudioElement | null, url: string | null)
{
  if (!url) { return; }
  if (audio)
  {
    audio.pause();
    audio.removeAttribute("src");
    audio.load();
  }
  URL.revokeObjectURL(url);
}
