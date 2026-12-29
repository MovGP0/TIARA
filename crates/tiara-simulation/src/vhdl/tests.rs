use super::*;

mod vectors;

#[test]
fn cyclic_driver_points_to_the_assignment() {
    assert!(
        compile(&with_body("  z <= p xor z;"))
            .is_err_and(|e| e.starts_with("VHDL line 3, column 3:") && e.contains("loop"))
    );
}

#[test]
fn debug_stops_use_character_columns_and_declared_spelling() -> Result<(), String> {
    assert!(
        compile("-- hello\r\n   \"unfinished")
            .is_err_and(|e| e.starts_with("VHDL line 2, column 4: Unterminated HDL string"))
    );
    let source = "entity Pair is port (Z: out bit; A, B: in bit); end;\r\n\
        architecture rtl of Pair is signal Stage: bit; begin\r\n  /* µ🙂 */ Stage <= A xor B;  Z <= NOT Stage;\r\nend;";
    let design = compile(source)?;
    let names = design
        .signals
        .iter()
        .map(|s| (s.name.as_str(), s.net))
        .collect::<Vec<_>>();
    assert_eq!(names, [("Z", 0), ("A", 1), ("B", 2), ("Stage", 3)]);
    let stops = design
        .statements
        .iter()
        .map(|s| (s.line, s.column, s.output))
        .collect::<Vec<_>>();
    assert_eq!(stops, [(3, 12, 3), (3, 31, 0)]);
    Ok(())
}

#[test]
fn errors_identify_the_offending_token() {
    let source = "entity Pair is port(A:in bit; Z:out bit); end;\narchitecture rtl of Pair is begin\n  Z <= A and Missing;\nend;";
    assert!(
        compile(source)
            .is_err_and(|e| e.starts_with("VHDL line 3, column 14:") && e.contains("Missing"))
    );
    assert!(
        compile(&source.replace("Missing", ";"))
            .is_err_and(|e| e.starts_with("VHDL line 3, column 14:"))
    );
}

const ENTITY: &str = "entity Pair is port (p, q : in bit; z : out bit); end entity Pair;";

fn with_body(body: &str) -> String {
    format!("{ENTITY}\narchitecture gates of Pair is begin\n{body}\nend gates;")
}

fn evaluate(design: &Design, inputs: &[bool]) -> Result<Vec<bool>, String> {
    let mut values = vec![None; design.nets];
    let mut drivers = inputs.iter();
    for (port, value) in design.ports.iter().zip(&mut values) {
        if port.input {
            *value = drivers.next().copied();
        }
    }
    for &(net, level) in &design.constants {
        values[net] = Some(level);
    }
    for _ in 0..=design.gates.len() {
        let mut changed = false;
        for gate in &design.gates {
            if values[gate.output].is_none()
                && let Some(levels) = gate
                    .inputs
                    .iter()
                    .map(|&id| values[id])
                    .collect::<Option<Vec<_>>>()
            {
                values[gate.output] = Some(gate.logic.of(&levels));
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    values
        .into_iter()
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| "Unresolved gate".into())
}

#[test]
fn declaration_order_maps_pins_without_coupling_concurrent_assignments() -> Result<(), String> {
    let source = "library IEEE;
        use ieee.std_logic_1164.all;
        ENTITY Adder IS port (
            carry : out STD_LOGIC;
            LeftIn, RightIn : in std_logic;
            result : buffer std_logic
        ); end entity;
        architecture logic of ADDER is
            signal either, both : std_logic;
        begin
            result <= either and (not CARRY) after 1.125 ns;
            -- Read a later output and intermediate net.
            carry <= both;
            either <= leftin Or rightIN;
            both <= leftin AND RightIn;
        end architecture Logic;";
    let design = compile(source)?;
    assert_eq!(design.entity, "Adder");
    let ports = design
        .ports
        .iter()
        .map(|p| (p.name.as_str(), p.input))
        .collect::<Vec<_>>();
    assert_eq!(
        ports,
        [
            ("carry", false),
            ("LeftIn", true),
            ("RightIn", true),
            ("result", false)
        ]
    );
    for a in [false, true] {
        for b in [false, true] {
            let values = evaluate(&design, &[a, b])?;
            assert_eq!(values[0], a && b);
            assert_eq!(values[3], a != b);
        }
    }
    for gate in design.gates {
        assert_eq!(gate.delay_ps, if gate.output == 3 { 1125 } else { 0 });
    }
    Ok(())
}

#[test]
fn unary_binary_and_constant_drivers_preserve_logic() -> Result<(), String> {
    for (expression, truth) in [
        ("p nand q", [true, true, true, false]),
        ("p nor q", [true, false, false, false]),
        ("p xnor q", [true, false, false, true]),
        ("not (p xor q)", [true, false, false, true]),
        ("p and q and '1'", [false, false, false, true]),
        ("p or q or '0'", [false, true, true, true]),
        ("p", [false, false, true, true]),
        ("'1'", [true; 4]),
    ] {
        let design = compile(&with_body(&format!("Z <= {expression} after 5 ps;")))?;
        for (i, expected) in truth.into_iter().enumerate() {
            assert_eq!(
                evaluate(&design, &[i >= 2, i % 2 == 1])?[2],
                expected,
                "{expression}"
            );
        }
        assert!(
            design
                .gates
                .iter()
                .any(|g| g.output == 2 && g.delay_ps == 5)
        );
    }
    Ok(())
}

#[test]
fn diagnostics_reject_unsupported_or_malformed_designs() {
    for (body, reason) in [
        ("p <= q; z <= q;", "input port"),
        ("z <= q; z <= p;", "multiple drivers"),
        ("z <= p xor z;", "loop"),
        ("z <= p xor unknown;", "Unknown"),
        ("z <= p and q or q;", "Expected"),
        ("z <= p nand q nand q;", "Expected"),
        ("z < = q;", "Expected"),
        ("z <= q after 0.1 ps;", "picoseconds"),
        ("z <= q after 9007199254740992 ps;", "range"),
        ("z <= q after 1 . 2 ns;", "decimal"),
        ("z <= q after -1 ns;", "delay"),
        ("process(p) begin z <= p; end process;", "Processes"),
        ("", "no driver"),
    ] {
        let Err(why) = compile(&with_body(body)) else {
            panic!("Accepted {body}")
        };
        assert!(
            why.contains(reason) && why.starts_with("VHDL line"),
            "{body}: {why}"
        );
    }
    let valid = with_body("z <= p;");
    for (old, new) in [
        ("p, q", "p, P"),
        ("out bit", "out bit_vector(2 to 0)"),
        ("out bit", "out std_logic"),
        ("in bit", "inout bit"),
        ("of Pair", "of Other"),
        ("is begin", "is signal p: bit; begin"),
        ("is begin", "is signal inner: bit; begin"),
        ("end gates;", "end gates; ignored;"),
        ("end gates;", "end other;"),
        ("end gates;", ""),
        ("entity Pair is", "entity Pair is generic(n:integer);"),
    ] {
        assert!(compile(&valid.replace(old, new)).is_err(), "{new}");
    }
}

#[test]
fn excessive_sources_or_nesting_fail_before_simulation() {
    assert!(compile(&" ".repeat(256 * 1024 + 1)).is_err());
    let deep = format!("z <= {}p{};", "(".repeat(128), ")".repeat(128));
    assert!(compile(&with_body(&deep)).is_err());
}
