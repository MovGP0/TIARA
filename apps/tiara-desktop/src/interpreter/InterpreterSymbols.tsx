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
  function group(title: string, rows: InterpreterSymbol[])
  {
    if (!rows.length) { return null; }
    return <section aria-label={title}>
      <h4>{title}</h4>
      {rows.map(symbol =>
      {
        const label = symbolText(symbol);
        return <button key={label} type="button" aria-label={"Insert " + label}
          aria-description={[symbol.origin, symbol.value, symbol.error].filter(item => item != null).join(" · ")}
          disabled={disabled || !!symbol.error} onClick={() => onInsert(symbol)}>
          <code>{label}</code>
          {symbol.value != null && <span>{symbol.value}</span>}
          <small>{symbol.origin}</small>
          {symbol.error && <small className="symbol-error">{symbol.error}</small>}
        </button>;
      })}
    </section>;
  }
  return <div className="interpreter-symbols">
    {group("Circuit variables", symbols.filter(symbol => !symbol.error && !symbol.parameter))}
    {group("External Functions", symbols.filter(symbol => !symbol.error && !!symbol.parameter))}
    {group("Unavailable", symbols.filter(symbol => !!symbol.error))}
    {!symbols.length && <p>No symbols in the active circuit. Label a component or run an analysis to add symbols.</p>}
  </div>;
}
