import { useEffect, useState } from "react";
import "./partMetadata.css";

export function PartMetadata({ rows }: { rows: [string, string][] })
{
  const [notice, setNotice] = useState("");
  const fields = rows.filter(([, value]) => value);
  useEffect(() =>
  {
    if (!notice) { return; }
    const timer = window.setTimeout(() => setNotice(""), 3000);
    return () => window.clearTimeout(timer);
  }, [notice]);
  async function copy()
  {
    try
    {
      await navigator.clipboard.writeText(fields.map(row => row.join("\t")).join("\n"));
      setNotice("Copied");
    }
    catch { setNotice("Clipboard unavailable. Select the values to copy them."); }
  }
  return <div className="part-metadata">
    <div><button type="button" onClick={() => void copy()}>Copy metadata</button>
      {notice && <span role="status">{notice}</span>}</div>
    <table aria-label="Component metadata"><tbody>
      {fields.map(([name, value], index) => <tr key={index}><th scope="row">{name}</th><td>{value}</td></tr>)}
    </tbody></table>
  </div>;
}
