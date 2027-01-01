export type FileCommand = { type: "reading" } | { type: "loaded" | "failed"; value: string };
