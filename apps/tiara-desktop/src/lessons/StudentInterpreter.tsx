import { useId } from "react";
import { Rsx } from "../instruments/Rsx";
import type { Send } from "./Lessons";
import type { Answer } from "./types";
import "./student-interpreter.css";

interface Props
{
  kind: "dc" | "ac";
  source: string;
  change: (source: string) => void;
  send: Send;
  changeAnswer: (next?: Answer) => void;
}

export function StudentInterpreter({ kind, source, change, send, changeAnswer }: Props)
{
  type ProgramCommand = { type: "EditCommand" | "RunCommand"; source: string };
  return <Rsx<ProgramCommand> view="StudentInterpreter" snapshot={{ id: useId(), kind, source }}
    send={command => {
      if (command.type === "EditCommand") { change(command.source); return; }
      send({ type: "interpret", source: command.source }, ({ interpreted }) => {
        // Submit and Submit2 are already graded by the interpreter.
        if (interpreted) { changeAnswer(interpreted.submit ? undefined : interpreted.answer); }
      });
    }} />;
}
