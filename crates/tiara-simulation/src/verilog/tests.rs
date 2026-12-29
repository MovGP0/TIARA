use super::*;

#[test]
fn packed_arithmetic_wraps_in_both_directions_and_respects_precedence() -> Result<(), String> {
    let m = compile(
        "module arithmetic(input [0:2] a,input [2:0] b,output [2:0] sum,diff,parity);
        assign sum=a+b, diff=a-b, parity=3'b101 ^ a+b; endmodule",
    )?;
    let bits = |word: u8| [4, 2, 1].map(|mask| word & mask != 0);
    for a in 0u8..8 {
        for b in 0u8..8 {
            let out = evaluate(&m, &[bits(a), bits(b)].concat())?;
            assert_eq!(out[6..9], bits(a + b));
            assert_eq!(out[9..12], bits(a.wrapping_sub(b)));
            assert_eq!(out[12..15], bits(5 ^ (a + b)));
        }
    }
    for expr in ["d+1", "(1)+d", "d-(0)", "d+1'b1"] {
        let source =
            format!("module bad(input [1:0] d, output [1:0] q); assign q={expr}; endmodule");
        assert!(compile(&source).is_err(), "Accepted {expr}");
    }
    Ok(())
}

#[test]
fn clocked_shift_preserves_packed_order_reset_and_debug_positions() -> Result<(), String> {
    let m = compile(
        "module Shift(input clk, rst_n, d, output reg [3:0] q);
      always @(negedge rst_n or posedge clk) begin
        if (!rst_n) q <= 4'b10_01;
        else q <= {q[2:0],d};
      end
    endmodule",
    )?;
    assert_eq!(
        m.ports.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
        ["clk", "rst_n", "d", "q[3]", "q[2]", "q[1]", "q[0]"]
    );
    assert_eq!(m.registers.len(), 4);
    assert_eq!(m.statements.len(), 4);
    assert!(m.gates.is_empty());
    for (i, reg) in m.registers.iter().enumerate() {
        assert_eq!((reg.clock, reg.rising, reg.initial_low), (0, true, false));
        assert_eq!((reg.output, reg.data), (3 + i, [4, 5, 6, 2][i]));
        let reset = reg.reset.ok_or("Missing async reset")?;
        assert_eq!(
            (reset.net, reset.active_high, reset.asynchronous),
            (1, false, true)
        );
        assert_eq!(reset.value, i == 0 || i == 3);
        let at = reg.reset_statement.ok_or("Missing reset location")?;
        assert_eq!((at.line, at.output), (3, reg.output));
        assert_eq!(
            (m.statements[i].line, m.statements[i].output),
            (4, reg.output)
        );
    }
    Ok(())
}

