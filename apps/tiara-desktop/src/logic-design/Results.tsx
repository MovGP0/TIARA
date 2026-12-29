import { names, type LogicAnalysis } from "./types";
import { SchematicPreview } from "./SchematicPreview";

export const views = ["Truth table", "Minterm / Maxterm", "Karnaugh map", "Quine–McCluskey", "Schematic"] as const;
export type View = typeof views[number];

function bits(row: number, width: number)
{
  return row.toString(2).padStart(width, "0");
}

function covers(cube: string, word: string)
{
  return [...cube].every((digit, index) => digit === "-" || digit === word[index]);
}

function term(cube: string, maxterm = false)
{
  const literals = [...cube].flatMap((digit, i) =>
    digit === "-" ? [] : [names[i] + (digit === (maxterm ? "1" : "0") ? "'" : "")]);
  return maxterm ? "(" + literals.join("+") + ")" : literals.join("") || "1";
}

function TruthTable({ result, selected }: { result: LogicAnalysis; selected?: string })
{
  const high = new Set(result.minterms);
  return <table aria-label="Truth table">
    <thead><tr><th>Row</th>{[...names.slice(0, result.variables)].map(name => <th key={name}>{name}</th>)}<th>Fout</th></tr></thead>
    <tbody>{Array.from({ length: 2 ** result.variables }, (_, i) =>
    {
      const word = bits(i, result.variables);
      return <tr key={i} data-covered={selected && covers(selected, word)}>
        <th scope="row">{i}</th>{[...word].map((bit, j) => <td key={j}>{bit}</td>)}
        <td data-high={high.has(i)}>{Number(high.has(i))}</td>
      </tr>;
    })}</tbody>
  </table>;
}

function Terms({ variables, minterms, maxterms }: LogicAnalysis)
{
  return <div className="logic-terms">
    <h3>Minterms · Fout = 1</h3>
    <p>Σm({minterms.join(", ")})</p>
    <code>{minterms.map(row => term(bits(row, variables))).join(" + ") || "0"}</code>
    <h3>Maxterms · Fout = 0</h3>
    <p>ΠM({maxterms.join(", ")})</p>
    <code>{maxterms.map(row => term(bits(row, variables), true)).join(" * ") || "1"}</code>
  </div>;
}

function gray(width: number)
{
  return Array.from({ length: 2 ** width }, (_, index) => bits(index ^ (index >> 1), width));
}

function Karnaugh({ result, selected }: { result: LogicAnalysis; selected?: string })
{
  const split = Math.floor(result.variables / 2);
  const columns = gray(result.variables - split);
  return <table className="logic-map" aria-label="Veitch–Karnaugh map">
    <thead><tr><th>{names.slice(0, split)} ＼ {names.slice(split, result.variables)}</th>
      {columns.map(col => <th key={col}>{col}</th>)}</tr></thead>
    <tbody>{gray(split).map(row => <tr key={row}><th scope="row">{row}</th>
      {columns.map(col =>
      {
        const word = row + col, i = parseInt(word, 2), high = result.minterms.includes(i);
        return <td key={col} data-high={high} data-covered={selected && covers(selected, word)}
          aria-label={`Row ${i}, Fout ${Number(high)}`}>
          <small>{i}</small>{Number(high)}
        </td>;
      })}
    </tr>)}</tbody>
  </table>;
}

function Primes({ variables, primes, cover, minterms }: LogicAnalysis)
{
  if (!primes.length) { return <p>Fout is always low. There are no prime implicants.</p>; }
  return <table className="logic-primes" aria-label="Prime implicants">
    <thead><tr><th>{names.slice(0, variables)}</th><th>Product</th><th>Minterms</th><th>Chosen</th></tr></thead>
    <tbody>{primes.map(cube => <tr key={cube}>
      <td>{cube}</td><td>{term(cube)}</td>
      <td>{minterms.filter(row => covers(cube, bits(row, variables))).join(", ")}</td>
      <td data-high={cover.includes(cube)}>{cover.includes(cube) ? "Yes" : "No"}</td>
    </tr>)}</tbody>
  </table>;
}

interface Props
{
  result: LogicAnalysis;
  view: View;
  selected?: string;
  onSelect: (cube?: string) => void;
}

export function Results({ result, view, selected, onSelect }: Props)
{
  return <div className="logic-results">
    <div key={view} className="logic-display" role="region" aria-label={view} tabIndex={0}>
      {view === "Truth table" && <TruthTable result={result} selected={selected} />}
      {view === "Minterm / Maxterm" && <Terms {...result} />}
      {view === "Karnaugh map" && <Karnaugh result={result} selected={selected} />}
      {view === "Quine–McCluskey" && <Primes {...result} />}
      {view === "Schematic" && <SchematicPreview cover={result.cover} />}
    </div>
    <div className="logic-summary" role="region" aria-label="Simplified function" tabIndex={0}>
      <h3>{result.exact ? "Minimum sum of products" : "Simplified sum of products"}</h3>
      {result.simplified.length > 120 ? <details key={result.simplified}>
        <summary>Fout · {result.cover.length} products</summary>
        <code>Fout = {result.simplified}</code>
      </details> : <code>Fout = {result.simplified}</code>}
      {!result.exact && <p>The cover is equivalent. A smaller one may exist.</p>}
      <p>High on {result.minterms.length} of {2 ** result.variables} rows</p>
      {(view === "Truth table" || view === "Karnaugh map") && result.cover.length > 0 && <>
        <h3>Highlight a product</h3>
        <div className="logic-products">{result.cover.map(cube =>
          <button type="button" key={cube} aria-pressed={cube === selected}
            onClick={() => onSelect(cube === selected ? undefined : cube)}>{term(cube)}</button>)}</div>
      </>}
      {view === "Truth table" && <p>A is the most significant bit.</p>}
      {view === "Karnaugh map" && <p>Rows and columns follow Gray code. The small numbers are truth table rows.</p>}
      {view === "Quine–McCluskey" && <p>Each row is a prime implicant. A dash means either input value. The chosen products cover all high rows.</p>}
      {view === "Schematic" && <>
        <p>In the new draft, run Digital Timing Analysis with an end time of <b>{2 ** result.variables}u</b> to see every input combination at 1 µs per row.</p>
        {(result.cover.length > 2 || result.cover.some(cube => cube.replaceAll("-", "").length > 2)) &&
          <p>The draft uses two-input gates to build larger AND and OR gates.</p>}
      </>}
    </div>
  </div>;
}
