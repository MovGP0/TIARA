const assert = require("node:assert/strict");
const { test } = require("node:test");
const { sourceSelection, textareaSelection, textareaText, historyInput, historyShortcut, cutInput, cutShortcut, copyShortcut, pasteInput, pasteKeyAction, deleteShortcut, selectAllShortcut, findShortcut, searchAgainShortcut, replaceShortcut, helpShortcut, closeShortcut } = require("../src/netlist-editor/selection.ts");

test("netlist selections convert UTF-16 positions into UTF-8 bytes across Unicode scalars", () =>
{
  const source = "AΩ😀e\u0301Z";
  assert.deepEqual(sourceSelection(source, { start: 2, end: 4 }), { start: 3, end: 7 });
  assert.deepEqual(textareaSelection(source, { start: 3, end: 7 }), { start: 2, end: 4 });
  assert.deepEqual(sourceSelection(source, { start: 4, end: 6 }), { start: 7, end: 10 });
  assert.deepEqual(textareaSelection(source, { start: 7, end: 10 }), { start: 4, end: 6 });
});

test("netlist selection mapping accounts for textarea CRLF and CR normalization", () =>
{
  const source = "A\r\nΩ😀\rZ";
  assert.deepEqual(sourceSelection(source, { start: 2, end: 5 }), { start: 3, end: 9 });
  assert.deepEqual(textareaSelection(source, { start: 3, end: 9 }), { start: 2, end: 5 });
  assert.deepEqual(sourceSelection(source, { start: 5, end: 7 }), { start: 9, end: 11 });
  assert.deepEqual(textareaSelection(source, { start: 9, end: 11 }), { start: 5, end: 7 });
});

test("netlist selection mapping clamps invalid positions without splitting a surrogate or UTF-8 sequence", () =>
{
  assert.deepEqual(sourceSelection("Ω😀", { start: 2, end: 100 }), { start: 2, end: 6 });
  assert.deepEqual(textareaSelection("Ω😀", { start: 1, end: 5 }), { start: 0, end: 1 });
  assert.deepEqual(textareaSelection("Ω😀", { start: 100, end: -5 }), { start: 3, end: 3 });
  assert.deepEqual(sourceSelection("", { start: 1, end: 1 }), { start: 0, end: 0 });
  assert.deepEqual(sourceSelection("Ω😀", { start: NaN, end: 3.9 }), { start: 0, end: 6 });
});

test("every valid boundary round trips for a multiline Unicode source with mixed line endings", () =>
{
  const source = "x\r\nΩ\r😀\ny";
  const boundaries = [[0, 0], [1, 1], [3, 2], [5, 3], [6, 4], [10, 6], [11, 7], [12, 8]];
  for (const [startByte, startDom] of boundaries)
  {
    for (const [endByte, endDom] of boundaries.filter(([bytes]) => bytes >= startByte))
    {
      const bytes = { start: startByte, end: endByte }; const dom = { start: startDom, end: endDom };
      assert.deepEqual(sourceSelection(source, dom), bytes);
      assert.deepEqual(textareaSelection(source, bytes), dom);
    }
  }
});

test("native input history uses shared Undo and blocks independent Redo without changing ordinary text input", () =>
{
  assert.equal(historyInput("historyUndo"), "undo");
  assert.equal(historyInput("historyRedo"), "blocked");
  for (const type of ["insertText", "insertFromPaste", "deleteContentBackward", "insertCompositionText", ""])
  {
    assert.equal(historyInput(type), null);
  }
});

test("history keys route Ctrl or Meta Z to shared Undo and suppress unsupported Redo", () =>
{
  const key = { key: "z", ctrlKey: true, metaKey: false, shiftKey: false, altKey: false };
  assert.equal(historyShortcut(key), "undo");
  assert.equal(historyShortcut({ ...key, key: "Z", ctrlKey: false, metaKey: true }), "undo");
  assert.equal(historyShortcut({ ...key, shiftKey: true }), "blocked");
  assert.equal(historyShortcut({ ...key, key: "y" }), "blocked");
  assert.equal(historyShortcut({ ...key, ctrlKey: false }), null);
  assert.equal(historyShortcut({ ...key, altKey: true }), null);
  assert.equal(historyShortcut({ ...key, key: "s" }), null);
});