#[test]
fn ascending_bus_individual_updates_share_one_synchronous_reset() -> Result<(), String> {
    let m = compile(
        "module swap(input logic clk,reset,output logic [5:6] q);
      always_ff @(negedge clk)
        if (reset == 1'b1) begin
          q[5] <= 0;
          q[6] <= 1;
        end else begin
          q[6] <= q[5];
          q[5] <= q[6];
        end
    endmodule",
    )?;
    assert_eq!(m.ports[2].name, "q[5]");
    assert_eq!(m.ports[3].name, "q[6]");
    assert_eq!(m.registers.len(), 2);
    for (i, reg) in m.registers.iter().enumerate() {
        assert!(!reg.rising);
        assert_eq!((reg.output, reg.data), (3 - i, 2 + i));
        let reset = reg.reset.ok_or("Missing sync reset")?;
        assert!(!reset.asynchronous && reset.active_high);
        assert_eq!(reset.value, i == 0);
        assert_eq!(reg.reset_statement.ok_or("Missing position")?.line, 5 - i);
    }
    Ok(())
}

#[test]
fn non_ansi_register_and_packed_wire_assignments_keep_the_leftmost_bit_first() -> Result<(), String>
{
    let m = compile(
        "module carry(q,d,clk);
        input clk; input [1:0] d; output [7:8] q; reg [7:8] q;
        always @(posedge clk) q <= d;
    endmodule",
    )?;
    assert_eq!(m.registers.len(), 2);
    for (i, reg) in m.registers.iter().enumerate() {
        assert_eq!((reg.clock, reg.data, reg.output), (4, i + 2, i));
        assert!(reg.reset.is_none() && reg.reset_statement.is_none());
    }
    let m = compile(
        "module combine(input [0:3] a, output wire [5:2] y, output out);
      wire [1:0] t = a[1:2] ^ 2'b10;
      assign y[5:4] = {a[3],a[0]}, y[3:2] = t;
      and gate(out,y[5],a[1]);
    endmodule",
    )?;
    for word in 0..16 {
        let bits = [8, 4, 2, 1].map(|mask| word & mask != 0);
        let out = evaluate(&m, &bits)?;
        assert_eq!(
            out[4..9],
            [bits[3], bits[0], !bits[1], bits[2], bits[3] && bits[1]]
        );
    }
    Ok(())
}

#[test]
fn reject_ambiguous_ranges_widths_edges_and_overlapping_drivers() {
    let source = "module m(input clk,r,d,output reg [1:0] q);
        always @(posedge clk or negedge r) if (!r) q<=2'h0; else q<={q[0],d}; endmodule";
    for (before, after) in [
        ("[1:0]", "[W:0]"),
        ("[1:0]", "[65:0]"),
        ("[1:0]", "[1:0][1:0]"),
        ("output reg", "output wire"),
        ("posedge clk", "clk"),
        ("!r", "r"),
        ("!r", "!d"),
        ("or negedge r", "or posedge d or negedge r"),
        ("2'h0", "1'b0"),
        ("2'h0", "2'bxx"),
        ("2'h0", "2'd4"),
        ("{q[0],d}", "q[0:1]"),
        ("{q[0],d}", "d"),
        ("q[0]", "q[2]"),
        ("q[0]", "q[d]"),
        ("q<=", "q="),
        ("endmodule", "always @(posedge clk) q[1]<=d; endmodule"),
    ] {
        let bad = source.replace(before, after);
        assert!(compile(&bad).is_err(), "Accepted {bad}");
    }
}

#[test]
fn driver_errors_point_to_the_assignment_or_declaration() {
    assert!(
        compile("// hello\r\n  /* unterminated")
            .is_err_and(|e| e.starts_with("Verilog line 2, column 3: Unterminated HDL comment"))
    );
    let source = "module m(input a,output y);\n  assign y=a;\n  assign y=~a;\nendmodule";
    assert!(compile(source).is_err_and(
        |e| e.starts_with("Verilog line 3, column 3:") && e.contains("multiple drivers")
    ));
    assert!(
        compile(&source.replace("assign y=~a;", "wire missing;"))
            .is_err_and(|e| e.starts_with("Verilog line 3, column 8:") && e.contains("no driver"))
    );
}

#[test]
fn debug_stops_distinguish_shared_declarations_and_exclude_temporaries() -> Result<(), String> {
    let source = "module m(output Y, input A,B, output Z,X,R);\r\n  /* 🌀 */ wire a = A ^ (~B & 1'b1), b = ~a;\r\n  assign Y = a, Z = b;  not i(X,Y), j(R,Z);\r\nendmodule";
    let module = compile(source)?;
    let names = module
        .signals
        .iter()
        .map(|s| s.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(names, ["Y", "A", "B", "Z", "X", "R", "a", "b"]);
    let b = module.signals[7].net;
    assert!(b > 7);
    let stops = module
        .statements
        .iter()
        .map(|s| (s.line, s.column, s.output))
        .collect::<Vec<_>>();
    assert_eq!(
        stops,
        [
            (2, 11, 6),
            (2, 37, b),
            (3, 3, 0),
            (3, 17, 3),
            (3, 25, 4),
            (3, 37, 5)
        ]
    );
    Ok(())
}

#[test]
fn diagnostic_positions_track_the_actual_bad_token() {
    let source = "module m(input A,output Z);\r\n  /* µ */ assign Z = Missing;\r\nendmodule";
    assert!(
        compile(source)
            .is_err_and(|e| e.starts_with("Verilog line 2, column 22:") && e.contains("Missing"))
    );
    assert!(
        compile(&source.replace("Missing", ";"))
            .is_err_and(|e| e.starts_with("Verilog line 2, column 22:"))
    );
}

fn evaluate(design: &Design, inputs: &[bool]) -> Result<Vec<bool>, String> {
    let mut values = vec![None; design.nets];
    let mut input = inputs.iter();
    for (p, value) in design.ports.iter().zip(&mut values) {
        if p.input {
            *value = input.next().copied();
        }
    }
    for &(id, value) in &design.constants {
        values[id] = Some(value);
    }
    for _ in 0..design.gates.len() {
        for g in &design.gates {
            if let Some(args) = g
                .inputs
                .iter()
                .map(|&i| values[i])
                .collect::<Option<Vec<_>>>()
            {
                values[g.output] = Some(g.logic.of(&args));
            }
        }
    }
    values
        .into_iter()
        .collect::<Option<_>>()
        .ok_or_else(|| "Unresolved gate".into())
}

#[test]
fn full_adder_preserves_pin_order_and_precedence() -> Result<(), String> {
    let module = compile(
        "\x60timescale 10ns / 1ps
    module Full(input wire a, A, output sum, input cin, output wire cout);
      wire half;
      assign #(3) sum = half ^ cin;
      assign #2 cout = a & A | half & cin;
      xor g(half, a, A);
    endmodule",
    )?;
    assert_eq!(module.entity, "Full");
    let ports = module
        .ports
        .iter()
        .map(|p| p.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(ports, ["a", "A", "sum", "cin", "cout"]);
    for bits in 0_u8..8 {
        let out = evaluate(&module, &[bits & 1 != 0, bits & 2 != 0, bits & 4 != 0])?;
        let ones = bits.count_ones();
        assert_eq!((out[2], out[4]), (ones % 2 != 0, ones >= 2));
    }
    for gate in module.gates {
        assert_eq!(
            gate.delay_ps,
            match gate.output {
                2 => 30_000,
                4 => 20_000,
                _ => 0,
            }
        );
    }
    Ok(())
}

#[test]
fn non_ansi_reordered_declarations_and_shared_primitive_delay() -> Result<(), String> {
    let module = compile(
        "module Test(y,x,a,b);
        input b,a; output wire x,y;
        wire t = ~a && 1'b1, f;
        assign f = !b || 1'b0;
        xnor #5 u(y,t,b), v(x,a,f);
        endmodule",
    )?;
    assert_eq!(module.ports[0].name, "y");
    assert_eq!(module.ports[2].name, "a");
    for a in [false, true] {
        for b in [false, true] {
            let out = evaluate(&module, &[a, b])?;
            assert_eq!(out[0], a != b);
            assert_eq!(out[1], a != b);
        }
    }
    assert_eq!(
        module.gates.iter().filter(|g| g.delay_ps == 5000).count(),
        2
    );
    Ok(())
}

#[test]
fn primitive_and_assign_forms_agree() -> Result<(), String> {
    for (gate, expr) in [
        ("and", "a & b"),
        ("or", "a | b"),
        ("xor", "a ^ b"),
        ("xnor", "a ~^ b"),
        ("nand", "~(a & b)"),
        ("nor", "!(a | b)"),
    ] {
        let module = compile(&format!(
            "module m(input a,b,output y,z);{gate}(y,a,b); assign z={expr}; endmodule"
        ))?;
        for a in [false, true] {
            for b in [false, true] {
                let out = evaluate(&module, &[a, b])?;
                assert_eq!(out[2], out[3], "{gate}");
            }
        }
    }
    Ok(())
}

#[test]
fn fractional_delays_must_be_exact_at_the_declared_precision() -> Result<(), String> {
    let source = "\x60timescale 10ns/10ps\nmodule m(input a,output y,z);
        assign #0.1250 y = a;
        not #(1.007) inv(z,a);
        endmodule";
    let design = compile(source)?;
    assert_eq!(design.gates[0].delay_ps, 1250);
    assert_eq!(design.gates[1].delay_ps, 10_070);
    for bad in ["0.1251", "0.00000000001", "1 . 2", "1."] {
        assert!(compile(&source.replace("0.1250", bad)).is_err(), "{bad}");
    }
    Ok(())
}

#[test]
fn logical_operations_do_not_truncate_unsized_complements() -> Result<(), String> {
    let source = "module m(output y); assign y = !~1; endmodule";
    assert!(compile(source).is_err_and(|e| e.contains("unsized")));
    let scalar = compile(&source.replace("!~1", "!~1'b1"))?;
    assert!(evaluate(&scalar, &[])?[0]);
    Ok(())
}

#[test]
fn system_verilog_scalar_macros_match_the_test_bench_truth_table() -> Result<(), String> {
    let source = "module pair(input logic a,b,output logic s,c); logic p; assign p=a^b; always_comb s=p; always_comb c=a&b; endmodule";
    let design = compile(source)?;
    for (a, b) in [(false, false), (true, false), (false, true), (true, true)] {
        let values = evaluate(&design, &[a, b])?;
        assert_eq!(&values[2..4], &[a ^ b, a & b]);
    }
    for invalid in [
        source.replace("logic p; assign p", "logic p"),
        source.replace("output logic", "output wire"),
        source.replace("always_comb", "always_ff"),
    ] {
        assert!(compile(&invalid).is_err());
    }
    Ok(())
}

#[test]
fn rejects_bad_declarations_delays_and_unsupported_logic() {
    let valid = "module m(input a,output y); assign y=a; endmodule";
    for (before, after) in [
        ("a,output", "a,a,output"),
        ("output", "output reg"),
        ("input", "inout"),
        ("input", "input [3:0]"),
        ("a;", "x;"),
        ("a;", "y | a;"),
        ("a;", "1'bx;"),
        ("assign y=a;", "always @(*) y=a;"),
        ("assign y=a;", ""),
        ("assign y=a;", "assign a=y;"),
        ("assign y=a;", "assign y=a; not(y,a);"),
        ("assign", "assign #(1,2)"),
        ("assign", "assign #9007199254740991"),
        ("a;", "a + 1;"),
        ("a;", "a & ;"),
        ("endmodule", "endmodule junk"),
        ("endmodule", "endmodule module other; endmodule"),
        ("module m", "\x60timescale 1ps/1ns\nmodule m"),
        ("module m", "\x60include \"unknown.v\"\nmodule m"),
    ] {
        let source = valid.replace(before, after);
        assert!(compile(&source).is_err(), "Accepted {source}");
    }
    assert!(compile(&valid.replace("a;", &format!("{}a;", "!".repeat(512)))).is_err());
    assert!(compile(&" ".repeat(256 * 1024 + 1)).is_err());
}
