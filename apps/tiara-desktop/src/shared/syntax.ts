export type Language = "vhdl" | "verilog" | "spice" | "python";
export type FabricationLanguage = "gerber" | "excellon" | "json";

export function sourceLanguage(key: string, value: string): Language | undefined
{
  const name = key.toLowerCase().replace(/[\s._:-]+/g, "");
  if (/^(?:sim|embedded)?vhdl(?:source|code|model|body)?$/.test(name)) return "vhdl";
  if (/\.svh?$/i.test(key.trim()) || /^(?:sim|embedded)?(?:(?:system)?verilog|sv)(?:source|code|model|body)?$/.test(name)) return "verilog";
  if (/^(?:(?:sim|embedded)?spice(?:source|code|model|netlist|params|subckt|directive)?|simparams)$/.test(name)) return "spice";

  // For custom property names, require a recognizable declaration.
  const start = value.slice(0, 4096);
  if (/^[ \t]*(?:entity\s+\w+\s+is|architecture\s+\w+\s+of)\b/im.test(start)) return "vhdl";
  if (/^[ \t]*module\s+\w+\s*[#(;]/m.test(start)) return "verilog";
  if (/^[ \t]*\.(?:subckt|model|param|include|lib|tran|ac|dc)\s+\S/im.test(start)) return "spice";
}

const vhdlKeywords = new Set((
  "abs access after alias all and architecture array assert attribute begin block body buffer bus case component configuration constant " +
  "disconnect downto else elsif end entity exit file for function generate generic group guarded if impure in inertial inout is library " +
  "linkage literal loop map mod nand new next nor not null of on open or others out package parameter port postponed procedure process pure " +
  "range record register reject rem report return rol ror select severity shared signal sla sll sra srl subtype then to transport type " +
  "unaffected units until use variable wait when while with xnor xor"
).split(" "));
const vhdlTypes = new Set("bit bit_vector boolean character integer natural positive real signed std_logic std_logic_vector std_ulogic std_ulogic_vector string time unsigned".split(" "));
const verilogKeywords = new Set((
  "always always_comb always_ff always_latch and assign automatic begin buf case casex casez class const default else end endcase endclass " +
  "endfunction endgenerate endinterface endmodule endpackage endtask enum for force forever fork function generate genvar if import initial " +
  "inout input interface join localparam module nand negedge nor not or output package parameter posedge repeat return signed struct task " +
  "typedef unique unsigned wait while xnor xor " +
  "assert assume bind break clocking constraint continue cover covergroup coverpoint cross disable do endclocking endgroup " +
  "endprogram endproperty endsequence expect export extends final foreach forkjoin iff inside join_any join_none let local " +
  "matches modport new priority program property protected pure rand randc randcase ref release sequence static " +
  "super this timeprecision timeunit union unique0 var virtual wait_order wildcard with within"
).split(" "));
const verilogTypes = new Set("bit byte chandle event int integer logic longint real realtime reg shortint shortreal string time tri void wire".split(" "));
const spiceKeywords = new Set("ac dc exp params pulse pwl sin table value".split(" "));
const pythonKeywords = new Set((
  "False None True and as assert async await break case class continue def del elif else except finally for from global if " +
  "import in is lambda match nonlocal not or pass raise return try while with yield"
).split(" "));
const pythonBuiltins = new Set((
  "abs bool bytes complex dict enumerate filter float int len list map max min open print range round set sorted str sum tuple zip"
).split(" "));

// Alternatives consume complete literals and comments, including unfinished ones
// while typing. matchAll leaves whitespace and unrecognized syntax untouched.
const patterns = {
  gerber: /(?<comment>G0?4(?!\d)[^*\r\n]*\*?)|(?<directive>%(?:FS|MO|AD|AM|AB|LP|LM|LR|LS|SR|TF|TA|TO|TD|IP|IN|LN|MI|OF|SF|AS|IR))|(?<keyword>[GDM]\d+)|(?<type>\.[a-z_]\w*|[XYIJ](?=[+.\d-])|\$\d+)|(?<number>[-+]?(?:\d+(?:\.\d*)?|\.\d+))|(?<operator>[%*,=])/gi,
  excellon: /(?<comment>;[^\r\n]*)|(?<directive>METRIC|INCH|M48|M95|LZ|TZ|ICI|FMAT|VER|%)|(?<keyword>[MG]\d+)|(?<device>T\d+)|(?<type>[XYIJCRFSZ](?=[+.\d-]))|(?<number>[-+]?(?:\d+(?:\.\d*)?|\.\d+))|(?<operator>[,*])/gi,
  json: /(?<type>"(?:\\[^\r\n]|[^"\\\r\n])*"(?=[ \t]*:))|(?<string>"(?:\\[^\r\n]|[^"\\\r\n])*"?)|(?<keyword>\b(?:true|false|null)\b)|(?<number>-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?)|(?<operator>[\[\]{},:])/g,
  python: /(?<comment>#[^\r\n]*)|(?<string>(?:[rfbuRFBU]|[rR][bfBF]|[bfBF][rR])?(?:"""(?:\\[\s\S]|(?!""")[^\\])*(?:""")?|'''(?:\\[\s\S]|(?!''')[^\\])*(?:''')?|"(?:\\[^\r\n]|[^"\\\r\n])*"?|'(?:\\[^\r\n]|[^'\\\r\n])*'?))|(?<number>0[xX][\da-fA-F_]+|0[bB][01_]+|0[oO][0-7_]+|(?:\d[\d_]*(?:\.[\d_]*)?|\.[\d_]+)(?:[eE][+-]?[\d_]+)?[jJ]?)|(?<word>[a-zA-Z_]\w*)|(?<operator>:=|->|[=<>!]=|\*\*|\/\/|[=<>+*/&|~^%@-])/g,
  vhdl: /(?<comment>--[^\r\n]*)|(?<string>[box]?"(?:""|[^"\r\n])*"?|'[^\r\n]')|(?<number>\d[\d_]*(?:#[\da-f_.]+#|\.[\d_]+)?(?:e[+-]?[\d_]+)?)|(?<word>[a-z_]\w*)|(?<operator>:=|=>|<=|>=|\/=|\*\*|[=<>+*/&-])/gi,
  verilog: /(?<comment>\/\/[^\r\n]*|\/\*[\s\S]*?(?:\*\/|$))|(?<string>"(?:\\[^\r\n]|[^"\\\r\n])*"?)|(?<directive>`\w+|\$\w+)|(?<number>(?:\d[\d_]*)?'[sS]?[bodhBODH][\da-fA-FxXzZ?_]+|'[01xXzZ]|\d[\d_]*(?:\.[\d_]+)?(?:[eE][+-]?[\d_]+)?)|(?<word>[a-zA-Z_][\w$]*)|(?<operator>===?|!==?|<=|>=|&&|\|\||[=<>+*/&|~^!%?:#-])/g,
  spice: /(?<comment>^[ \t]*\*[^\r\n]*|[;$][^\r\n]*)|(?<string>"[^"\r\n]*"?|'[^'\r\n]*'?)|(?<directive>^[ \t]*\.[a-z_]\w*)|(?<device>^[ \t]*[a-z][^\s=();$]*(?=[ \t]))|(?<number>(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?[a-z]*)|(?<word>[a-z_]\w*)|(?<operator>[=<>+*/{}^-])/gim,
};

export function* tokens(language: Language | FabricationLanguage, text: string)
{
  let cursor = 0;
  let count = 0;
  // Bound both the scanning work and the DOM size for pasted libraries.
  for (const match of text.slice(0, 256 * 1024).matchAll(patterns[language])) {
    const value = match[0];
    let kind = Object.keys(match.groups!).find(key => match.groups![key] !== undefined);
    if (kind === "word") {
      const word = language === "verilog" || language === "python" ? value : value.toLowerCase();
      const keywords = language === "python" ? pythonKeywords :
        language === "vhdl" ? vhdlKeywords : language === "verilog" ? verilogKeywords : spiceKeywords;
      const types = language === "python" ? pythonBuiltins :
        language === "vhdl" ? vhdlTypes : language === "verilog" ? verilogTypes : undefined;
      kind = keywords.has(word) ? "keyword" : types?.has(word) ? "type" : undefined;
    }
    if (!kind) continue;
    if (match.index > cursor) yield { value: text.slice(cursor, match.index) };
    yield { value, kind };
    cursor = match.index + value.length;
    if (++count === 16384) break;
  }
  if (cursor < text.length) yield { value: text.slice(cursor) };
}
