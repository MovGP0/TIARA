import { Rsx } from "../instruments/Rsx";
import type { InterpreterSymbol } from "../bridge";
import "./interpreter.css";

interface Props
{
  symbols: readonly InterpreterSymbol[];
  onInsert: (symbol: InterpreterSymbol) => void;
  disabled?: boolean;
}

export function symbolText({ name, parameter }: InterpreterSymbol): string
{
  return parameter ? `${name}(${parameter})` : name;
}

export function InterpreterSymbols({ symbols, onInsert, disabled }: Props)
{
  return <Rsx view="InterpreterSymbols" snapshot={{ symbols, disabled }}
    send={(command: { type: "InsertCommand"; index: number }) => onInsert(symbols[command.index])} />;
}
