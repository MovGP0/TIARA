// The repository snapshot is deliberately partial. A local Dolt store can
// lack other contributors' issues, or have a stale status for them.
import { execFileSync } from 'node:child_process';
import { readFileSync, renameSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { resolve } from 'node:path';

function records(text) {
  const rows = new Map();
  for (const line of text.replace(/^\uFEFF/, '').split(/\r?\n/)) {
    if (!line.trim()) continue;
    const { id, status } = JSON.parse(line);
    if (!id || !status || rows.has(id)) throw new Error(`Invalid or duplicate issue: ${id}`);
    rows.set(id, status === 'closed' ? null : line);
  }
  return rows;
}

// Keep the original JSON for retained rows, including links to completed work.
export function snapshot(current, fresh = '', ids = []) {
  const rows = records(current);
  const updates = records(fresh);
  for (const id of ids) {
    if (!updates.has(id)) throw new Error(`Missing issue in bd export: ${id}`);
    rows.set(id, updates.get(id));
  }
  const lines = [...rows.values()].filter(Boolean);
  return lines.length ? lines.join('\n') + '\n' : '';
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const file = fileURLToPath(new URL('issues.jsonl', import.meta.url));
  const ids = process.argv.slice(2);
  const current = readFileSync(file, 'utf8');
  const fresh = ids.length ? execFileSync('bd', ['export'], {
    env: { ...process.env, BD_EXPORT_AUTO: 'false' },
    encoding: 'utf8',
    maxBuffer: 256 * 1024 * 1024,
    stdio: ['ignore', 'pipe', 'inherit'],
  }) : '';
  const next = snapshot(current, fresh, ids);
  if (next !== current) {
    const temp = `${file}.${process.pid}.tmp`;
    writeFileSync(temp, next, { flag: 'wx' });
    renameSync(temp, file);
  }
}
