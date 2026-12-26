/** Export exactly the displayed samples without advancing the simulation. */
export function downloadCsv(name: string, header: string, rows: (number | string)[][])
{
  const blob = new Blob([header + "\n", ...rows.map(row => row.join(",") + "\n")], { type: "text/csv;charset=utf-8" });
  const link = document.createElement("a");
  link.download = name;
  link.href = URL.createObjectURL(blob);
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 30000);
}
