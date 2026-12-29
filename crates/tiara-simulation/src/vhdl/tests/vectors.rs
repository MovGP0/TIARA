use super::{compile, evaluate};

#[test]
fn vector_directions_are_positional_and_selections_use_declared_indices() -> Result<(), String> {
    let source = r#"
    entity Combine is port (
        D: in bit_vector(4 downto 2); EN: in bit;
        Q: out bit_vector(2 to 4); Flag:out bit);
    end;
    architecture rtl of Combine is
        signal Stage: bit_vector(0 to 2);
    begin
        Stage <= D xor "101";
        Q(2 to 3) <= Stage(1 to 2) after 7 ps;
        Q(4) <= EN;
        Flag <= not Stage(0);
    end;"#;
    let design = compile(source)?;
    let names = design
        .signals
        .iter()
        .map(|s| s.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        names,
        [
            "D(4)", "D(3)", "D(2)", "EN", "Q(2)", "Q(3)", "Q(4)", "Flag", "Stage(0)", "Stage(1)",
            "Stage(2)"
        ]
    );
    for input in 0..16 {
        let [a, b, c, en] = [8, 4, 2, 1].map(|mask| input & mask != 0);
        let values = evaluate(&design, &[a, b, c, en])?;
        assert_eq!(&values[4..8], [b, !c, en, a]);
    }
    let delayed = design
        .gates
        .iter()
        .filter(|g| g.delay_ps == 7)
        .map(|g| g.output)
        .collect::<Vec<_>>();
    assert_eq!(delayed, [4, 5]);
    assert_eq!(design.statements.len(), 7);
    Ok(())
}

#[test]
fn rising_edge_capture_keeps_reset_and_assignment_source_locations() -> Result<(), String> {
    let source = r"entity Capture is
    port(clk,rst: in std_logic; D: in std_logic_vector(1 downto 0); Q: out std_logic_vector(0 to 1));
end;
architecture rtl of Capture is begin
    sample: process(clk,rst) is begin
        if rst='1' then
            Q(1) <= '0';
            Q(0) <= '1';
        elsif rising_edge(clk) then
            Q <= D;
        end if;
    end process sample;
end;";
    let design = compile(source)?;
    assert_eq!(design.ports.len(), 6);
    assert_eq!(design.registers.len(), 2);
    assert_eq!(design.statements.len(), 2);
    for (i, reg) in design.registers.iter().enumerate() {
        assert_eq!((reg.clock, reg.data, reg.output), (0, 2 + i, 4 + i));
        assert!(reg.rising && !reg.initial_low);
        let reset = reg.reset.ok_or("Missing reset")?;
        assert_eq!(reset.net, 1);
        assert!(reset.active_high && reset.asynchronous);
        assert_eq!(reset.value, i == 0);
        let source = reg.reset_statement.ok_or("Missing reset stop")?;
        assert_eq!(
            (source.line, source.column, source.output),
            (8 - i, 13, 4 + i)
        );
        let capture = design.statements[i];
        assert_eq!(
            (capture.line, capture.column, capture.output),
            (10, 13, 4 + i)
        );
    }
    Ok(())
}

#[test]
fn falling_edge_shift_samples_previous_state_with_synchronous_clear() -> Result<(), String> {
    let source = "entity Shift is port(clk,clr,d:in bit; q:out bit_vector(2 downto 0)); end;
        architecture rtl of Shift is begin process(clk) begin
          if (falling_edge(clk)) then
            if (clr='0') then q <= (others => '0');
            else q <= q(1 downto 0) & d; end if;
          end if;
        end process; end;";
    let design = compile(source)?;
    assert_eq!(design.registers.len(), 3);
    for (i, reg) in design.registers.iter().enumerate() {
        assert_eq!((reg.clock, reg.data, reg.output), (0, [4, 5, 2][i], 3 + i));
        assert!(!reg.rising && reg.initial_low);
        let reset = reg.reset.ok_or("Missing synchronous clear")?;
        assert_eq!(reset.net, 1);
        assert!(!reset.active_high && !reset.asynchronous && !reset.value);
    }
    Ok(())
}

