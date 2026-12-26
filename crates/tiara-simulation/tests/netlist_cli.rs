//! Exercise the real executable, without a desktop session or an external simulator.
use serde_json::Value;
use std::{
    io::{self, Write},
    process::{Command, Output, Stdio},
};

const EXE: &str = env!("CARGO_BIN_EXE_tiara-netlist");
const DIVIDER: &str = "Divider\nV1 in 0 DC 12 AC 1\nR1 in out 2k\nR2 out 0 1k\n";

fn pipe(mode: &str, deck: &str) -> io::Result<Output> {
    let mut child = Command::new(EXE)
        .args([mode, "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .ok_or_else(|| io::Error::other("missing stdin"))?
        .write_all(deck.as_bytes())?;
    child.wait_with_output()
}

fn result(output: &Output, mode: &str) -> io::Result<Value> {
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let json: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(json["analysis"], mode);
    Ok(json)
}

#[test]
fn operating_point_reads_a_file_and_an_edited_utf8_stream() -> io::Result<()> {
    let file = Command::new(EXE)
        .args(["op", "tests/fixtures/divider.cir"])
        .output()?;
    let edited = pipe(
        "op",
        &format!(
            "\u{feff}{}.end\n",
            DIVIDER.replace("12", "9").replace('\n', "\r\n")
        ),
    )?;
    for (output, supply) in [(file, 12.), (edited, 9.)] {
        let grid = result(&output, "op")?;
        let rows = grid["rows"]
            .as_array()
            .ok_or_else(|| io::Error::other("missing rows"))?;
        let volts = rows
            .iter()
            .find(|r| r[0] == "out")
            .and_then(|r| r[1].as_f64())
            .unwrap_or(f64::NAN);
        assert!((volts - supply * 1000. / (2000. + 1000.)).abs() < 1e-10);
    }
    Ok(())
}

#[test]
fn authored_sweeps_and_noise_return_labelled_tables() -> io::Result<()> {
    for (mode, card) in [
        ("dc", ".dc V1 0 12 6"),
        ("temp", ".dc TEMP 0 50 25"),
        ("ac", ".ac LIN 3 10 100"),
        ("tran", ".tran 1u 2u"),
        ("noise", ".noise V(out) V1 LIN 3 10 100"),
    ] {
        let output = pipe(mode, &format!("{DIVIDER}{card}\n.end"))?;
        let response = result(&output, mode)?;
        let grid = if mode == "ac" {
            &response["voltages"]
        } else {
            &response
        };
        let rows = grid["rows"]
            .as_array()
            .ok_or_else(|| io::Error::other("missing rows"))?;
        match mode {
            // The editor's AC LIN counts intervals. Transient analysis reports accepted steps.
            "ac" => {
                assert_eq!(rows.len(), 3 + 1);
                for row in rows {
                    let voltage = row[3].as_f64().unwrap_or(f64::NAN);
                    assert!((voltage - 1. / 3.).abs() < 1e-10);
                }
            }
            "tran" => {
                assert!(
                    rows.len() >= 2 && rows.windows(2).all(|p| p[0][0].as_f64() < p[1][0].as_f64())
                );
                let end = rows
                    .last()
                    .and_then(|row| row[0].as_f64())
                    .unwrap_or(f64::NAN);
                assert!((end - 2e-6).abs() < 1e-14);
                assert_eq!(grid["omittedSeconds"], serde_json::json!([]));
            }
            _ => assert_eq!(rows.len(), 3, "{grid}"),
        }
        let cols = grid["columns"]
            .as_array()
            .ok_or_else(|| io::Error::other("missing columns"))?;
        assert!(
            cols.len() >= 2
                && rows
                    .iter()
                    .all(|r| r.as_array().is_some_and(|v| v.len() == cols.len()))
        );
        if mode == "dc" {
            let index = cols
                .iter()
                .position(|v| v == "V(out)")
                .ok_or_else(|| io::Error::other("missing V(out)"))?;
            for row in rows {
                let input = row[0].as_f64().unwrap_or(f64::NAN);
                let actual = row[index].as_f64().unwrap_or(f64::NAN);
                assert!((actual - input / 3.).abs() < 1e-10);
            }
        }
    }
    Ok(())
}

#[test]
fn digital_edges_are_reported_in_picoseconds() -> io::Result<()> {
    let deck = "Clock\nU1 STIM(1,1) $G_DPWR $G_DGND clk IO_STM 0 0 +5ns 1\nU2 BUF $G_DPWR $G_DGND clk y tm IO_STD\n.model tm UGATE TPLHTY=2n TPHLTY=1n\n.tran 1n 10n\n.end";
    let json = result(&pipe("digital", deck)?, "digital")?;
    assert_eq!(json["lanes"][1][0], "y");
    assert_eq!(json["lanes"][1][1][1]["atPs"], (5 + 2) * 1000);
    Ok(())
}

#[test]
fn bad_usage_io_and_solver_errors_never_write_results() -> io::Result<()> {
    for (exit, output) in [
        (2, Command::new(EXE).args(["unknown", "-"]).output()?),
        (2, Command::new(EXE).arg("op").output()?),
        (
            1,
            Command::new(EXE)
                .args(["op", "no-such-file.cir"])
                .output()?,
        ),
        (1, pipe("op", "Bad\n?bad\n.end")?),
        (1, pipe("tran", &format!("{DIVIDER}.end"))?),
    ] {
        assert_eq!(output.status.code(), Some(exit));
        assert!(output.stdout.is_empty() && !output.stderr.is_empty());
    }
    let help = Command::new(EXE).arg("--help").output()?;
    assert!(help.status.success() && help.stderr.is_empty());
    assert!(String::from_utf8_lossy(&help.stdout).contains("Usage:"));
    Ok(())
}