test("Cut keys use Ctrl or Meta X without consuming ordinary typing or unrelated modifier combinations", () =>
{
  const key = { key: "x", ctrlKey: true, metaKey: false, altKey: false, shiftKey: false };
  assert.equal(cutShortcut(key), true);
  assert.equal(cutShortcut({ ...key, key: "X", ctrlKey: false, metaKey: true }), true);
  assert.equal(cutShortcut({ ...key, ctrlKey: false }), false);
  assert.equal(cutShortcut({ ...key, altKey: true }), false);
  assert.equal(cutShortcut({ ...key, shiftKey: true }), false);
  assert.equal(cutShortcut({ ...key, key: "c" }), false);
});

test("native Cut deletion is intercepted without consuming ordinary deletion or composition", () =>
{
  assert.equal(cutInput("deleteByCut"), true);
  for (const inputType of ["deleteContentBackward", "deleteContentForward", "insertText", "insertCompositionText", "historyUndo", ""])
  {
    assert.equal(cutInput(inputType), false);
  }
});

test("the controlled textarea value uses normalized line endings while byte ranges stay bound to the original source", () =>
{
  const source = "A\r\nΩ😀\rZ";
  const value = textareaText(source);
  assert.equal(value, "A\nΩ😀\nZ");
  assert.equal(textareaText(value), value);
  const selected = sourceSelection(source, { start: 2, end: 5 });
  assert.deepEqual(selected, { start: 3, end: 9 });
  assert.equal(new TextDecoder().decode(new TextEncoder().encode(source).slice(selected.start, selected.end)), "Ω😀");
  assert.equal(value.slice(2, 5), "Ω😀");
  assert.equal(textareaText("R1  1 0 1k\n.END\n"), "R1  1 0 1k\n.END\n");
});

test("Copy keys use Ctrl or Meta C and preserve unrelated typing and modifier combinations", () =>
{
  const key = { key: "c", ctrlKey: true, metaKey: false, altKey: false, shiftKey: false };
  assert.equal(copyShortcut(key), true);
  assert.equal(copyShortcut({ ...key, key: "C", ctrlKey: false, metaKey: true }), true);
  assert.equal(copyShortcut({ ...key, ctrlKey: false }), false);
  assert.equal(copyShortcut({ ...key, altKey: true }), false);
  assert.equal(copyShortcut({ ...key, shiftKey: true }), false);
  assert.equal(copyShortcut({ ...key, key: "x" }), false);
});

test("Paste keys route to the netlist or retain native paste for another editable control", () =>
{
  const key = { key: "v", ctrlKey: true, metaKey: false, altKey: false, shiftKey: false };
  assert.equal(pasteKeyAction(key, "source"), "paste");
  assert.equal(pasteKeyAction(key, "menu"), "paste");
  assert.equal(pasteKeyAction(key, "otherEditable"), "forward");
  assert.equal(pasteKeyAction({ ...key, ctrlKey: false, metaKey: true }, "source"), "paste");
  assert.equal(pasteKeyAction({ ...key, ctrlKey: false }, "source"), null);
  assert.equal(pasteKeyAction({ ...key, altKey: true }, "source"), null);
  assert.equal(pasteKeyAction({ ...key, shiftKey: true }, "otherEditable"), null);
  assert.equal(pasteKeyAction({ ...key, key: "c" }, "source"), null);
});

test("native Paste insertion is intercepted without consuming typed, composed or history input", () =>
{
  assert.equal(pasteInput("insertFromPaste"), true);
  assert.equal(pasteInput("insertFromPasteAsQuotation"), true);
  for (const inputType of ["insertText", "insertCompositionText", "deleteContentBackward", "historyUndo", ""])
  {
    assert.equal(pasteInput(inputType), false);
  }
});

test("Delete uses selected source without consuming caret deletion, composition or other editable controls", () =>
{
  const key = { key: "Delete", ctrlKey: false, metaKey: false, altKey: false, shiftKey: false };
  assert.equal(deleteShortcut(key, "source", true), true);
  assert.equal(deleteShortcut({ ...key, ctrlKey: true }, "source", true), true);
  assert.equal(deleteShortcut({ ...key, metaKey: true }, "menu", true), true);
  assert.equal(deleteShortcut({ ...key, ctrlKey: true }, "menu", true), true);
  assert.equal(deleteShortcut(key, "menu", true), false);
  for (const focus of ["source", "otherEditable", "menu"])
  {
    assert.equal(deleteShortcut({ ...key, ctrlKey: true }, focus, false), false);
    assert.equal(deleteShortcut({ ...key, shiftKey: true }, focus, true), false);
    assert.equal(deleteShortcut({ ...key, altKey: true }, focus, true), false);
    assert.equal(deleteShortcut({ ...key, isComposing: true }, focus, true), false);
    assert.equal(deleteShortcut({ ...key, key: "Backspace" }, focus, true), false);
  }
  assert.equal(deleteShortcut(key, "otherEditable", true), false);
  assert.equal(deleteShortcut({ ...key, ctrlKey: true }, "otherEditable", true), false);
});

