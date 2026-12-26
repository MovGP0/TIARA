//! Run one analysis of an editable SPICE deck without the desktop runtime.
use serde::Serialize;
use std::{
    env,
    ffi::OsStr,
    fs,
    io::{self, Write},
    path::Path,
    process::ExitCode,
};
use tiara_simulation::{
    digital_solver::timing::Transition,
    editable_netlist::{self, AcTransfer, DcTransfer, Diagnostic, TemperatureRun, TransientRun},
    simulator::Table,
};

const HELP: &str = "Usage: tiara-netlist <analysis> <file.cir|->

Read a UTF-8 SPICE deck from a file or from standard input (-).
Write one JSON result to standard output. The deck supplies sweep settings.

  op       DC node voltages
  dc       DC transfer (.DC)
  temp     Temperature sweep (.DC TEMP)
  ac       AC transfer (.AC)
  tran     Transient (.TRAN)
  noise    Noise spectra (.NOISE)
  digital  Digital transient (STIM and gates, .TRAN)

Exit codes: 0 success, 1 I/O or analysis failure, 2 invalid command line.";

#[derive(Clone, Copy)]
enum Analysis {
    Op,
    Dc,
    Temp,
    Ac,
    Tran,
    Noise,
    Digital,
}

impl Analysis {
    fn parse(name: &OsStr) -> Option<Self> {
        match name.to_str()? {
            "op" => Some(Self::Op),
            "dc" => Some(Self::Dc),
            "temp" => Some(Self::Temp),
            "ac" => Some(Self::Ac),
            "tran" => Some(Self::Tran),
            "noise" => Some(Self::Noise),
            "digital" => Some(Self::Digital),
            _ => None,
        }
    }
}

#[derive(Serialize)]
struct Grid {
    columns: Vec<String>,
    rows: Vec<Vec<f64>>,
}

impl From<Table> for Grid {
    fn from(table: Table) -> Self {
        Self {
            columns: table.columns,
            rows: table.rows,
        }
    }
}

#[derive(Serialize)]
#[serde(
    tag = "analysis",
    rename_all = "lowercase",
    rename_all_fields = "camelCase"
)]
enum Report {
    Op {
        columns: [&'static str; 2],
        rows: Vec<(String, f64)>,
    },
    Dc(Grid),
    Temp(Grid),
    Ac {
        voltages: Grid,
        currents: Option<Grid>,
    },
    Tran {
        #[serde(flatten)]
        grid: Grid,
        omitted_seconds: Vec<f64>,
    },
    Noise {
        source: String,
        probe: String,
        columns: Vec<String>,
        rows: Vec<Vec<Option<f64>>>,
    },
    Digital {
        start_ps: u64,
        end_ps: u64,
        lanes: Vec<(String, Vec<Transition>)>,
    },
}

fn missing(card: &str) -> Diagnostic {
    Diagnostic {
        bytes: 0..0,
        message: format!("Add a {card} directive to specify the analysis settings."),
    }
}

fn solve(analysis: Analysis, text: &str) -> Result<Report, Diagnostic> {
    let compile = || editable_netlist::compile(text);
    match analysis {
        Analysis::Op => {
            let nodes = compile()?.dc_nodal_voltages()?;
            Ok(Report::Op {
                columns: ["node", "volts"],
                rows: nodes.into_iter().map(|n| (n.node, n.volts)).collect(),
            })
        }
        Analysis::Dc => match compile()?.dc_transfer(None)? {
            DcTransfer::Results(grid) => Ok(Report::Dc(grid.into())),
            DcTransfer::ChooseSources(_) => Err(missing(".DC")),
        },
        Analysis::Temp => match compile()?.temperature(None)? {
            TemperatureRun::Results(grid) => Ok(Report::Temp(grid.into())),
            TemperatureRun::Settings => Err(missing(".DC TEMP")),
        },
        Analysis::Ac => match compile()?.ac_transfer(None)? {
            AcTransfer::Results { voltages, currents } => Ok(Report::Ac {
                voltages: voltages.table.into(),
                currents: currents.map(|c| c.table.into()),
            }),
            AcTransfer::Settings => Err(missing(".AC")),
        },
        Analysis::Tran => {
            let (run, omitted_seconds) = compile()?.transient_with_omissions(None)?;
            match run {
                TransientRun::Results(grid) => Ok(Report::Tran {
                    grid: grid.into(),
                    omitted_seconds,
                }),
                TransientRun::Settings => Err(missing(".TRAN")),
            }
        }
        Analysis::Noise => {
            let noise = compile()?.noise()?;
            Ok(Report::Noise {
                source: noise.source,
                probe: noise.probe,
                columns: noise.columns,
                rows: noise.rows,
            })
        }
        Analysis::Digital => {
            let timing = editable_netlist::digital::transient(text, None, false)?;
            Ok(Report::Digital {
                start_ps: timing.start_ps,
                end_ps: timing.end_ps,
                lanes: timing.lanes,
            })
        }
    }
}

fn run(analysis: Analysis, path: &Path) -> Result<(), String> {
    let source = if path == Path::new("-") {
        io::read_to_string(io::stdin().lock())
    } else {
        fs::read_to_string(path)
    }
    .map_err(|error| format!("{}: {error}", path.display()))?;
    let text = source.strip_prefix('\u{feff}').unwrap_or(&source);
    let report = solve(analysis, text).map_err(|error| {
        let line = text
            .bytes()
            .take(error.bytes.start)
            .filter(|b| *b == b'\n')
            .count()
            + 1;
        format!("{}:{line}: {}", path.display(), error.message)
    })?;
    let mut out = io::BufWriter::new(io::stdout().lock());
    serde_json::to_writer(&mut out, &report).map_err(|error| error.to_string())?;
    out.write_all(b"\n")
        .and_then(|()| out.flush())
        .map_err(|error| error.to_string())
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if let [help] = args.as_slice()
        && (help == "-h" || help == "--help")
    {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    if let [name, path] = args.as_slice()
        && let Some(analysis) = Analysis::parse(name)
    {
        return match run(analysis, Path::new(path)) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("tiara-netlist: {error}");
                ExitCode::FAILURE
            }
        };
    }
    eprintln!("{HELP}");
    ExitCode::from(2)
}
