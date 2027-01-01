import { Rsx } from "../instruments/Rsx";
import { ModelUnits, type ModelControls } from "./ModelUnits";
import { drawing, primitive, titles } from "./footprintItems";
import { append, parse, put, splice, type Path } from "./footprintRecord";
import type { FootprintRecord } from "./types";

type Props = { item: FootprintRecord; change: (text: string) => void; board: boolean; model?: ModelControls };
type RecordEdit =
  | { type: "Put"; path: Path; text: string }
  | { type: "Append"; path: Path; text: string }
  | { type: "Splice"; start: number; end: number; text: string };
type FootprintCommand = { edits: RecordEdit[] };

const primitives = Object.keys(drawing).map(kind => ({ kind, title: titles["fp_" + kind], text: primitive(kind) }));

export function FootprintFields({ item, board, change, model }: Props)
{
  const { text, tag } = item;
  function send({ edits }: FootprintCommand)
  {
    // Reuse the token-preserving record codec. Spans are JavaScript string offsets.
    let source = text;
    for (const edit of edits) {
      switch (edit.type) {
        case "Put": source = put(source, edit.path, edit.text); break;
        case "Append": source = append(source, edit.path, edit.text); break;
        case "Splice": source = splice(source, edit.start, edit.end, edit.text); break;
      }
    }
    change(source);
  }
  return <Rsx key={item.index} view="FootprintFieldsView" snapshot={{
    tag, title: titles[tag], root: parse(text), board, model: !!model, primitives,
  }} send={send} slots={{ model: model && <ModelUnits controls={model} text={text} change={change} /> }} />;
}
