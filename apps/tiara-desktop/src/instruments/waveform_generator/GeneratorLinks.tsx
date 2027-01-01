import { useId } from "react";
import { Rsx } from "../Rsx";
import { couplingCarrier, defaultCoupling, type GeneratorLink, type GeneratorSettings } from "../generatorTypes";

export function GeneratorLinks({ settings, send, disabled }: {
  settings: GeneratorSettings; send: (control: GeneratorLink) => void; disabled: boolean;
})
{
  const region = useId();
  const { coupling = defaultCoupling, track = "off", channels } = settings;
  return <Rsx view="WaveformLinks" send={send} snapshot={{
    region, disabled, track, supported: channels.every(couplingCarrier),
    relations: [coupling.frequency, coupling.amplitude, coupling.phase],
    channels: channels.map(({ frequencyHz, amplitudeVpp, phaseDegrees }) => ({ frequencyHz, amplitudeVpp, phaseDegrees })),
  }} />;
}
