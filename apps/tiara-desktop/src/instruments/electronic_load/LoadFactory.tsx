import { useEffect, useState } from "react";

// Only browser audio is owned here. Dioxus mounts one slot per result.
export function FactorySound({ frequency }: { frequency: number }) {
  const [muted, mute] = useState(false);
  useEffect(() =>
  {
    let context: AudioContext | undefined;
    try
    {
      const audio = new AudioContext();
      context = audio;
      if (audio.state === "suspended") { void audio.resume().catch(() => mute(true)); }
      const beep = audio.createOscillator();
      const gain = audio.createGain();
      const now = audio.currentTime;
      beep.frequency.value = frequency;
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
  }, [frequency]);
  return muted ? <small>Factory sound unavailable</small> : null;
}
