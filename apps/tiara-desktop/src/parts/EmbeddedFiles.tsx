import { useState } from "react";
import { partsLibrary } from "../bridge";
import type { EmbeddedFile, ResourceVerification } from "./types";

function canSave({ name, kind }: EmbeddedFile)
{
  if (name.lastIndexOf(".") < 1) { return false; }
  switch (kind)
  {
    case "font": return /\.(ttf|otf)$/i.test(name);
    case "datasheet": return /\.pdf$/i.test(name);
    case "model": return /\.(wrl|vrml|step|stp|x3d|stl|skp)$/i.test(name);
    default: return false;
  }
}

function FileRow({ id, index, file }: { id: number; index: number; file: EmbeddedFile })
{
  const [pending, setPending] = useState<"verify" | "save">();
  const [verification, setVerification] = useState<ResourceVerification>();
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");
  async function request(action: "verify" | "save")
  {
    setPending(action); setError(""); setMessage("");
    try
    {
      if (action === "verify")
      {
        setVerification(undefined);
        const result = await partsLibrary.verifyResource(id, index);
        if (!Number.isSafeInteger(result.bytes) || result.bytes < 0 || typeof result.legacy !== "boolean")
        {
          throw new Error("Invalid embedded file verification result.");
        }
        setVerification(result);
      }
      else
      {
        const saved = await partsLibrary.saveResource(id, index);
        setMessage(saved ? "Copy saved." : "Save cancelled.");
      }
    }
    catch (why) { setVerification(undefined); setError(String(why)); }
    finally { setPending(undefined); }
  }
  return <div className="embedded-file" role="group" aria-label={file.name}>
    <div><strong><bdi>{file.name}</bdi></strong> · {file.kind}</div>
    <div className="parts-actions">
      <button type="button" disabled={!!pending} onClick={() => void request("verify")}>Verify</button>
      {canSave(file) && <button type="button" disabled={!!pending} onClick={() => void request("save")}>Save copy…</button>}
    </div>
    <small>Checksum <code>{file.checksum || "Unavailable"}</code></small>
    {error ? <small role="alert">{error}</small> : (verification || pending || message) && <small role="status">
      {verification && <span className={verification.legacy ? "legacy-check" : undefined}>
        {verification.legacy ? "Legacy KiCad checksum matched · limited integrity check" : "Verified"}
        {" · "}{verification.bytes.toLocaleString()} {verification.bytes === 1 ? "byte" : "bytes"}
      </span>}
      {verification && (pending || message) && " · "}
      {pending === "verify" ? "Verifying…" : pending === "save" ? "Saving…" : message}
    </small>}
  </div>;
}

export function EmbeddedFiles({ id, files }: { id: number; files: EmbeddedFile[] })
{
  return <>
    <h4>Embedded files ({files.length})</h4>
    {files.map((file, index) =>
      <FileRow key={`${id}:${index}:${file.checksum}`} id={id} index={index} file={file} />)}
  </>;
}
