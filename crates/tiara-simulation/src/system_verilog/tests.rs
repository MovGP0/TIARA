use super::{Run, simulate};
use crate::digital_solver::timing::PulseLevel::{
    self, DontCare as X, High, HighImpedance as Z, Low,
};

fn edges(run: &Run, name: &str) -> Vec<(u64, PulseLevel)> {
    run.timing
        .lanes
        .iter()
        .find(|l| l.name == name)
        .map_or_else(Vec::new, |l| {
            run.timing.nets[&l.net]
                .iter()
                .map(|e| (e.at_ps, e.level))
                .collect()
        })
}

#[test]
fn shared_clock_samples_all_registers_before_any_nba_update() -> Result<(), String> {
    let source = r#"
    module ff(input logic clock, data, output logic q);
      always_ff @(posedge clock) q <= data;
    endmodule
    module top;
      timeunit 1ns / 1ps;
      logic clk=0, a=1, b, c;
      ff first(clk,a,b);
      ff second(.q(c),.data(b),.clock(clk));
      always #2.5 clk=~clk;
      initial begin
          @(posedge clk); #1; assert (c === 1'bx);
          @(negedge clk); a=0;
          @(posedge clk); #1; assert (c && !b);
          $display("b=%b, c=%b", b,c);
          $finish;
      end
    endmodule"#;
    let run = simulate(source, "", 20_000)?;
    assert_eq!(edges(&run, "b"), vec![(0, X), (2_500, High), (7_500, Low)]);
    assert_eq!(edges(&run, "c"), vec![(0, X), (7_500, High)]);
    assert_eq!(run.timing.end_ps, 8500);
    assert!(run.report.contains("2 passed, 0 failed"));
    assert!(run.report.contains("b=0, c=1"));
    Ok(())
}

#[test]
fn continuous_delay_rejects_short_pulses_while_nba_keeps_sampled_values() -> Result<(), String> {
    let run = simulate(
        r"module tb;
        logic a=0, saved;
        wire y;
        assign #2 y = a;
        initial begin #3; a=1; saved <= #2 a; #1 a=0; saved <= #2 a; end
    endmodule",
        "tb",
        6_000,
    )?;
    assert_eq!(edges(&run, "y"), vec![(0, Z), (2_000, Low)]);
    assert_eq!(
        edges(&run, "saved"),
        vec![(0, X), (5_000, High), (6_000, Low)]
    );
    Ok(())
}

#[test]
fn four_state_edge_controls_blocking_delays_and_fatal_reports() -> Result<(), String> {
    let run = simulate(
        r#"module tb;
      logic gate=0, seen=0, data;
      always @(posedge gate) seen=~seen;
      initial begin
        #1 gate=1'bz;
        #1 gate=1'b1;
        #1 data = #3 gate;
        assert (seen) else $fatal(1,"expected seen");
        #1 gate=0;
      end
    endmodule"#,
        "",
        10_000,
    )?;
    assert_eq!(
        edges(&run, "seen"),
        vec![(0, Low), (1000, High), (2000, Low)]
    );
    assert_eq!(edges(&run, "data"), vec![(0, X), (6000, High)]);
    assert!(
        run.report.contains("SystemVerilog line 8, column 9:"),
        "{}",
        run.report
    );
    assert!(run.report.contains("expected seen"));
    assert_eq!(run.timing.end_ps, 6_000);
    Ok(())
}

#[test]
fn vector_combination_and_reset_observe_simultaneous_inputs() -> Result<(), String> {
    let run = simulate(
        r"module tb;
       logic clk=0, rst=0;
       logic [1:0] q, inverse;
       always #2 clk=~clk;
       always_ff @(posedge clk or posedge rst)
           if (rst) q <= '0; else q <= q+1;
       always_comb inverse = ~q;
       initial begin #1 rst=1; #2 rst=0; end
    endmodule",
        "",
        14_000,
    )?;
    assert_eq!(
        edges(&run, "inverse[0]"),
        vec![
            (0, X),
            (1_000, High),
            (6_000, Low),
            (10_000, High),
            (14_000, Low)
        ]
    );
    assert_eq!(
        edges(&run, "inverse[1]"),
        vec![(0, X), (1_000, High), (10_000, Low)]
    );
    Ok(())
}

#[test]
fn selected_top_and_children_use_local_time_units_and_independent_state() -> Result<(), String> {
    let source = r#"
    module pulse(output logic a);
        timeunit 10ps;
        initial begin #3 a=1; #3 a=0; end
    endmodule
    module left;
        timeunit 1ns;
        wire x;
        pulse u(.a(x));
        initial begin #31ps; assert (x); #5ps $display("x=%b",x); end
    endmodule
    module right;
        timeunit 1us;
        logic x=0;
        initial #2 x=1;
    endmodule
    "#;
    assert!(simulate(source, "", 100).is_err_and(|e| e.contains("Multiple")));
    assert!(simulate(source, "missing", 100).is_err_and(|e| e.contains("missing")));
    let run = simulate(source, "left", 60)?;
    assert_eq!(edges(&run, "x"), vec![(0, X), (30, High), (60, Low)]);
    assert!(run.report.contains("1 passed, 0 failed"));
    assert!(run.report.contains("x=1"));
    assert_eq!(
        edges(&simulate(source, "right", 2_000_000)?, "x"),
        vec![(0, Low), (2_000_000, High)]
    );
    Ok(())
}

#[test]
fn nonblocking_updates_are_deferred_and_a_nonfatal_assertion_does_not_stop_the_clock()
-> Result<(), String> {
    let source = r#"module tb;
        timeunit 1ns / 10ps;
        logic q=0;
        initial begin
          #1 q<=1;
          assert(!q);
          #1.005 assert(q);
          assert(0) else $error("expected failure");
          #1 q=0;
          $display("sample %d",$time);
        end
    endmodule"#;
    let run = simulate(source, "", 3010)?;
    assert_eq!(edges(&run, "q"), vec![(0, Low), (1000, High), (3010, Low)]);
    assert!(run.report.contains("2 passed, 1 failed"));
    assert!(
        run.report
            .contains("Assertion failed at 2010 ps. expected failure")
    );
    assert!(run.report.contains("sample 3"));
    Ok(())
}

#[test]
fn ambiguous_drives_recursion_dead_code_and_wrong_ports_are_diagnostics() {
    for (source, reason) in [
        (
            "module m; logic a; initial a=0; always #1 a=1; endmodule",
            "Multiple",
        ),
        ("module m; logic a; initial if(0) a=b; endmodule", "b"),
        ("module m; logic a; always_comb #1 a=0; endmodule", "timing"),
        ("module m; logic a; m again(); endmodule", "top"),
        (
            "module m(input logic a); endmodule module t; logic [1:0] z; m d(z); endmodule",
            "Width",
        ),
        ("module m; logic x; always x=~x; endmodule", "limit"),
    ] {
        let run = simulate(source, "", 100);
        assert!(
            run.as_ref().is_err_and(|e| e.contains(reason)),
            "{source}: {run:?}"
        );
    }
}
