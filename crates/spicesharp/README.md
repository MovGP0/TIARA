# SpiceSharp in Rust

This crate ports linear circuit analyses, diodes and bipolar transistors from
[SpiceSharp v3.2.3](https://github.com/SpiceSharp/SpiceSharp/tree/34484fa6c66d636f6983626a0a770f75c0484553)
to Rust. It has no dependency on TIARA or a .NET runtime. The upstream MIT
copyright and permission notice is included in [LICENSE](LICENSE).

Build circuits in Rust using SI units, case-sensitive names and ground node
`"0"`. Each element has a name, positive terminal, negative terminal and
model. Positive current flows from the positive to the negative terminal.
The [crate example](src/lib.rs) sweeps a voltage divider from 0 to 5 V.

```rust
use spicesharp::{Circuit, Element::*, Integration};

fn main() -> Result<(), spicesharp::Error> {
    let circuit = Circuit::new([
        ("V", "in", "0", Voltage(0.0)),
        ("R", "in", "out", Resistor(1_000.0)),
        ("C", "out", "0", Capacitor(1e-6)),
    ])?;
    let mut run = circuit.transient(Integration::Trapezoidal)?;
    for k in 1..=1_000 {
        let t = f64::from(k) * 1e-6;
        let point = run.step(t, &[("V", 5.0)])?;
        println!("{t} {}", point.voltage("out")?);
    }
    Ok(())
}
```

The final sample is one RC time constant after the step, about 3.16 V.
`transient` starts at the DC operating point. `transient_with_ic` starts
from supplied capacitor voltages, diode junction voltages and inductor currents, defaulting the
others to zero. The first interval uses backward Euler. The caller chooses
each time and can use `Waveform::next_breakpoint` to include transitions.
Call `restart()` after a discontinuity to keep charge and flux and restart
with one backward Euler interval. To resume an accepted step on the same
circuit, pass `resume_transient` its absolute time and the capacitor
(voltage, current), inductor (current, voltage) and diode (junction voltage,
displacement current) pairs. For a diode with series resistance, subtract
the series voltage drop from the terminal voltage to get the junction voltage.

## Compatibility and test coverage

The baseline is [SpiceSharpTest at v3.2.3](https://github.com/SpiceSharp/SpiceSharp/tree/v3.2.3/SpiceSharpTest).
The Rust tests use original circuits and expected values derived from circuit
equations. The comparison runner also evaluates selected circuits in C#.

| Upstream behavior | Rust checks | Current boundary |
| --- | --- | --- |
| Circuit binding and validation | [Topology checks](tests/linear.rs) exercise duplicate names, missing ground, floating islands and voltage loops. | Flat circuits. Bias and AC require DC paths. |
| Algebra | [Series RLC](tests/reference.rs) checks branch current and complex node voltages against impedance. | Dense modified nodal analysis with partial pivoting, limited to 2,048 unknowns. No sparse factorization. |
| OP and passive elements | [Bias tests](tests/linear.rs) check an open capacitor, shorted inductor and minimum resistance. | Ideal elements with a resistance floor of 1e-12 ohm. No temperature or geometry models. |
| Independent and controlled sources | [Amplifier tests](tests/reference.rs) check all four controlled source types, forward references, signs and gain. | Current controls require a branch with a current unknown, such as a zero-volt sensor. |
| DC, AC and sweeps | [Sweep tests](tests/linear.rs) cover direction, partial intervals, linear, octave and decade spacing, and AC superposition. | One independent source per DC sweep. AC uses complex peak phasors around the DC bias. |
| Diodes | [Junction tests](tests/diode.rs) check bias, reverse breakdown, AC admittance, series resistance, transient charge and convergence failures. | Unit area at 27 °C. Supports IS, N, RS, CJO, VJ, M, TT, BV and IBV with a fixed parallel conductance of 1 pS. |
| Bipolar transistors | [BJT checks](tests/bipolar.rs) verify all terminal currents, loaded stages, small-signal gain and transient current balance. | NPN and PNP at 27 °C, with unit area. [Dynamic checks](tests/bipolar_dynamics.rs) cover charge, delay, initial voltages and restart. No substrate branch. |
| Transient | [Time-domain tests](tests/transient.rs) check exponential decay, LC energy, initial conditions, variable intervals and retries after a failed step. | Backward Euler and trapezoidal integration. No adaptive step selection or Gear method. |
| Source waveforms | [Waveform tests](tests/waveforms.rs) check pulse transitions, damped sine, piecewise-linear interpolation and invalid parameters. The live comparison includes AM and SFFM. | Explicit sampling. No automatic event scheduler. |

Other upstream families outside this implementation include JFETs
and MOSFETs, switches, coupled inductors,
transmission lines, noise, subcircuits, custom behaviors, parallel groups
and sampler events.

## Bipolar transistors

Use `("Q1", "collector", "emitter", Bipolar("base", model))` in
`Circuit::new`. Set `model.polarity` to `Polarity::Npn` or `Polarity::Pnp`.
`point.bipolar_currents("Q1")` returns the three currents entering the
collector, base and emitter, in that order. `point.current("Q1")` returns
collector current.

The Gummel-Poon model includes IS, BF, BR, NF, NR, VAF, VAR,
IKF, IKR, ISE, ISC, NE and NC. Positive RC, RB and RE add private collector,
base and emitter nodes. RBM defaults to RB. For RBM below RB, the effective
base resistance varies with base charge, or with base current if IRB is
positive. AC uses the resistance at the DC operating point.

The two junctions participate in the same nonlinear solve as diodes.
Attach storage and excess phase with `circuit.with_bipolar_dynamics("Q1", params)?`.
`BipolarDynamics::default()` leaves the transistor memoryless.

| Parameters | Behavior |
| --- | --- |
| CJE, CJC, VJE, VJC, MJE, MJC, FC | Junction charge and differential capacitance. Above FC times the built-in potential, capacitance follows its tangent at that voltage. |
| XCJC | Fraction of collector junction capacitance at the internal base. The rest connects the external base to the internal collector. |
| TF, TR, XTF, VTF, ITF | Forward and reverse transit charge and the dependence of forward transit time on bias. |
| PTF | Excess phase in degrees. AC delays forward gain. Transient analysis uses the two previous transport currents and the time step ratio. |

AC linearizes at the DC operating point. Each transient step includes
charge currents in both the matrix and the reported terminal currents.
`transient` initializes charge and delayed transport from the DC solution.
For an explicit start, call `run.set_bipolar_ic("Q1", vbe, vce)?` before
stepping. Use signed intrinsic voltages. The external base initially shares
the internal base potential.

Clone an accepted `Transient` to checkpoint all junction and delay states.
`restart()` keeps these states and uses backward Euler for one interval.
The scalar `resume_transient` and `transient_point` APIs start BJT history
at zero. A rejected step leaves the last accepted state intact.

## TIARA integration

The [simulation adapter](../tiara-simulation/src/linear.rs) binds parsed
TIARA parts to this crate. It retains schematic node order, source polarity
and the existing result table columns. DC bias and sweeps use TIARA's
finite conductance for a DC inductor. AC passes complex source phasors and
reports magnitude and phase, including voltage-controlled current sources.
TIARA's direct AC path still handles networks with no DC bias path.

The [transient driver](../tiara-simulation/src/dc_solver_fixed_grid.rs)
uses the same linear step for fixed reports, adaptive trials and live
instruments. TIARA selects steps, supplies instantaneous drives and handles
initial conditions and one-sided discontinuities. Gear integration and
nonlinear circuits use TIARA's existing solvers. TIARA also keeps its own
semantics for resistors below the library minimum and nonpositive passives.

## Reproduce the checks

From the TIARA workspace root, run the analytical tests with Rust alone.

```sh
cargo test --locked -p spicesharp -p tiara-simulation
cargo test --locked -p tiara-desktop --features ipc-tests --lib ipc_linear_analysis
```

One additional test requires PowerShell 7.3+, the .NET 10 SDK and access
to NuGet on first restore. Run it from the same directory.

```powershell
pwsh -NoProfile -File crates/spicesharp/validation/Compare.ps1
```

[Program.cs](validation/Program.cs) runs the pinned SpiceSharp 3.2.3 package
and writes fresh output under `.temp/spicesharp-dotnet`. The
[Rust comparison](tests/reference.rs) checks all five fields of each row,
including the independent variable where present. It rejects missing and
extra rows. The tolerance per field is `1e-13 + 1e-10 * abs(reference)`.

| Circuit or signal | Rows |
| --- | ---: |
| Controlled-source amplifier at its 9 V bias | 1 |
| Amplifier swept from −5 V to +5 V in 10 mV increments | 1,001 |
| Series RLC response from 1 Hz to 10 MHz at 2 V and 30° | 71 |
| Sine-driven RLC network, 256 steps per integration method | 512 |
| Sine, pulse, piecewise-linear, AM and SFFM at common sample times | 128 |
| Diode with series resistance and charge at four DC bias points | 4 |
| Diode small-signal response at three frequencies per bias | 12 |
| NPN and PNP at five bias points each, DC and AC with four resistance configurations | 80 |
| Dynamic NPN and PNP at four frequencies and two collector biases | 16 |
| Sine-driven transistors with split capacitance and excess phase, both integration methods | 128 |
| Initial junction voltages and restarts across the depletion knee | 4 |
| **Total** | **1,957** |