fn capture(body: &str) -> String {
    format!("entity M is port(clk,clr:in bit; d:in bit_vector(3 downto 2); q:out bit_vector(2 to 3));end;
        architecture rtl of M is begin {body} end;")
}

#[test]
fn individual_registers_accept_word_resets_and_unreset_feedback() -> Result<(), String> {
    let design = compile(&capture(
        r#"process(all) begin
        if clr='1' then q <= "10";
        elsif rising_edge(clk) then q(3)<=d(2); q(2)<=d(3); end if;
        end process;"#,
    ))?;
    assert_eq!(design.registers[0].reset.map(|r| r.value), Some(false));
    assert_eq!(design.registers[1].reset.map(|r| r.value), Some(true));
    let design = compile(&capture(
        "process(clk) begin if rising_edge(clk) then q <= not q; end if; end process;",
    ))?;
    assert_eq!(design.gates.len(), 2);
    for (reg, gate) in design.registers.iter().zip(&design.gates) {
        assert!(reg.reset.is_none() && reg.reset_statement.is_none());
        assert_eq!(reg.data, gate.output);
        assert_eq!(gate.inputs, [reg.output]);
    }
    Ok(())
}

#[test]
fn invalid_ranges_mixed_widths_and_unsupported_processes_are_diagnosed() {
    for (body, reason) in [
        (
            "a: process(clk) begin if rising_edge(clk) then q(2)<=d(2); end if; end process; A: process(clk) begin if rising_edge(clk) then q(3)<=d(3); end if; end process;",
            "Duplicate process",
        ),
        ("q<=d(1);", "index"),
        ("q<=d(3);", "scalar"),
        ("q<=d(2 to 3);", "downto"),
        ("q<=d(2 downto 3);", "Null"),
        ("q<=d(3 downto 3);", "width"),
        ("q<=d & '1';", "width"),
        ("q<=\"xz\";", "binary"),
        ("q(2)<=clk;", "q(3)"),
        ("q<=d; q(2)<=clk;", "multiple drivers"),
        ("q<=not q;", "loop"),
        (
            "process(clk) begin if rising_edge(clr) then q<=d; end if; end process;",
            "clock",
        ),
        (
            "process(clk) begin if clr='1' then q<=\"00\"; elsif rising_edge(clk) then q<=d; end if; end process;",
            "asynchronous",
        ),
        (
            "process(clk,clr) begin if clr='1' then q<=d; elsif rising_edge(clk) then q<=d; end if; end process;",
            "constant",
        ),
        (
            "process(clk,clr) begin if clr='1' then q(2)<='0'; elsif rising_edge(clk) then q<=d; end if; end process;",
            "same bits",
        ),
        (
            "process(clk) begin if rising_edge(clk) then q<=d after 1 ns; end if; end process;",
            "Delayed",
        ),
        (
            "process(clk) begin if rising_edge(clk) then q<=d; q<=d; end if; end process;",
            "multiple drivers",
        ),
    ] {
        let Err(why) = compile(&capture(body)) else {
            panic!("Accepted {body}")
        };
        assert!(
            why.starts_with("VHDL line") && why.contains(reason),
            "{body} => {why}"
        );
    }
}

#[test]
fn expansion_limits_apply_to_pins_locals_and_operands() {
    assert!(
        compile(&capture("q<=d;").replace("3 downto 2", "511 downto 0"))
            .is_err_and(|e| e.contains("512 terminals"))
    );
    let expanded = capture("q<=d;").replace(
        "is begin",
        &format!(
            "is {} begin",
            (0..64)
                .map(|i| format!("signal word{i}: bit_vector(511 downto 0);"))
                .collect::<Vec<_>>()
                .join(" ")
        ),
    );
    assert!(compile(&expanded).is_err_and(|e| e.contains("expanded nets")));
    let fanout = capture(&"q<=d;".repeat(300))
        .replace("3 downto 2", "254 downto 0")
        .replace("2 to 3", "0 to 254");
    assert!(compile(&fanout).is_err_and(|e| e.contains("expansion")));
}
