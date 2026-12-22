const assert = require("node:assert/strict");
const { test } = require("node:test");
const { TextMemo } = require("../src/insert-text/memo.ts");

const range = (start, end = start, direction = "none") => ({ start, end, direction });

test("staged input and replacement keep separate undo records with their Unicode selections", () =>
{
  const memo = new TextMemo();
  memo.input("AΩ😀\nZ", range(6));
  memo.select(range(1, 4, "backward"));
  const captured = memo.getSnapshot();
  memo.replace(captured, "");
  assert.equal(memo.getSnapshot().body, "A\nZ");
  assert.deepEqual(memo.getSnapshot().range, range(1));
  assert.equal(memo.undo(), true);
  assert.equal(memo.getSnapshot().body, captured.body);
  assert.deepEqual(memo.getSnapshot().range, captured.range);
  assert.equal(memo.undo(), true);
  assert.equal(memo.getSnapshot().body, "");
  assert.equal(memo.redo(), true);
  assert.equal(memo.getSnapshot().body, captured.body);
  assert.equal(memo.redo(), true);
  assert.equal(memo.getSnapshot().body, "A\nZ");
  assert.equal(memo.redo(), false);
});

test("selection and mode are not text edits and View refuses input and history mutations", () =>
{
  const memo = new TextMemo();
  memo.input("draft", range(5));
  memo.select(range(0, 5, "forward"));
  const revision = memo.getSnapshot().revision;
  memo.input("draft", range(2));
  assert.equal(memo.getSnapshot().revision, revision);
  memo.changeMode("View");
  const view = memo.getSnapshot();
  assert.equal(view.canUndo, false);
  assert.equal(memo.input("lost", range(4)), false);
  assert.equal(memo.undo(), false); assert.equal(memo.redo(), false);
  assert.equal(memo.getSnapshot(), view);
  memo.select(range(0, 5, "forward"));
  assert.equal(memo.getSnapshot().body, "draft");
  memo.changeMode("Edit");
  assert.equal(memo.undo(), true); assert.equal(memo.getSnapshot().body, "");
});

test("delayed edits reject changed text, selection, mode and edit-undo return to the same text", () =>
{
  for (const change of [
    (memo) => memo.input("other", range(5)),
    (memo) => memo.select(range(1, 3)),
    (memo) => memo.changeMode("View"),
    (memo) => { memo.input("other", range(5)); memo.undo(); },
  ])
  {
    const memo = new TextMemo(); memo.input("draft", range(0, 5));
    const captured = memo.getSnapshot(); change(memo);
    const current = memo.getSnapshot();
    assert.throws(() => memo.replace(captured, ""), /changed|reopen|current/i);
    assert.equal(memo.getSnapshot(), current);
  }
});

test("new input clears redo and invalid input ranges never partially change history", () =>
{
  const memo = new TextMemo(); memo.input("one", range(3)); memo.input("two", range(3)); memo.undo();
  assert.equal(memo.getSnapshot().canRedo, true);
  const before = memo.getSnapshot();
  for (const invalid of [range(-1), range(3, 1), range(0, 99), range(0.5)])
  {
    assert.throws(() => memo.input("new", invalid), /selection/i);
    assert.equal(memo.getSnapshot(), before);
  }
  memo.input("new", range(3));
  assert.equal(memo.getSnapshot().canRedo, false);
  memo.undo(); assert.equal(memo.getSnapshot().body, "one");
});

test("memo snapshots and captured ranges are stable immutable values and subscriptions can stop", () =>
{
  const memo = new TextMemo();
  const initial = memo.getSnapshot(); const calls = [];
  assert.ok(Object.isFrozen(initial)); assert.ok(Object.isFrozen(initial.range));
  const unsubscribe = memo.subscribe(() => calls.push(memo.getSnapshot()));
  memo.select(range(0)); assert.equal(memo.getSnapshot(), initial); assert.deepEqual(calls, []);
  memo.input("a", range(1)); assert.equal(calls.length, 1); assert.equal(initial.body, "");
  unsubscribe(); memo.input("ab", range(2)); assert.equal(calls.length, 1);
});
