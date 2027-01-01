import { Rsx } from "../instruments/Rsx";

export function SchematicPreview({ cover }: { cover: string[] })
{
  return <Rsx view="LogicSchematicPreview" snapshot={{ cover }} />;
}
