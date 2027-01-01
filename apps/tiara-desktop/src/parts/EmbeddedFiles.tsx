import { useState } from "react";
import { Rsx } from "../instruments/Rsx";
import { partsLibrary } from "../bridge";
import type { EmbeddedFile, ResourceVerification } from "./types";

function FileRow({ id, index, file }: { id: number; index: number; file: EmbeddedFile })
{
  const [pending, setPending] = useState<"verify" | "save">();
  const [verification, setVerification] = useState<ResourceVerification>();
  const [saved, setSaved] = useState<boolean>();
  const [error, setError] = useState("");
  async function request(action: "verify" | "save")
  {
    setPending(action); setError(""); setSaved(undefined);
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
        setSaved(!!(await partsLibrary.saveResource(id, index)));
      }
    }
    catch (why) { setVerification(undefined); setError(String(why)); }
    finally { setPending(undefined); }
  }
  return <Rsx view="EmbeddedFileView" send={request} snapshot={{
    file, pending, saved, error, verification: verification && { ...verification, display: verification.bytes.toLocaleString() },
  }} />;
}

export function EmbeddedFiles({ id, files }: { id: number; files: EmbeddedFile[] })
{
  return <>
    <h4>Embedded files ({files.length})</h4>
    {files.map((file, index) =>
      <FileRow key={`${id}:${index}:${file.checksum}`} id={id} index={index} file={file} />)}
  </>;
}
