import assert from 'node:assert/strict';
import test from 'node:test';
import { snapshot } from './export-active.mjs';

const active = '{"id":"A","status":"open","dependencies":[{"depends_on_id":"C","type":"blocks"}],"labels":["Ω"]}';
const closed = '{"id":"C","status":"closed"}';
const blocked = '{"id":"B","status":"blocked"}';
const started = '{"id":"D","status":"in_progress"}';

test('pruning preserves every non-closed row and its links', () => {
  const text = [active, closed, blocked, started].join('\r\n');
  const result = snapshot(text);
  assert.equal(result, [active, blocked, started, ''].join('\n'));
  assert.equal(snapshot(result), result);
  assert.equal(snapshot(closed), '');
});

test('scoped refresh preserves Git-only rows and ignores unrelated local changes', () => {
  const fresh = [active.replace('"open"', '"closed"'), blocked, started,
    closed.replace('"closed"', '"open"')].join('\n');
  assert.equal(snapshot([active, blocked, closed].join('\n'), fresh, ['D']),
    [active, blocked, started, ''].join('\n'));
  assert.equal(snapshot([active, blocked].join('\n'), fresh, ['A']), blocked + '\n');
  assert.equal(snapshot('', fresh, ['C']), closed.replace('"closed"', '"open"') + '\n');
});

test('rejects missing updates, invalid data and duplicate IDs', () => {
  assert.throws(() => snapshot(active, blocked, ['A']), /Missing issue/);
  assert.throws(() => snapshot('{}'), /Invalid/);
  assert.throws(() => snapshot(active + '\n' + active), /duplicate/);
});
