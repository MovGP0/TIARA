import { SimulationDialog } from "./AcNodalDialog";

export function AcTimeDialog(props: {
  busy: boolean; onCancel: () => void; onSubmit: (cycles: number) => Promise<string | null>;
})
{
  return <SimulationDialog view="AcTimeDialog" title="AC Time Function" snapshot={{}} {...props} />;
}
