import { Rsx } from "./Rsx";
export function VoltageInput({ ideal, megohms, disabled, change }: {
  ideal: boolean; megohms: number; disabled?: boolean; change: (ideal: boolean) => void;
})
{
  type InputCommand = { Ideal: boolean };
  return <Rsx view="VoltageInput" snapshot={{ ideal, megohms, disabled: !!disabled }}
    send={(c: InputCommand) => change(c.Ideal)} />;
}
