const assert = require("node:assert/strict");
const { test } = require("node:test");
const { sourceLanguage, tokens } = require("../src/shared/syntax.ts");

function scan(language, source) {
  const parts = [...tokens(language, source)];
  assert.equal(parts.map(p => p.value).join(""), source);
  return kind => parts.filter(p => p.kind === kind).map(p => p.value);
}

test("recognizes source keys and declarations without highlighting ordinary fields", () => {
  for (const [key, code, language] of [
    ["Verilog source", "", "verilog"], ["SystemVerilog", "", "verilog"],
    ["models/top.SV", "", "verilog"], ["headers.svh", "", "verilog"], ["SV source", "", "verilog"],
    ["notes.svg", ""], ["test.sv.txt", ""],
    ["VHDL", "", "vhdl"], ["SPICE model", "", "spice"], ["Sim.Params", "GAIN=1", "spice"],
    ["Extra", "// hi\nmodule mychip(a, b);", "verilog"],
    ["Extra", "library ieee;\r\nENTITY gate IS", "vhdl"],
    ["Extra", "* filter\n.subckt x in out", "spice"],
    ["Value", "10k"], ["Description", "Verilog or VHDL module"], ["Spice_Lib_File", "D:/models/gate.lib"],
  ]) assert.equal(sourceLanguage(key, code), language);
});

test("SystemVerilog bench syntax distinguishes assertions, logic, literals and diagnostics", () => {
  const get = scan("verilog", 'timeunit 1ns; logic a; initial begin #5 a = \'1; assert (a === 1\'b1) else $error("wrong"); $finish; end');
  assert.deepEqual(get("keyword"), ["timeunit", "initial", "begin", "assert", "else", "end"]);
  assert.deepEqual(get("type"), ["logic"]);
  assert.deepEqual(get("directive"), ["$error", "$finish"]);
  assert.deepEqual(get("number"), ["1", "5", "'1", "1'b1"]);
  assert.deepEqual(get("string"), ['"wrong"']);
});

test("VHDL retains case, tabs, quoted text and incomplete lines", () => {
  const get = scan("vhdl", "SIGNAL y: std_logic;\r\n\ty <= '0' after 2.5e-2 ns; -- αβ\nreport \"--\"\"ok\";\nreport \"unfinished\n");
  assert.deepEqual(get("keyword"), ["SIGNAL", "after", "report", "report"]);
  assert.deepEqual(get("type"), ["std_logic"]);
  assert.deepEqual(get("number"), ["2.5e-2"]);
  assert.deepEqual(get("comment"), ["-- αβ"]);
  assert.deepEqual(get("string"), ["'0'", '"--""ok"', '"unfinished']);
});

test("Verilog distinguishes based literals and comments from strings", () => {
  const get = scan("verilog", "`timescale 1ns/1ps\nassign y = 8'hAf & 4'b10xz;\n$display(\"// \\\"hi\\\"\"); /* end\nmodule */\n/* unfinished");
  assert.deepEqual(get("number"), ["1", "1", "8'hAf", "4'b10xz"]);
  assert.deepEqual(get("directive"), ["`timescale", "$display"]);
  assert.deepEqual(get("comment"), ["/* end\nmodule */", "/* unfinished"]);
  assert.deepEqual(get("string"), ['"// \\"hi\\""']);
});

test("SPICE highlights device cards, engineering values and continuations", () => {
  const get = scan("spice", "* comment\n.SUBCKT DIV a b\nR1 a b 4.7k ; tap\n+ tc=1e-3\nC2 b 0 100n\n.ENDS\n");
  assert.deepEqual(get("device"), ["R1", "C2"]);
  assert.deepEqual(get("directive"), [".SUBCKT", ".ENDS"]);
  assert.deepEqual(get("number"), ["4.7k", "1e-3", "0", "100n"]);
  assert.deepEqual(get("comment"), ["* comment", "; tap"]);
});

test("Python recognizes literal hashes, multiline strings, comments and mixed-case keywords", () => {
  const get = scan("python", 'def sample(x=True):\n    """doc\n# text"""\n    print(f"#{x}", 4.7e-3, 0xFE) # result\nfalse');
  assert.deepEqual(get("keyword"), ["def", "True"]);
  assert.deepEqual(get("type"), ["print"]);
  assert.deepEqual(get("number"), ["4.7e-3", "0xFE"]);
  assert.deepEqual(get("comment"), ["# result"]);
  assert.deepEqual(get("string"), ['"""doc\n# text"""', 'f"#{x}"']);
});

test("large pastes bound highlighting and preserve the entire unstyled tail", () => {
  const text = "assign x = 1;\n".repeat(30000) + "endmodule\n";
  const parts = [...tokens("verilog", text)];
  assert.ok(parts.length <= 32769);
  assert.equal(parts.map(p => p.value).join(""), text);
  assert.equal(parts.at(-1).kind, undefined);
});
