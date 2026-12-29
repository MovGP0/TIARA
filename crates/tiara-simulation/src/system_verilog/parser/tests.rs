use super::*;

#[test]
fn ansi_ports_and_named_and_positional_bindings() -> Result<(), String> {
    let modules = parse(
        "
    module Counter(input logic clk, reset, output logic [2:0] q);
        always_ff @(posedge clk or negedge reset) begin
            if (reset) q <= '0; else q <= #1 q + 3'd1;
        end
    endmodule
    module bench;
        timeunit 1ns; timeprecision 1ps;
        logic clk = 0, reset = 1;
        logic [2:0] count, other;
        Counter dut(.clk(clk), .reset(reset), .q(count));
        Counter second(clk, reset, other);
        always #5 clk = ~clk;
        initial begin
            @(negedge clk); reset = 0;
            repeat (6) begin
                @(posedge clk); #1;
                $display(\"%0t count=%0d\", $time, count);
            end
            assert (count === 3'd6) else $error(\"wrong count\");
            $finish;
        end
    endmodule",
    )?;
    let [counter, bench] = modules.as_slice() else {
        return Err("Missing modules".into());
    };
    assert_eq!(counter.signals[1].direction, Direction::Input);
    assert_eq!(counter.signals[2].direction, Direction::Output);
    assert_eq!(counter.signals[2].width, 3);
    let Kind::FlipFlop(edges) = &counter.processes[0].kind else {
        return Err("Expected flip-flop".into());
    };
    assert!(matches!(edges[0].trigger, Trigger::Rise));
    assert!(matches!(edges[1].trigger, Trigger::Fall));
    assert!(bench.signals[1].initial.is_some());
    assert_eq!(bench.signals[3].width, 3);
    assert_eq!(
        bench.instances[0].ports[2],
        (Some("q".to_owned()), "count".to_owned())
    );
    assert_eq!(bench.instances[1].ports[2], (None, "other".to_owned()));
    assert!(matches!(bench.processes[0].body.op, Op::Delay(5000, _)));
    Ok(())
}

#[test]
fn wire_initializers_and_timing_scopes() -> Result<(), String> {
    let modules = parse(
        "\x60timescale 10 ns / 100 ps
        module a;
            timeunit 1ns / 10ps;
            reg src = 0;
            wire a = src, b;
            assign #(1.005) b = a;
            initial forever #99.999ps src = ~src;
        endmodule
        module b();
            logic state;
            always @(state) $display(\"\\\"state\\\"\\n\");
            initial #0.015 state = #2.5ns 1;
        endmodule",
    )?;
    let first = &modules[0];
    assert_eq!(first.unit_ps, 1000);
    assert_eq!(first.precision_ps, 10);
    assert!(first.signals[1].initial.is_none());
    assert!(matches!(first.processes[0].kind, Kind::Continuous(0)));
    assert!(matches!(first.processes[1].kind, Kind::Continuous(1010)));
    let second = &modules[1];
    assert_eq!(second.unit_ps, 10000);
    assert_eq!(second.precision_ps, 100);
    let Op::Delay(200, then) = &second.processes[1].body.op else {
        return Err("Expected rounded delay".into());
    };
    assert!(matches!(then.op, Op::Assign { delay_ps: 2500, .. }));
    Ok(())
}

#[test]
fn display_values_with_or_without_a_format_and_fatal_assertion() -> Result<(), String> {
    let modules = parse(
        r#"module top;
            logic [7:0] count;
            initial $display(count);
            initial $display($time, count);
            initial $display("t=%0t %0h", $time(), count);
            initial assert (count == '0) else $fatal(1, "bad value %0h", count);
        endmodule"#,
    )?;
    let processes = &modules[0].processes;
    for (index, process) in processes[..3].iter().enumerate() {
        let Op::Print(message) = &process.body.op else {
            return Err("Missing output".into());
        };
        assert_eq!(message.text.is_empty(), index < 2);
        assert!(matches!(message.args.last(), Some(Argument::Value(_))));
        assert_eq!(
            matches!(message.args.first(), Some(Argument::Time)),
            index > 0
        );
    }
    assert!(matches!(
        &processes[3].body.op,
        Op::Assert(
            _,
            Some(Message {
                kind: Task::Fatal,
                ..
            })
        )
    ));
    Ok(())
}

#[test]
fn reports_source_locations_and_unsupported_constructs() {
    for (body, reason) in [
        ("initial #0;", "#0"),
        ("initial #0.0004;", "#0"),
        ("initial #18446744073709551616ps;", "range"),
        ("initial for (;;) ;", "for"),
        ("initial while (1) ;", "while"),
        ("initial $readmemh(\"file\");", "$readmemh"),
        ("initial $display($realtime);", "$realtime"),
        ("\x60include \"file\"", "\x60include"),
        ("timeunit 1ps / 1ns;", "precision"),
        ("logic [64:0] v;", "64"),
        ("logic signed [1:0] v;", "signed"),
        ("logic v, v;", "Duplicate"),
        ("child u(.a(x), .a(y));", "Duplicate"),
        ("child u(.a(x), y);", "mix"),
        ("always #1 clk < = 0;", "<="),
    ] {
        let Err(error) = parse(&format!("module top;\r\n /*μ*/ {body} endmodule")) else {
            panic!("Accepted {body}")
        };
        assert!(
            error.starts_with("SystemVerilog line 2, column ") && error.contains(reason),
            "{body} => {error}"
        );
    }
    let Err(error) = parse("module top;\r\n /*μ*/ initial $unknown; endmodule") else {
        panic!("Accepted unknown task")
    };
    assert!(
        error.starts_with("SystemVerilog line 2, column 16:"),
        "{error}"
    );
}

#[test]
fn bounds_statement_recursion() {
    let source = format!(
        "module deep; initial {} ; endmodule",
        "forever ".repeat(1_000)
    );
    assert!(parse(&source).is_err_and(|e| e.contains("nesting")));
    assert!(parse(&";".repeat(32_769)).is_err_and(|e| e.contains("tokens")));
    assert!(parse(&" ".repeat(256 * 1024 + 1)).is_err_and(|e| e.contains("KiB")));
}

#[test]
fn lexer_and_time_errors_keep_their_source_location() {
    for (line, reason) in [
        ("/* unfinished", "Unterminated"),
        ("#0.49999999999999999999ps;", "#0"),
        ("#0.1fs;", "fs"),
    ] {
        let Err(error) = parse(&format!("module top; initial\n {line}\nendmodule")) else {
            panic!("Accepted {line}");
        };
        assert!(
            error.starts_with("SystemVerilog line 2, column 2:") && error.contains(reason),
            "{error}"
        );
    }
}

#[test]
fn rounds_at_half_ticks_without_floating_point_loss() -> Result<(), String> {
    let modules = parse("module top; initial #0.5ps; initial #9007199254740993.5ps; endmodule")?;
    let processes = &modules[0].processes;
    assert!(matches!(processes[0].body.op, Op::Delay(1, _)));
    assert!(matches!(
        processes[1].body.op,
        Op::Delay(9_007_199_254_740_994, _)
    ));
    Ok(())
}