test("Select All routes Ctrl or Meta A for source and menu while other fields retain native selection", () =>
{
  const key = { key: "a", ctrlKey: true, metaKey: false, altKey: false, shiftKey: false };
  for (const focus of ["source", "menu"])
  {
    assert.equal(selectAllShortcut(key, focus), true);
    assert.equal(selectAllShortcut({ ...key, key: "A", ctrlKey: false, metaKey: true }, focus), true);
    assert.equal(selectAllShortcut({ ...key, ctrlKey: false }, focus), false);
    assert.equal(selectAllShortcut({ ...key, altKey: true }, focus), false);
    assert.equal(selectAllShortcut({ ...key, shiftKey: true }, focus), false);
    assert.equal(selectAllShortcut({ ...key, isComposing: true }, focus), false);
    assert.equal(selectAllShortcut({ ...key, key: "s" }, focus), false);
  }
  assert.equal(selectAllShortcut(key, "otherEditable"), false);
});

test("Find uses Ctrl or Meta F without consuming composition or other modifiers", () =>
{
  const key = { key: "f", ctrlKey: true, metaKey: false, altKey: false, shiftKey: false };
  assert.equal(findShortcut(key), true);
  assert.equal(findShortcut({ ...key, key: "F", ctrlKey: false, metaKey: true }), true);
  assert.equal(findShortcut({ ...key, ctrlKey: false }), false);
  assert.equal(findShortcut({ ...key, altKey: true }), false);
  assert.equal(findShortcut({ ...key, shiftKey: true }), false);
  assert.equal(findShortcut({ ...key, isComposing: true }), false);
  assert.equal(findShortcut({ ...key, key: "h" }), false);
});

test("Search Again uses unmodified F3 and preserves unrelated keys, modifiers and composition", () =>
{
  const key = { key: "F3", ctrlKey: false, metaKey: false, altKey: false, shiftKey: false };
  assert.equal(searchAgainShortcut(key), true);
  for (const modifier of ["ctrlKey", "metaKey", "altKey", "shiftKey", "isComposing"])
  {
    assert.equal(searchAgainShortcut({ ...key, [modifier]: true }), false);
  }
  assert.equal(searchAgainShortcut({ ...key, key: "F2" }), false);
});

test("Replace uses Ctrl or Meta R without consuming other modifiers or composition", () =>
{
  const key = { key: "r", ctrlKey: true, metaKey: false, altKey: false, shiftKey: false };
  assert.equal(replaceShortcut(key), true);
  assert.equal(replaceShortcut({ ...key, key: "R", ctrlKey: false, metaKey: true }), true);
  assert.equal(replaceShortcut({ ...key, ctrlKey: false }), false);
  assert.equal(replaceShortcut({ ...key, altKey: true }), false);
  assert.equal(replaceShortcut({ ...key, shiftKey: true }), false);
  assert.equal(replaceShortcut({ ...key, isComposing: true }), false);
  assert.equal(replaceShortcut({ ...key, key: "h" }), false);
});

test("Netlist context Help uses unmodified F1 and preserves unrelated keys and composition", () =>
{
  const key = { key: "F1", ctrlKey: false, metaKey: false, altKey: false, shiftKey: false };
  assert.equal(helpShortcut(key), true);
  for (const modifier of ["ctrlKey", "metaKey", "altKey", "shiftKey", "isComposing"])
  {
    assert.equal(helpShortcut({ ...key, [modifier]: true }), false);
  }
  assert.equal(helpShortcut({ ...key, key: "F3" }), false);
});

test("owned Netlist Editor Close uses Ctrl+F4 without consuming Alt+F4, plain F4 or composition", () =>
{
  const key = { key: "F4", ctrlKey: true, metaKey: false, altKey: false, shiftKey: false };
  assert.equal(closeShortcut(key), true);
  assert.equal(closeShortcut({ ...key, ctrlKey: false }), false);
  assert.equal(closeShortcut({ ...key, ctrlKey: false, altKey: true }), false);
  for (const modifier of ["metaKey", "altKey", "shiftKey", "isComposing"])
  {
    assert.equal(closeShortcut({ ...key, [modifier]: true }), false);
  }
  assert.equal(closeShortcut({ ...key, key: "F1" }), false);
});
