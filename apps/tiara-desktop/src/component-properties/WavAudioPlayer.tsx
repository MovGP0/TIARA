import { Rsx } from "../instruments/Rsx";
import { useCallback, useRef, useState } from "react";
import { readWavSignalAudio } from "../bridge";

type AudioCommand = "Play" | "Pause" | "Stop";

interface Props {
  session: string;
  path: string;
  absolute: boolean;
  setError: (message: string) => void;
}

export function WavAudioPlayer({ session, path, absolute, setError }: Props)
{
  const player = useRef<HTMLAudioElement | null>(null);
  const request = useRef(0);
  const objectUrl = useRef<string | null>(null);
  const [status, setStatus] = useState<"idle" | "loading" | "playing" | "paused">("idle");

  // The slot mounts asynchronously, so release the actual audio element on detach.
  const attach = useCallback((audio: HTMLAudioElement | null) => {
    if (!audio) {
      request.current += 1;
      releaseAudio(player.current, objectUrl.current);
      objectUrl.current = null;
    }
    player.current = audio;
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

  function send(command: AudioCommand) {
    if (command === "Stop") { stop(); }
    else if (command === "Play") { void play(); }
    else { player.current?.pause(); setStatus("paused"); }
  }

  return <Rsx view="WavAudioPlayer" snapshot={{ path, status }} send={send} slots={{
    audio: <audio ref={attach} preload="none" onEnded={stop} onError={() => {
      if (objectUrl.current && player.current?.error) {
        stop();
        setError("The WAV file could not be played.");
      }
    }} />,
  }} />;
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
