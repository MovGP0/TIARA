export const paths = {
  locked: "M5 10h14v11H5z M8 10V7a4 4 0 0 1 8 0v3 M12 14v3",
  unlocked: "M5 10h14v11H5z M8 10V7a4 4 0 0 1 8 0 M12 14v3",
  circuit: "M3 5h18v14H3z M7 9h4v6H7z M15 9h2m-2 3h2m-2 3h2",
  pcb: "M3 4h18v16H3z M3 15h4l4-4V4 M9 20v-3l4-4h3 M18 13a1.5 1.5 0 1 1-3 0 1.5 1.5 0 0 1 3 0 M7 8v1 M16 8h1",
  library: "M4 4h4v16H4z M10 4h4v16h-4z M16 5l4-1 3 15-4 1z",
  templates: "M3 3h7v6H3z M14 15h7v6h-7z M10 6h7v9 M7 9v9h7 M5 18h4",
  groups: "M3 3h7v5H3z M13 10h8v4h-8z M13 17h8v4h-8z M6 8v11h7 M6 12h7",
  properties: "M4 6h16M4 12h16M4 18h16 M8 3v6m8 0v6m-6 0v6",
  results: "M4 4v16h16M7 15l4-6 4 4 5-9",
  pointer: "M5 3l14 10-7 1-3 7z",
  pan: "M8 12V5a1.5 1.5 0 013 0v6-8a1.5 1.5 0 013 0v8-6a1.5 1.5 0 013 0v7-3a1.5 1.5 0 013 0v7l-4 5h-6l-6-7a1.5 1.5 0 012-2z",
  wire: "M4 5h7v14h9 M2 3h4v4H2z M18 17h4v4h-4z",
  netLabel: "M2 12l6-7h14v14H8z M11 9v6m0-6 6 6V9",
  junction: "M3 12h18 M12 3v18 M14 12a2 2 0 1 1-4 0 2 2 0 1 1 4 0",
  undo: "M9 5L3 10l6 5 M4 10h10a6 6 0 016 6",
  redo: "M15 5l6 5-6 5 M20 10H10a6 6 0 00-6 6",
  rotate: "M5 8a8 8 0 111 10 M5 3v6h6",
  save: "M4 3h13l4 4v14H3V3z M7 3v6h10V3 M7 14h10v7H7z",
  open: "M3 7V4h6l3 3h9v13H3z M3 10h18",
  run: "M7 3l14 9-14 9z",
  stop: "M5 5h14v14H5z",
  sun: "M12 1v3m0 16v3M1 12h3m16 0h3M4 4l2 2m12 12l2 2M4 20l2-2M18 6l2-2 M16 12a4 4 0 11-8 0 4 4 0 018 0",
  search: "M16 10a6 6 0 11-12 0 6 6 0 0112 0m-2 4l6 6",
  chevron: "M8 5l7 7-7 7",
  close: "M6 6l12 12M6 18L18 6",
  copy: "M8 8h12v13H8z M16 8V3H3v13h5",
  paste: "M8 5H5v16h14V5h-3 M8 3h8v4H8z M8 11h8 M8 15h8",
  compile: "M7 5H3v14h4 M17 5h4v14h-4 M8 12l3 3 5-6",
} as const;
export type IconName = keyof typeof paths;
export function Icon({ name }: { name: IconName })
{
  return <svg className="icon" viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" strokeWidth="1.65" strokeLinecap="round" strokeLinejoin="round"><path d={paths[name] ?? paths.circuit} /></svg>;
}
