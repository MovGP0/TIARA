use super::*;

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
