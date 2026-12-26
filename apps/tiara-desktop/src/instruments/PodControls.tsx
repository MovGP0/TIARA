import { useState } from "react";
import type { Pod } from "./digitalTypes";
import { NumberField } from "./PatternProgram";

const presets = [1.8, 2.5, 3.3, 4];

export function PodControls({ voltage, serial, pod, change }: {
  voltage: boolean; serial: boolean; pod: Pod; change: (pod: Pod) => void;
})
{
  const [custom, setCustom] = useState(false);
  const digital = !pod.digitalOn ? "off" : custom || !presets.includes(pod.digitalV) ? "user" : String(pod.digitalV);
  function digitalVoltage(digitalV: number)
  {
    change({ ...pod, digitalOn: true, digitalV, analogV: digitalV });
  }
  function setDigital(value: string)
  {
    setCustom(value === "user");
    if (value === "off") { change({ ...pod, digitalOn: false }); }
    else { digitalVoltage(value === "user" ? pod.digitalV : Number(value)); }
  }
  return <div className="logic-pair">
    <label>Pod bank<select disabled={!voltage || serial} value={serial ? "analog" : pod.bank}
      onChange={e => change({ ...pod, bank: e.target.value as Pod["bank"] })}>
      <option value="digital">Digital</option><option value="analog">Analog</option>
    </select></label>
    {!voltage ? <small>Voltage controls require a transient circuit. Digital events preserve X and Z.</small> : <>
      <label>Digital level<select disabled={serial} value={serial ? "off" : digital} onChange={e => setDigital(e.target.value)}>
        {presets.map(v => <option key={v} value={v}>{v.toFixed(1)} V</option>)}
        <option value="user">User</option><option value="off">Off</option>
      </select></label>
      {!serial && digital === "user" && <NumberField label="Digital high (V)" fraction min={1.4} max={4.2}
        value={pod.digitalV} change={digitalVoltage} />}
      <label><input type="checkbox" checked={pod.analogOn}
        onChange={e => change({ ...pod, analogOn: e.target.checked })} /> Analog output</label>
      {pod.analogOn && (serial ?
        <NumberField label="RS232 magnitude (V)" fraction min={2} max={4.5} value={pod.rs232V}
          change={rs232V => change({ ...pod, rs232V })} /> :
        <NumberField label="Analog high (V)" fraction min={1.4} max={4.9} value={pod.analogV}
          change={analogV => change({ ...pod, analogV, digitalV: analogV > 4.2 ? analogV * 3 / 8 : pod.digitalV })} />)}
      <small>{serial ? "RS232 uses the analog bank. Idle and 1 are negative. Start and 0 are positive." :
        "Low is 0 V. Digital edits set both levels. Above 4.2 V, digital high is 3/8 of analog high."}</small>
      <small>Ideal drive. Z releases the node. Replace X before running.</small>
    </>}
  </div>;
}
