# tiara-spice

TIARA Spice is a standalone Rust solver. Use `tiara-spice` in Cargo and
`tiara_spice` in Rust imports. Its linear circuit analyses, diodes, bipolar
transistors, JFETs and Level 1–3 MOSFETs are based on
[SpiceSharp v3.2.3](https://github.com/SpiceSharp/SpiceSharp/tree/34484fa6c66d636f6983626a0a770f75c0484553).
The solver runs independently of the TIARA app and .NET. The upstream MIT
copyright and permission notice is included in [LICENSE](LICENSE).

Build circuits in Rust using SI units, case-sensitive names and ground node
`"0"`. Each element has a name, positive terminal, negative terminal and
model. Positive current flows from the positive to the negative terminal.
The [crate example](src/lib.rs) sweeps a voltage divider from 0 to 5 V.

```rust
use tiara_spice::{Circuit, Element::*, Integration};

fn main() -> Result<(), tiara_spice::Error> {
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

The Rust tests use circuit equations, terminal current balance, numerical
derivatives and independent circuits to determine expected behavior.
[SpiceSharpTest at v3.2.3](https://github.com/SpiceSharp/SpiceSharp/tree/v3.2.3/SpiceSharpTest)
informs coverage. The C# runner checks compatibility on selected cases.
When the two runtimes disagree, investigate the device equations first.

| Upstream behavior | Rust checks | Current boundary |
| --- | --- | --- |
| Circuit binding and validation | [Topology checks](tests/linear.rs) exercise duplicate names, missing ground, floating islands and voltage loops. | Biased circuits require DC paths. At nonzero frequency a linear circuit with zero DC drives can use the dynamic topology even if its DC solution is nonunique. |
| Subcircuits and parameters | [Hierarchy tests](tests/hierarchy.rs) cover pin maps, scoped controls, nested parameter overrides and transient history. [Typed parameter tests](tests/parameters.rs) check defaults, aliases and explicit assignments. | Definitions share one solver by default. Each instance has its own local nodes and model bindings. |
| Local solvers | [Pin and ordering tests](tests/local.rs) cover aliases, temporary branches, independent reuse and failures. [Device tests](tests/local_devices.rs) check nonlinear charge and differential noise. | [Select individual instances](#local-subcircuit-solvers) for sparse reduction. Each needs an equivalent at its pins. |
| Custom models | [Behavior tests](tests/behavior.rs) check nonlinear operating points, complex admittance, transient steps, noise and invalid device responses. | A terminal behavior supplies current and slope. Compose multi-pin networks with definitions and use native charge-storage devices for transient history. |
| Parallel groups | [Worker tests](tests/parallel.rs) check concurrent callbacks, deterministic errors, sparse diode loads and shared matrix entries. [Overlapping simulations](tests/concurrent.rs) check parameter isolation, switch hysteresis and rejected steps. | [Parallel loading](#parallel-component-groups) is opt-in. The matrix solver and accepted history updates stay serial within each run. |
| Algebra | [Series RLC and a 2,048-section RC ladder](tests/reference.rs) check real and complex responses. [A star network](tests/sparse.rs) checks fill and ordering reuse. | [Sparse modified nodal analysis](#sparse-modified-nodal-analysis) supports up to 65,536 unknowns. [Pivoting tests](tests/pivoting.rs) cover optional relative and absolute thresholds via `Circuit::with_pivoting`. |
| OP and passive elements | [Bias tests](tests/linear.rs) check an open capacitor, shorted inductor and zero-ohm regularization. [Low resistance tests](tests/low_resistance.rs) cover branch currents, sweeps and thermal noise. | Low-resistance leads use a private branch current when they are at most 1 nΩ or over a million times smaller than a neighboring resistor. The output resistance of an ideal current source counts as infinite. Grounded shunts use their conductance when representable. Only a zero-ohm resistor uses the 1 pΩ numerical short. The caller supplies effective component values. The Netlist Editor evaluates local passive temperatures and scale before constructing the circuit. |
| Independent and controlled sources | [Amplifier tests](tests/reference.rs) check all four controlled source types, forward references, signs and gain. | Current controls require a branch with a current unknown, such as a zero-volt sensor. |
| DC, AC and sweeps | [Sweep tests](tests/linear.rs) cover direction, partial intervals, linear, octave and decade spacing, and AC superposition. | `Circuit::dc` sweeps one independent source. [Mixed DC points](tests/bias.rs) use `Circuit::op_at` with `DcOverride::Source` and `DcOverride::Resistance`. Pass effective ohms (at least 1 pΩ) and reuse the last accepted switch states within a sweep. Start each outer curve with `None`. AC uses complex peak phasors around the DC bias. |
| Controlled switches | [Switch tests](tests/switch.rs) cover signed sensors, forward references, memory, feedback, rejected steps and charge balance. | Hard thresholds, finite resistances, nonnegative hysteresis and independent voltage-source sensors. |
| Diodes | [Junction tests](tests/diode.rs) check bias, reverse breakdown, AC admittance, series resistance, transient charge and convergence failures. | Unit area with a numerical shunt of 1 pS. [Temperature tests](tests/diode_temperature.rs) cover IS, N, RS, CJO, VJ, BV and IBV. TT is constant. |
| Bipolar transistors | [BJT checks](tests/bipolar.rs) verify all terminal currents, loaded stages, small-signal gain and transient current balance. | NPN and PNP at the [device temperature](#bipolar-temperature), with unit area. [Dynamic checks](tests/bipolar_dynamics.rs) cover charge, delay, initial voltages and restart. [Substrate checks](tests/bipolar_substrate.rs) cover bias, frequency response, stored charge and floating nodes. |
| Level 1 MOSFETs | [DC tests](tests/mos1.rs) check both polarities, body bias, leakage, a loaded inverter, geometry and reversal. [Dynamic tests](tests/mos1_dynamics.rs) check four-port gain, charge and history. | Four terminals at the [device temperature](tests/mos1_temperature.rs). Explicit parameters, Meyer gate capacitances and bottom and sidewall junction storage. |
| [Level 2 MOSFETs](#level-2-mosfets) | [Channel tests](tests/mos2.rs) cover charge sharing, velocity saturation, weak inversion, four-terminal slopes, initial charge and noise. [Process tests](tests/mos2_parameters.rs) cover substrate doping and temperature. | Both the Rust API and the [Netlist Editor](../tiara-simulation/tests/edited_mos2.rs) accept explicit or process-derived parameters. |
| [Level 3 MOSFETs](#level-3-mosfets) | [Channel tests](tests/mos3.rs) cover threshold feedback, gate mobility, velocity and length corrections, AC terminal slopes and noise. [Process tests](tests/mos3_parameters.rs) cover substrate, temperature and mask corrections. | The Rust API and [Netlist Editor](../tiara-simulation/tests/edited_mos3.rs) support the Spice3f5 and NgSpice variants of SpiceSharp 3.2.3. |
| [Noise](tests/noise.rs) | `Circuit::noise(input, positive, negative)?.at(hz)?` returns signed complex unit transfer, output V/√Hz, optional input V/√Hz or A/√Hz, and individual source densities. Tests derive expected values from thermal equilibrium, current balance and circuit impedances. | One-sided white resistor and frozen switch noise defaults to 27 °C. [Per-sweep resistor temperature tests](tests/resistor_temperature.rs) check local Johnson noise at fixed gain. `NoiseAnalysis::set_resistor_temperature` takes kelvin and expects the resistance to be evaluated at that temperature. Diode junction and series resistance at equilibrium or N=1 diffusion bias. The [diode](tests/diode_flicker.rs) and [JFET](tests/jfet_noise.rs) models accept KF and AF. The [Level 1 MOSFET](tests/mos1_noise.rs) includes channel, body junction, lead and [flicker noise](tests/mos1_flicker.rs). The [bipolar model](tests/bipolar_noise.rs) resolves intrinsic carrier, lead and [base flicker](tests/bipolar_flicker.rs) sources. Avalanche noise is unsupported. Input referral is undefined at zero gain. |
| Junction FETs | [DC tests](tests/jfet.rs) cover conduction in both directions, leakage and internal resistances. [Dynamic tests](tests/jfet_dynamics.rs) check gain, charge, initial conditions, retries and restarts. | N and P channels at the [device temperature](tests/jfet_temperature.rs). Channel, gate diffusion, flicker and lead resistance noise. |
| Transient | [Time-domain tests](tests/transient.rs) check exponential decay, LC energy, initial conditions, variable intervals and retries after a failed step. | Backward Euler, trapezoidal and [variable-step Gear 1–6](#transient-stepping). Gear tracks scalar storage, the intrinsic JFET gate junctions, all four bipolar charge branches and the five charge branches of each MOSFET. |
| Coupled inductors | [Winding tests](tests/coupling.rs) check reciprocity, reflected power, initial flux, ramp response and passive magnetic energy. | Linear inductors with signed coupling and ideal limits. No saturation or hysteretic cores. |
| Lossless transmission lines | [Port tests](tests/line.rs) check both currents, phase, power conservation, open and short terminations, prehistory and interpolation. | Positive constant impedance and one-way delay. No frequency-dependent loss or dispersion. |
| [Coupled transmission lines](#coupled-transmission-lines) | [Modal tests](src/cpl.rs) check passivity and energy. [Editor tests](../tiara-simulation/tests/edited_cpl.rs) check delay, termination, crosstalk and reflections. | Lossless P cards with one to eight conductors, separate returns and a local CPL model. |
| Distributed RLGC lines | [Circuit tests](tests/rlgc.rs) check both port currents, loss, delay, transfer matrices, resonance and cascading. | DC and AC for passive uniform lines. [Thermal noise](tests/rlgc_noise.rs) includes both ports. Transients support finite-speed propagation with dispersion, distortionless waves, [RC and LG diffusion](#diffusive-transients), static RG and lumped series RL or shunt GC. |
| Source waveforms | [Waveform tests](tests/waveforms.rs) check pulse transitions, damped sine, piecewise-linear interpolation and invalid parameters. The live comparison includes AM and SFFM. | Manual sampling or automatic subdivision at source corners, with optional adaptive error control. |
| Simulation events and samplers | [Lifecycle tests](tests/simulation.rs) cover mask bits, execution order, repeats, reruns, independent sampling and adaptive rejection. | A synchronous Rust callback receives borrowed data. The live comparison checks the event sequence, times and voltages against SpiceSharp 3.2.3. |

## Reuse a circuit definition

A definition lists external pins in connection order. Node `"0"` is global.
Use a different name for a return pin that can float. Every other node stays
inside its instance unless a pin maps it to an enclosing net.

```rust
use tiara_spice::{Definition, Element::*, Error};

fn main() -> Result<(), Error> {
    let mut divider = Definition::new(["input", "return"]);
    divider.parameters.declare("load", 1000.)?;
    divider.add("feed", "input", "tap", Resistor(1000.));
    divider.parametric("shunt", "tap", "return", |params| {
        Ok(Resistor(params.real("load")?))
    });

    let mut board = Definition::new([]);
    board.add("V", "rail", "0", Voltage(6.));
    board.instance("A", &divider, ["rail", "0"], []);
    board.instance("B", &divider, ["rail", "0"], [("load", 2000.0.into())]);
    let flat = board.expand()?;
    let circuit = flat.circuit()?;
    let point = circuit.op()?;
    assert!((point.voltage(flat.node(&["A", "tap"])?)? - 3.).abs() < 1e-12);
    assert!((point.voltage(flat.node(&["B", "tap"])?)? - 4.).abs() < 1e-12);
    assert!((point.current(flat.component(&["B", "feed"])?)? - 0.002).abs() < 1e-12);
    Ok(())
}
```

`instance` snapshots its child. Later edits affect future instances.
`expand_with` applies top-level overrides to a new snapshot. Use
`Argument::Parent("load")` to forward a setting to a child or device.
Real, integer, flag and text parameters keep their declared types.
Parameter lookup ignores ASCII case. Aliases refer to one value, and
`given` distinguishes explicit assignments from defaults.

Pass raw name segments to `node` and `component`. The resulting names work
with the existing sweep, measurement and initial-condition APIs. Names use
`/` between segments and escape literal `~` and `/` as `~0` and `~1`.
Current controls resolve within the device's own scope, including forward
references. Expansion accepts up to 64 nested levels and 262,144 entities
including instances. The numerical solver's own limits still apply.

## Local subcircuit solvers

Use the expanded board above to solve each divider internally. Read the
private tap and feed current through the same paths used for a shared solve.

```rust
let circuit = flat.circuit_with_local_solvers(&[&["A"], &["B"]])?;
let point = circuit.op()?;
assert!((point.voltage(flat.node(&["A", "tap"])?)? - 3.).abs() < 1e-12);
assert!((point.current(flat.component(&["B", "feed"])?)? - 0.002).abs() < 1e-12);
let next = circuit.op_with(&[("V", 3.)])?;
assert!((next.voltage(flat.node(&["A", "tap"])?)? - 1.5).abs() < 1e-12);
assert_eq!(circuit.local_solver_stats().reuses, 2);
```

For a nested instance, pass the path as separate segments, for example
`&["A", "cell"]`. Select both levels to reduce the cell into A and then
A into the root. Unselected descendants share the nearest enclosing solver.
An empty list keeps the default behavior.

The solver eliminates each instance's internal voltages and branch currents
first. Its remaining pin equations contribute to the parent. After solving
the root, back substitution recovers every internal reading. All blocks
use one sparse matrix, so the circuit-wide size and fill limits still apply.
Each block checks and reuses its own pivot order, separately for forward
and transposed noise solves. Numerical values are recomputed at every step.
`local_solver_stats()` counts nonempty internal blocks across successful
solves. A cell containing only a resistor across its pins contributes
directly without a local factorization.

An ideal voltage source directly across two pins needs the external circuit
to determine its current. A voltage hold at a transient discontinuity can
have the same constraint. If the internal block cannot be factored, the
solve returns `Error::NoEquivalent` with the instance path. Leave that
instance in its enclosing solver or include a physical series impedance.

## Parallel component groups

Select groups when binding a circuit. For example, the following uses both
divider instances from the example above in one group. The node names and
current directions stay the same.

```rust
let members = flat.components(&["A"])?.into_iter().chain(flat.components(&["B"])?);
let circuit = flat.circuit()?.with_parallel_group("dividers", members, 2)?;
let point = circuit.op()?;
```

For a flat circuit, supply an array of device names instead. Group members
may be interleaved with other devices. Each device can belong to one group.
Choose a worker limit from 1 through 64. One selects serial execution.
Groups share one Rayon pool per circuit, sized for the largest requested
limit and capped by group membership. The default serial path creates no pool.

Workers compute device contributions privately. Each batch contains at most
2,048 devices. The solver applies additions in circuit order, preserving the
order of floating-point sums even when several devices share a node. Custom
callbacks must be thread-safe and repeatable. A failing batch can evaluate
other devices before reporting the same first error as a serial run.

Each transient run owns its capacitor, switch and trial state. Sharing a
circuit between runs also shares the pool and any cached matrix ordering.
For small groups, scheduling and buffering can cost more than serial loading.

## Bind a custom device

Use `Definition::native_model` for a named factory that constructs a built-in
element. `Definition::model` creates a [two-terminal behavior](src/behavior.rs)
per device. Register its defaults and factory, then use `device` to select the
local model and override its settings. The factory can inspect resolved
terminals, the qualified component name, model settings and enclosing
instance settings. Expansion runs the factory once. The resulting device
can participate in repeated analyses.

Implement `Behavior::bias` with the current from positive to negative and
its derivative in siemens. Newton steps use the tangent at the trial voltage.
An optional `limit` hook bounds steps. AC uses the slope at the solved DC
bias unless `admittance` supplies a frequency-dependent value. Transient
steps use the memoryless current law. For noise, return an independent
parallel current density in A/√Hz, or explicitly return zero for a noiseless
device. Without a noise model the analysis reports the device by name.
See the [power-law load and frequency-dependent examples](tests/behavior.rs).

## Sparse modified nodal analysis

The solver counts node voltages, branch currents and internal model variables.
Ground is excluded. It uses dense rows through 127 unknowns. Starting at 128,
it stamps only nonzero coefficients and tracks the rows containing each column.
The sparse limit is 65,536 unknowns and 2,097,152 stored coefficients, including
fill created during elimination. Exceeding either returns `Error::TooLarge` or
`Error::SparseFill`. Auxiliary dense systems such as coupling groups retain
their separate 2,048-unknown limit.

The [ordering code](src/matrix/sparse/order.rs) estimates fill with the product
of the off-diagonal row and column counts. For a missing diagonal it uses
column degree. TIARA retains its own pivot policy. The largest magnitude in
the chosen column wins by default, with diagonal preference on a tie.
`PIVREL` enables scaled row selection and `PIVTOL` sets an absolute floor.
The exact pivot sequence can differ from SpiceSharp 3.2.3.

Repeated solves check the entire nonzero pattern and each numerical pivot.
A pattern change starts a fresh ordering. If a pivot changes, the solver
reorders the remaining equations. Forward and transposed noise solves keep
separate orders. Numeric factors and right-hand sides belong to one solve.
Pass a cloned `MatrixExecution` to `Circuit::with_matrix_execution` and read
`sparse_stats()` for successful solves, complete order reuses and cumulative
fill. Both settings of the dense row compiler enable sparse order reuse.

## Sample a transient at selected times

Use `Simulation` to stream events from an operating point, DC sweep, AC sweep,
noise analysis or transient. Each sampler has its own schedule. For example,
these two instruments both read the divider at 2 ms. The callback keeps just
the requested voltages, even though the simulation also takes intermediate steps.

```rust
use tiara_spice::{Analysis, Circuit, Control, Element::*, EventKind, Integration,
    Sampler, Simulation, TimeSweep, Waveform};

fn main() -> Result<(), tiara_spice::Error> {
    let circuit = Circuit::new([
        ("V", "in", "0", Voltage(0.)),
        ("R1", "in", "out", Resistor(1e3)),
        ("R2", "out", "0", Resistor(1e3)),
    ])?;
    let ramp = Waveform::pwl([(0., 0.), (4e-3, 4.)])?;
    let config = TimeSweep {
        sources: &[("V", &ramp)],
        samplers: &[Sampler::new(&[1e-3, 2e-3]), Sampler::new(&[2e-3, 4e-3])],
        ..TimeSweep::new(Integration::Trapezoidal, 4e-3, 0.3e-3)
    };
    let mut simulation = Simulation::new(&circuit, Analysis::Transient(config));
    let mut readings = Vec::new();
    simulation.run(0, |event| {
        if let EventKind::Sample { sampler, time, point } = event.kind {
            readings.push((sampler, time, point.voltage("out")?));
        }
        Ok(Control::Continue)
    })?;
    assert_eq!(readings.len(), 4);
    assert!((readings[1].2 - 1.).abs() < 1e-12);
    Ok(())
}
```

The sampler index follows declaration order. Supply finite, nondecreasing
times in seconds. Each sampler coalesces targets within its own `min_delta`
(default 1 ps) of the accepted time. The solver shortens its step to reach
the next target. A callback reports the actual accepted time. The waveform
values at zero seed both the operating point and the stored charge and flux.
At later discontinuities the scheduler reports the left limit.

### Filter exports and rerun

The mask controls delivery. With mask `0`, only independent samplers report.
Use `mask::EXPORTS` for all ordinary data, `mask::ACTIONS` for lifecycle
notifications or `u32::MAX` for both. Combine flags with `|`.

| Analysis | Bit 1 | Bit 2 | Bit 4 |
| --- | --- | --- | --- |
| Operating point | Bias | | |
| DC | Each sweep point | | |
| AC | Bias | Each small-signal solution | |
| Noise | Bias | Unit input response | Noise at the same frequency |
| Transient | Initial bias | Accepted steps from `start` through `stop` | |

For a transient, sampling precedes the ordinary export at the same time.
The `start` filter only affects ordinary transient exports. Adaptive runs
report both accepted half steps and discard rejected trials.

Use `Action::BeforeExecute as u32` and `Action::AfterExecute as u32` to
observe each pass. Return `Control::Bias` at the former to change sources
or resistances for a single operating-point pass. Request `Control::Repeat`
at the latter to execute again within the same run. Device temperatures are
already part of the bound models, so the two temperature events mark where
that stage occurs. A callback error stops delivery immediately.

After validation, `rerun` skips setup and validation and increments the run
number. Both repeat and rerun reset the sweep, numerical history and sampler
positions. The counters `event.run` and `event.pass` start at zero.

## Diode temperature and reverse breakdown

Set `DiodeTemperature::nominal` to the model measured at its `kelvin`
temperature (default 300.15 K). Call `at(kelvin)` on the original law
for each sample and pass its result to `Element::Diode`. For a ratio
`r = T / TNOM` and `VT = kT/q`, the multiplier on IS is
`r^(XTI/N) × exp((r−1) EG / (N VT))`. The defaults are XTI = 3 and
EG = 1.11 eV. The temperature law adjusts RS, BV, CJO and VJ using
the [default SPICE conventions](https://github.com/ngspice/ngspice/blob/master/src/spicelib/devices/dio/diotemp.c).
Thermal noise uses the same absolute temperature as the junction.

The reverse branch is `−IBV × exp(−(V + BV)/(N VT))`. It joins
`IS × expm1(V/(N VT))` at the more negative intersection. A model
without a consistent intersection between −BV and zero is rejected.
IBV refers to transport at the junction. Terminal current includes
the 1 pS shunt and terminal voltage includes the series drop.
Diffusion charge uses TT times carrier current. Its voltage derivative
uses the carrier slope, excluding the parallel numerical conductance.

## Transient stepping

For one requested interval use `step` or `step_waveforms`. The caller supplies
every intermediate time, including source corners. For automatic subdivision,
choose `advance_waveforms` with a maximum step or `advance_adaptive` with an
additional local error target. All times are absolute seconds except the
maximum step, which is an interval.

This circuit receives a 1 V triangular pulse entirely between two reports.
The capacitor charges briefly and then discharges through the resistor.

```rust
use tiara_spice::{Circuit, Element::*, Integration, TransientAccuracy, Waveform};

fn main() -> Result<(), tiara_spice::Error> {
    let circuit = Circuit::new([
        ("V1", "in", "0", Voltage(0.)),
        ("R1", "in", "out", Resistor(1e3)),
        ("C1", "out", "0", Capacitor(1e-6)),
    ])?;
    let pulse = Waveform::pwl([
        (0., 0.), (1e-3, 0.), (1.1e-3, 1.), (1.2e-3, 0.),
    ])?;
    let mut run = circuit.transient(Integration::Gear(2))?;
    let sample = run.advance_adaptive(
        2e-3, 2e-3, &[("V1", &pulse)], TransientAccuracy::default(),
    )?;
    println!("{} V after {} steps", sample.point.voltage("out")?, sample.accepted_steps);
    Ok(())
}
```

At 2 ms the exact voltage is `10 × exp(−1) × (exp(0.1) − 1)²` V, about
40.69 mV. A single manual step at 2 ms would sample a zero input and miss
the pulse entirely.

The automatic methods take the left limit at a jump and restart integration
after a corner. An ideal voltage jump across a capacitor or current jump
through an isolated inductor requires an impulse. The scheduler checks
passive source loops and cutsets for these conflicts. Use finite rise and
fall times for directly driven storage. Choose a step limit that resolves
fast internal modes and fits within the shortest transmission delay.
Use the same waveform bindings across calls and call `restart` when changing
them. A failed advance leaves the original state and `time()` unchanged.

The adaptive method compares one full trial with two half steps. It accepts
the half steps only when every node voltage and branch current agrees within
`absolute + relative × max(|coarse|, |fine|)`. Defaults are 1 nV, 1 pA and
a relative fraction of 10⁻⁵. These control local differences. Check the
accumulated error by repeating with tighter limits. `rejected_trials` counts
discarded comparisons. Each advance allows at most one million trials.

Gear uses the most recent accepted interval lengths and steps up from order
one. Order can drop after a short step. Clone the transient to retain all
history. A single restored point starts Gear at order one. Tests check
[irregular polynomial derivatives](tests/gear.rs), [mutual flux and network
dynamics](tests/gear_networks.rs), [corner scheduling](tests/waveform_schedule.rs)
and [error rejection](tests/adaptive.rs).

For transistors, Gear differentiates accepted charge histories at their
actual times. The [JFET tests](tests/gear_jfet.rs) check both gate junctions.
The [bipolar tests](tests/gear_bipolar.rs) separate internal and external
base charge, substrate charge and transport delay. Delay uses elapsed time
even when the integration formula changes order.

Level 1–3 MOSFETs retain intervals of charge change. Returning to the same
bias can leave a nonzero sum of Meyer gate charge increments. The
[closed bias loop](tests/gear_mos1.rs) checks the implied currents against
backward differences of the increments. This tests the chosen capacitance
model and does not establish charge conservation over arbitrary bias loops.

The [adaptive discharge test](tests/gear_transistor_adaptive.rs) compares
all three families with circuit equations after rejected trials. Two nodes
follow ordinary exponential decay. For the JFET, with voltage normalized
to a 1 V junction potential, `C(v) = C₀ / √(1 − v)`. Starting at −3 V,
`z = exp(−t / (R C₀)) / 3` gives `v = 1 − ((1 + z) / (1 − z))²`.
Reverse the signs for the opposite polarity.

## Lossless transmission lines

`Element::Line(TransmissionLine { far: ["out", "return"], impedance: 50., delay: 2e-9 })`
takes its near terminals from the ordinary device tuple. `Point::line_currents`
returns both currents positive into the line. Measure voltages relative to
the negative terminal at each port. Each side needs a common-mode reference.

The branch equations use `V₁ − Z₀I₁ = exp(−jω TD) (V₂ + Z₀I₂)` and its
reverse. They reduce to equal port voltages and opposite currents at DC.
The time-domain right-hand side is the wave sent from the other end one
delay earlier. `Circuit::transient` initializes both waves from DC and
`transient_with_ic` starts with zero waves. Clone a transient to preserve
its history. Supply continuous samples to `Transient::step` at source
corners, with steps no larger than the shortest delay.

For externally scheduled jumps, keep a `LineHistory` per line. Record both
sides at the same time and use `next_event` to split later steps. Bind
`incoming` waves with `Circuit::with_line_inputs` for each trial, then commit
`Point::outgoing_waves` only on acceptance. The TIARA editor supplies this
scheduler. It handles hidden wavefronts between displayed samples.

## Coupled transmission lines

The [Netlist Editor example](https://github.com/MovGP0/TIARA/wiki/Netlist-editor#measure-crosstalk-between-two-traces)
uses the P instance and CPL matrix notation from the
[ngspice manual, section 6.4.2](https://ngspice.sourceforge.io/docs/ngspice-46-manual.pdf#page=128).
TIARA supports the lossless case for DC, AC and transient analysis. Omit
R and G or supply zeros. Nonzero loss is diagnosed at the coefficient.
Use one consistent length unit for LENGTH, instance LEN, H/unit and F/unit.

`tiara_spice::cpl::modes(&l, &c, length)` takes the upper triangles of
symmetric positive definite matrices, packed row by row. For three
conductors the order is 11, 12, 13, 22, 23, 33. C is a Maxwell capacitance
matrix with signed mutual terms. Neither matrix needs to share eigenvectors
with the other. The returned modes have characteristic impedances in ohms,
one-way delays in seconds and rows of a voltage transformation W.

At each end measure conductor voltages relative to that end's return.
The [adapter](../tiara-simulation/src/dc_solver_line/ports.rs) connects
the secondaries of ideal transformers in series to form each modal voltage
`W V`. Their primary currents add to `Wᵀ I_mode`, preserving port power.
Each mode uses its own lossless line history and arrival times. Only
physical terminals appear in editor results.

For a symmetric pair, the in-phase mode uses L11 + L12 and C11 + C12.
The opposite-phase mode uses L11 − L12 and C11 − C12. For each mode the
delay is length × √(LC) and the impedance is √(L/C). With zero off-diagonal
entries the conductors behave like separate T lines.

## Distributed transmission lines

The [Netlist Editor examples](https://github.com/MovGP0/TIARA/wiki/Distributed-transmission-lines)
show how to measure polarity, impedance, phase and first arrivals with
T, O/LTRA and Y/TXL cards. Both decks also run in `tiara-netlist`.

`Element::DistributedLine(["out", "return"], model)` uses the same differential
ports and current signs as the ideal line. Supply a positive length and
nonnegative per-unit-length `Rlgc` coefficients in consistent units. At least
one coefficient must be positive. For example, 5 Ω/m, 250 nH/m, 2 mS/m and
100 pF/m give a 50 Ω distortionless line with delay 5 ns/m and attenuation
0.1 Np/m. With a matched load, each metre multiplies voltage by exp(−0.1).

For length ℓ, let z = (R + jωL)ℓ, y = (G + jωC)ℓ and θ = √(zy).
At DC set ω to zero. The equations for both ports are equivalent to

```text
V₁ = cosh(θ) V₂ − z sinhc(θ) I₂
I₁ = y sinhc(θ) V₂ − cosh(θ) I₂
```

Here sinhc(θ) = sinh(θ)/θ with limit 1 at zero. The solver uses sums
and differences of the two ports for weak attenuation, including the
pure series and shunt limits. Above one neper it uses attenuated traveling
waves to avoid growing exponentials and preserve weak transmission.
For noise analysis the line has a uniform ambient temperature T. Each
lossy line reports one output contribution in V/√Hz. The two ports are
correlated. For branch equations `A V + B I = e`, the one-sided source
covariance is `−2 k T (A B† + B A†)`, where † denotes conjugate transpose.
The solver projects this covariance through the two adjoint branch
coefficients. In the weak-loss case it integrates the squared even and
odd field profiles to retain small losses in reactive lines. In the
traveling-wave case it includes the cross term from the complex wave
impedance. An ideal line or a distributed line with zero R and G
contributes no thermal noise.

When L and C are positive and R/L = G/C, `Rlgc::distortionless` returns
a constant wave impedance √(L/C), delay ℓ√(LC) and amplitude ratio
exp(−ℓ√(RG)). Native transient stepping uses the same accepted wave
history as the lossless line. For an external scheduler, supply unscaled
waves to `with_line_inputs`. The solver applies the ratio exactly once at
each arrival. A reflection returning to its origin has therefore experienced
two passes of attenuation. [Time-domain tests](tests/rlgc_transient.rs)
cover bidirectional drive, rejected trials, reflections and startup.
For lines with no L or C, each step uses the full static RG two-port.
With no shunt path, a series RL line stores flux LℓI₁. With no series
impedance, a shunt GC line stores charge CℓV₁. These exact limits require
no propagation queue. Both currents point into the line and port voltages
use independent returns. Use the line name for initial current or voltage.
For an external integration step, the history offset is the inductive
voltage or capacitive current offset, excluding the ohmic contribution.
[Transient tests](tests/rlgc_lumped.rs) check energy balance, startup,
restart and variable steps.

### Dispersive transients

The [distributed line validation tests](tests/distributed_validation.rs)
compare cumulative energy loss with a spectral calculation and check both
ports against independent DC and sinusoidal solutions.

With positive L and C and unequal R/L and G/C, a step first arrives at
T = ℓ√(LC). Its leading amplitude is multiplied by exp(−T(R/L + G/C)/2).
The signal behind that front depends on the entire history. In units of T,
let a = TR/L, b = TG/C and s be the dimensionless Laplace variable. The
propagation factor H is exp(−√((s+a)(s+b))). Choosing the smaller of the
normalized impedance and admittance gives K = √((s+min(a,b))/(s+max(a,b))).
Each port uses the local K response and the other port's H and HK responses.
The solver removes DC bias, integrates the continuous tails against linear
segments and includes the current segment's unknown endpoint in the matrix.

Use `transient` for constant DC prehistory or `transient_with_ic` for an
initially empty line. `advance_waveforms` and `advance_adaptive` schedule
the arrivals and return the left limit at jumps. With manual stepping,
use `line_boundary` to bound each step and call `restart` at corners.
Call `settle_lines` with the new source values at a source jump, at a
`line_jump` or to launch a nonzero initial excitation into an empty line.
Clone the transient to checkpoint its history.

For a caller-managed grid, initialize `Circuit::dispersive_history`
from the same circuit's bias or pass `None` for empty lines. Cap each
trial at `DispersiveHistory::boundary` and bind the rebuilt circuit with
`with_dispersive_inputs`. Use `transient_trial` for the left limit and
`accept` only on successful steps. At a jump, bind again at the accepted
time, hold stored charges and fluxes, and accept the right-limit solution.
[External scheduling tests](tests/external_dispersion.rs) check attenuation,
retries, independent returns and rejection of stale or unrelated results.

[Propagation tests](tests/dispersion.rs) compare both voltages with the
analytical two-port transform, check the first and reflected wavefronts
and verify stored charge and flux. On finite-speed dispersive lines, both
waveform schedulers bisect detected switch crossings with the old topology
and settle the new topology at the same time. Choose a step short enough
to separate successive crossings of each control. A manual `step` refuses
an unresolved crossing. Use `settle_lines` at known jumps. The
[switch tests](tests/dispersive_switch.rs) check both reflected fronts,
signed sensing current, hysteresis, charge continuity and rollback.
At a finite-speed front, a diode with depletion capacitance or transit
time retains its intrinsic junction voltage. Its series resistor can still
develop a voltage step. A diode without storage follows its static curve.
The [diode tests](tests/dispersive_diode.rs) check both orientations, the
reflected wave and charge balance on the following Euler step.
The [bipolar tests](tests/dispersive_bipolar.rs) check terminal currents
against independent resistor readings, including current through held
junctions. At a front the solver conserves charge and preserves the
accepted delayed transport current.
A JFET retains each capacitive gate junction's intrinsic voltage behind
RD and RS. With the internal drain and source shorted, both junctions
share one constraint and divide the displacement current in proportion
to CGS and CGD. The [JFET tests](tests/dispersive_jfet.rs) check both
channel polarities, terminal currents, reflections and charge after restart.

At a fixed nonzero drain bias the two differential capacitances generally
have a different ratio from CGS and CGD. If the second junction completes
a voltage loop, the solver checks the stored voltages and uses the time
derivative of that loop's voltage equation to determine its current.
For example, Igs/Cgs − Igd/Cgd = dVds/dt for the displacement currents.
The [rail tests](tests/jfet_rails.rs) check the actual supply current too.
Use `settle_waveforms` at a corner to include outgoing rail slopes.
`settle_lines` treats the supplied numbers as constant after the jump.

Level 1–3 MOSFETs use the same voltage-loop calculation for GS, GD, GB,
BS and BD. Overlap, oxide partition and body depletion all contribute.
The solver recomputes the outgoing capacitances when the channel changes
region. It rejects an imposed change that would inject impulsive charge
and leaves the previous state available for retry. The [MOS1 front
tests](tests/dispersive_mos1.rs) check both channel directions and the
first integration step after a jump. These checks use the endpoint-average
Meyer convention described above.

The solver rejects transistors at diffusive edges,
singular constraints and unrepresentable delays. If multiple launch times map to
the same arrival, the solver uses the earliest left limit and latest right
limit. The adaptive scheduler takes a single step between adjacent
floating-point timestamps because no midpoint exists for step doubling.
Automatic stepping keeps the integration order at continuous arrivals.
It schedules another stop for an outgoing extremum or a change in slope
by at least a factor of two, estimated from the adjacent intervals. This
heuristic only selects extra steps. Source breakpoints and jumps still
restart integration. Set a maximum step that resolves smooth waveforms.

The direct front and recent tails retain their exact sample times and
both limits. The quadrature cache holds up to 8,192 entries per line.
Once the delayed front has passed eight intervals by at least four times
their combined duration, the solver stores 15 integrated weights per port
quantity. It interpolates the smooth kernels at Chebyshev nodes and
integrates each linear input segment against the basis with an eight-point
Gauss rule. Equally sized neighboring blocks can merge under the same
distance condition. On a uniform grid the number of old blocks grows
logarithmically. The exact window still grows with the number of samples
per flight and can be larger on an irregular grid.

The [history tests](src/rlgc/dispersive/history/archive/tests.rs) compare
the sum of absolute block residuals against full segment quadrature and
check net energy entering a terminated line over 128 flights. These are
numerical checks and provide no global error guarantee. Run
`cargo test -p tiara-spice --test dispersive_history -- --nocapture`
to measure the 96-flight adaptive ramp and check narrow pulses through
multiple cable sections.

For a longer comparison, extend the ramp's high time to 2,000 and run
to 768 with the same tolerances and maximum step. In two local optimized
Windows runs the earlier solver (2d6c7d85) took 21.6–22.4 seconds for
6,526 accepted steps. The new solver took 0.30 seconds for 6,194 steps.
Both rejected one trial. The final voltage differed from the DC limit
by 0.044 µV and 0.29 µV respectively. These timings include the change
in adaptive step placement and depend on the machine and workload.

### Diffusive transients

For an RC line with L = 0, the voltage satisfies the heat equation.
For an LG line with C = 0, the current obeys its dual. Use
`Element::DistributedLine` with the same per-length values as DC and AC.
For example, the following circuit has a 1 µs diffusion time, a 1 V step
and a 50 Ω source resistance. Its open end eventually reaches 1 V.

```rust
use tiara_spice::{Circuit, Element::{DistributedLine, Resistor, Voltage},
                 Error, Integration, Rlgc, Waveform};

fn main() -> Result<(), Error> {
    let line = Rlgc {
        resistance: 50.,
        capacitance: 20e-9,
        length: 1.,
        ..Rlgc::default()
    };
    let circuit = Circuit::new([
        ("V", "in", "0", Voltage(0.)),
        ("Rs", "in", "a", Resistor(50.)),
        ("cable", "a", "0", DistributedLine(["b", "0"], line)),
    ])?;
    let pulse = Waveform::pulse(0., 1., 0., 0., 0., 20e-6, 40e-6)?;
    let mut run = circuit.transient(Integration::Trapezoidal)?;
    let p = run.advance_waveforms(1e-6, 1e-8, &[("V", &pulse)])?;
    println!("far end at 1 µs = {} V", p.voltage("b")?);
    Ok(())
}
```

The characteristic time is RCℓ² or LGℓ². With time in these units,
q² = s + RGℓ². For RC, the free ports use currents scaled by Rℓ as
inputs and voltages as outputs. The local and remote transfer functions
are coth(q)/q and csch(q)/q. A prescribed terminal voltage reverses
the input and output there. With one prescribed voltage, the kernels
become tanh(q)/q and sech(q). The local prescribed signal enters through
its derivative plus RGℓ² times its value. For LG, interchange voltage
and current, use Gℓ as the scale and reverse the mutual signs.

The solver integrates linear segments with the image series near zero.
After one eighth of a characteristic time it folds earlier intervals
and impulses into eight decaying modes, including the constant mode
when applicable. Very small intervals can still make the recent
history expensive. Clone the transient to checkpoint it.

Use `advance_waveforms` for scheduled sources. When stepping manually,
call `launch_lines` with all post-edge overrides at each jump, including
an initial drive into an empty line. A prescribed RC voltage step has
unbounded input current at the edge. A prescribed LG current step has
unbounded voltage. `settle_lines` rejects these instantaneous samples.
Take the next sample at positive elapsed time. Resolve the singularity
with smaller steps when additional components store charge or flux.
The fixed waveform scheduler refines these startup intervals automatically.
[Diode edge tests](tests/diffusive_diode.rs) check finite limits, singular
launches and rollback. A junction with depletion or transit charge holds
its intrinsic voltage during the edge. A nonzero lead resistance permits
the terminal voltage to change. Static diodes follow the conduction law.
A directly imposed change of junction charge or a singular launch with
controlled sources still produces an error.

[Diffusion tests](tests/diffusion.rs) check finite loads, leakage, duality,
repeated pulses, adaptive retries and convergence against independent
eigenfunction solutions. [Edge tests](tests/diffusion_edges.rs) cover fast
ramps, held charge and flux, independent returns and a delayed feeder.

#### Caller-managed diffusion

The same `DispersiveHistory` stores both RC/LG and finite-speed dispersive
sections. Initialize it with the original storage or its held equivalents.
Each rebuilt circuit must preserve line names, pin order and parameters.
At an edge replace capacitors and inductors with their accepted voltages
and currents. Replace a dynamic diode with its accepted intrinsic
voltage source and series resistance. Leave static diodes in the circuit.
A finite edge can be sampled with `op` and committed with
`accept`. If an imposed voltage or current jumps, use `launch` to commit
the edge without requesting a reading. The next positive-time trial
includes the full jump response. For example, an ideal voltage source
drives an open line directly here.

```rust
use tiara_spice::{Circuit, Element::{DistributedLine, Voltage}, Error, Rlgc};

fn main() -> Result<(), Error> {
    let line = Rlgc {
        resistance: 50.,
        capacitance: 20e-9,
        length: 1.,
        ..Rlgc::default()
    };
    let circuit = || Circuit::new([
        ("V", "a", "0", Voltage(1.)),
        ("line", "a", "0", DistributedLine(["b", "0"], line)),
    ]);
    let mut history = circuit()?.dispersive_history(None)?.ok_or(Error::NonFinite)?;
    history.launch(circuit()?, &[])?;
    let (t, corner, _) = history.boundary(1e-6);
    let point = circuit()?.with_dispersive_inputs(&history, t)?
        .transient_point((t - history.time()).recip(), &[])?;
    history.accept(&point, corner)?;
    println!("far end at 1 µs = {} V", point.voltage("b")?);
    Ok(())
}
```

With a capacitor, inductor or junction integrating a singular response,
call `history.startup_boundary(until, max_step)?` before each trial.
Pass the absolute time of the next report or earlier source edge in
seconds. Keep the same maximum step throughout the sweep. The result
is `(t, corner, jump)`, with the same propagation flags as `boundary`.
Use `t - history.time()` for the companion step, pass `corner` to
`accept` and handle any jump at `t`. A rejected trial leaves the
accepted history unchanged.

`startup_limit(max_step)` gives the raw suggested width. During graded
startup, `startup_boundary` also halves the remaining distance once
within two suggested widths, stopping the refinement at a quarter
width. This improves the instantaneous current or voltage at a report.
The [reporting test](tests/diffusion_edges/reporting.rs) compares
2,048 samples with the analytical current on a regular grid and four
nonuniform grids. Halving the maximum step from 1/512 to 1/1,024 s
reduced the worst peak error across those grids from 73 to 50 µA.

The startup window spans the shorter of one diffusion time and 1,024 maximum steps.
Within it, the grid advances in equal increments of (elapsed time /
window duration)^(2/9), subject to the step ceiling and a lower bound
on the suggested width to limit the initial companion conductance.
The window shrinks with the step ceiling on fine grids. This keeps
refining the inverse-square-root response without changing the caller's
integration rule. There are at most 1,536 increments before clipping
at report times, the step ceiling or other boundaries. The [fine-grid
tests](tests/diffusion_edges.rs) check charge and flux against spatial
integrals of the cable modes and instantaneous readings against their
time derivatives.

For constant-impedance sections, bind their incoming waves too and record the outgoing pairs
returned by `launch` in the corresponding queues. Clones can explore
different trials. An accepted point or launch makes all earlier trials
stale for that history.

#### Charge and flux after a singular launch

Use the actual capacitors, inductors and dynamic diodes in the circuit
passed to `with_dispersive_inputs` for positive-time trials. Expanding
them into sources and resistors hides their connection to the line.
Use backward Euler for the first step after a discontinuity. For step
length h, pass slope 1/h for backward Euler or 2/h for trapezoidal
integration to `transient_point`. Supply the usual storage offsets.
For example, the trapezoidal offset for a capacitor is −2q_prev/h − i_prev.
Keep the accepted physical current for a capacitor, displacement current
for a diode and voltage for an inductor. Discard rejected trials.

The line integrates the prescribed boundary signal against its diffusion
kernel to obtain a charge Q, or flux for an LG line. The storage equations
receive the signed difference between the discrete derivative of Q and
its instantaneous derivative. The line still reports instantaneous port
values. This accounts for both the jump and subsequent smooth changes.
Leakage stays in the instantaneous equations. The [conservation tests](tests/conservative_diffusion.rs)
exercise both ends, reversed pins, repeated jumps and retries from bias.

For RC lines, each port correction is shared across the capacitors and
zero-series-resistance junctions on paths between its terminals. A pair
of parallel 1 nF and 3 nF capacitors receives one quarter and three
quarters of the current respectively. A nonlinear junction contributes
its differential capacitance at the solved voltage. Its conduction
current remains separate. For LG lines the correction applies to
inductors crossing the current cutset.

For externally managed Gear integration, build a `GearStep` from the
accepted interval lengths, newest first. Bind the circuit with
`with_dispersive_gear_inputs(&history, t, step)` and pass
`step.interval().recip()` to `transient_point`. Use the same step's
`held` value to form the storage offsets. Restart at order one after
a launch. The line keeps five earlier charge or flux samples separately
from its compressed convolution history. Only `accept` advances them.
The [storage tests](tests/conservative_diffusion/storage.rs) compare
uneven Gear steps of orders two through six with analytical integrals
and check that discarded trials leave subsequent readings unchanged.

#### Switches on diffusive lines

When a switch changes a finite termination, RC voltage and LG current
remain continuous. The other port quantity can jump. The fixed and
adaptive waveform schedulers locate detected threshold crossings on the
old topology and settle the new resistance at the same instant.
[Switch tests](tests/diffusive_switch.rs) check both limits, the initial
square-root response and rollback when feedback cannot settle.

For caller-managed stepping, restore the accepted switch states on each
trial circuit and bind the line history at the candidate time. Call
`transient_left_limit` to integrate with the old resistance. If its flag
is true, bisect the interval from the same accepted history. Accept the
old topology at the crossing, then call `launch_with_sample` at that time
with the stored charges and fluxes held. Save `LineLaunch::switches`
even when `point` is absent. The [caller-managed test](tests/external_diffusive_switch.rs)
shows this sequence. Advancing a diffusive history with `hold_until` is
invalid because the response evolves between samples.

A prescribed RC voltage step or LG current step can still have a finite
control elsewhere in the circuit. A switch sensing the unbounded RC
source current or the voltage across the LG current cutset is rejected
by name. Use a finite rise time or a finite source impedance to make the
control measurable. Choose a step ceiling small enough to resolve pulses
that could cross both thresholds inside one step.

[External diffusion tests](tests/external_diffusion.rs) check both DC
limits, a biased LG step, startup charge and energy, mixed line types
and rollback across rejected trials.

## Magnetic coupling

`Couplings::new` takes the inductors in circuit order and named pairs with signed
coefficients. The first terminal is dotted. `Circuit::with_couplings` attaches
the matrix in that same order, even when transient device names change.
Each K card adds reciprocal terms `M = k √(L₁ L₂)`. Unspecified pairs have zero
mutual inductance. A group must have nonnegative energy `½ Iᵀ L I` for every
current vector. A singular inductance matrix is allowed when the circuit
equations still determine a unique solution.

The native stepper tracks total flux linkage. Callers providing their own
history can use `Couplings::fluxes` with the appropriate weighted currents.
The trapezoidal offset also includes the previous winding voltage.

## Controlled switches

Use `Element::Switch(Switch { control, model, initially_on })`. The control
is `SwitchControl::Voltage(positive, negative)` or `SwitchControl::Current(source)`.
Positive current enters the positive terminal of the named independent
voltage source. A zero-volt sensor can appear later in the circuit.

The model uses a signed threshold and a nonnegative hysteresis half-width.
Above the upper boundary the switch conducts through `on_resistance`. Below
the lower boundary it uses `off_resistance`. At either boundary or between
them, the previous accepted state is retained. The instance supplies the
first state. Both resistances must be finite and at least `MIN_RESISTANCE`.

`Circuit::dc` carries state along each sweep. `op_with` starts independently.
Use `op_with_switches` with `point.switches()` for a custom sweep, or
`restore_switches` when rebuilding a companion circuit with the same names.
AC uses the conductance at DC bias. Control phasors cannot flip the switch.
A transient run retains accepted state through a restart. Supply waveform
breakpoints to `Transient::step`. The editor also subdivides steps where
the endpoint indicates a state change.

The solver checks the controls only after the nonlinear equations settle.
If simultaneous changes cycle, a second pass updates one switch at a time
in name order. Each pass is limited to 150 configurations. An unresolved
cycle returns `NoConvergence` with the last affected switch name.

## Bipolar transistors

Use `("Q1", "collector", "emitter", Bipolar("base", model))` in
`Circuit::new`. Set `model.polarity` to `Polarity::Npn` or `Polarity::Pnp`.
`point.bipolar_currents("Q1")` returns the three currents entering the
collector, base and emitter, in that order. `point.current("Q1")` returns
collector current.

For a fourth terminal, bind a named node already in the circuit with
`circuit.with_bipolar_substrate("Q1", "sub", params)?`. Pass `"0"` for
ground. Use `BipolarSubstrate { cjs: 9e-12, vjs: 0.8, mjs: 0.45 }` for a
9 pF zero-bias capacitance, a built-in potential of 0.8 V and a grading
coefficient of 0.45. This branch connects to the internal collector behind RC.
The substrate needs a DC return path for operating point and AC analysis.

`point.bipolar_terminal_currents("Q1")` returns all four currents, with the
substrate last. The sum of the four currents is zero. Without the binding,
the fourth current is zero and the three-terminal interface is unchanged.

The Gummel-Poon model includes IS, BF, BR, NF, NR, VAF, VAR,
IKF, IKR, ISE, ISC, NE and NC. Positive RC, RB and RE add private collector,
base and emitter nodes. RBM defaults to RB. For RBM below RB, the effective
base resistance varies with base charge, or with base current if IRB is
positive. AC includes the change in resistance caused by the signal. Reverse
junctions use the exponential law and its derivative for each emission factor.

The two junctions participate in the same nonlinear solve as diodes.
Attach storage and excess phase with `circuit.with_bipolar_dynamics("Q1", params)?`.
`BipolarDynamics::default()` adds no junction storage or delay. Substrate storage is independent.

| Parameters | Behavior |
| --- | --- |
| CJE, CJC, VJE, VJC, MJE, MJC, FC | Junction charge and differential capacitance. Above FC times the built-in potential, capacitance follows its tangent at that voltage. |
| CJS, VJS, MJS | Substrate charge and differential capacitance. The forward-bias continuation starts at zero volts. CJS and MJS default to zero and VJS defaults to 0.75 V. |
| XCJC | Fraction of collector junction capacitance at the internal base. The rest connects the external base to the internal collector. |
| TF, TR, XTF, VTF, ITF | Forward and reverse transit charge and the dependence of forward transit time on bias. |
| PTF | Excess phase in degrees. AC delays forward gain. Transient analysis uses the two previous transport currents and the time step ratio. |

AC linearizes at the DC operating point. Each transient step includes
charge currents in both the matrix and the reported terminal currents.
`transient` initializes charge and delayed transport from the DC solution.
For an explicit start, call `run.set_bipolar_ic("Q1", vbe, vce)?` before
stepping. Use signed intrinsic voltages. The external base initially shares
the internal base potential. Explicit initialization sets the substrate junction voltage to zero.

Clone an accepted `Transient` to checkpoint all junction and delay states.
`restart()` keeps these states and uses backward Euler for one interval.
The scalar `resume_transient` and `transient_point` APIs start BJT history
at zero. A rejected step leaves the last accepted state intact.

For caller-managed time steps, `bipolar_bias` captures the operating point.
`bipolar_initial` seeds signed intrinsic voltages instead. Use `transient_trial`
with the actual elapsed time for excess phase and the integration slope for
charge. Keep its returned states only after accepting the step. At a source
jump, `bipolar_bias` can hold independent BE, BC, external base-to-collector
and substrate-to-collector voltages behind series resistances.
Use `bipolar_charge_edge` to hold the corresponding charges. With a
bias-dependent forward transit time, the BE voltage can change as the
collector moves. Both calls include the current through each selected
constraint in the terminal readings.

Select every active BE branch. Capacitors and zero-series-resistance
diode junctions can exchange charge around any loop containing BE storage.
A positive lead resistance separates the junction from the external node.
For a [direct shunt](tests/parallel_charge.rs), the prior BE voltage
determines the shunt voltage. For a network with other endpoints, pass
each participating branch's prior voltage (positive pin minus negative pin)
to `bipolar_charge_edge_with_storage`, together with the outgoing source
slopes in V/s or A/s. `connected_storage` identifies the participating
branches. A circuit connected only through one shared node stays separate.

For example, the [bridge tests](tests/connected_charge.rs) place 200 fF
between the base and a tap, and 300 fF from the tap to the emitter.
At a collector step, the sum of BE charge and the base-side bridge
charge stays fixed. At the tap the 300 fF charge minus the bridge charge
also stays fixed. Reversing a capacitor reverses both its voltage and
its contribution sign. The solver combines nodes joined by ideal voltage
constraints, solves one independent charge balance per remaining node
except the reference, then checks every original node. An imbalance would
require an impulse through a voltage source or short and rejects the edge.
A finite ramp current is allowed.

After accepting the edge, use `old.at_edge(outgoing)` for each bipolar
and the outgoing voltages for the connected components. This preserves
delayed transport history while allowing each branch to exchange charge.
A bias-dependent transit time needs the collector-emitter slope to
split the finite currents when BC is free. If no ideal voltage path
fixes that slope, the solver differentiates the circuit equations at
the outgoing bias. For example, a collector resistor couples the
collector slope to both the supply ramp and the base voltage slope.
The [loaded collector tests](tests/parallel_charge/collector.rs) check
the resulting branch currents against independent current balances for
NPN and PNP transistors, including a separate diode with a resistive lead.

Use `settle_waveforms` to supply the outgoing slopes of voltage and
current sources. The edge solve also uses the current through a held
capacitor, the voltage across a held inductor and the displacement
current of a held diode. Caller-managed `bipolar_charge_edge` treats
the supplied rails as fixed and holds only the selected junctions
and their direct shunts. With `bipolar_charge_edge_with_storage`, supply
the other participating branches and any nonzero source slopes as well.
If the collector slope depends on a missing
derivative, such as an incoming line wave or delayed transport, the
solver reports an ambiguous collector slope. The transient keeps its
previously accepted state.

### Bipolar temperature

Put the nominal model, dynamics and substrate in `BipolarParameters`.
Set `model.kelvin` to the measurement temperature (default 300.15 K).
Call `BipolarTemperature::at(&nominal, kelvin)` on the configured law
for each sample, then use the returned model and its matching dynamics
and substrate for that circuit. Use the same nominal inputs for every
sample. A nonpositive lead factor on a positive resistance, loss of a
nonzero saturation current or an invalid depletion fit returns an error.

The [temperature tests](tests/bipolar_temperature.rs) use independent
terminal equations, the equilibrium impedance and silicon junction
potentials. The [default SPICE temperature law](https://github.com/ngspice/ngspice/blob/master/src/spicelib/devices/bjt/bjttemp.c)
scales IS by `a = (T/Tnom)^XTI × exp(EG × (1/VTnom − 1/VT))`
and the two gains by `b = (T/Tnom)^XTB`. Scale ISE by `a^(1/NE)/b`
and ISC by `a^(1/NC)/b`. NF and NR enter the voltage exponents.
A specified polynomial replaces the corresponding gain factor while
the leakage law still uses `b`. The lead coefficients apply independently
to RC, RE, RB, RBM and IRB. The three depletion junctions use the
same silicon law as the diode.

### Bipolar noise

`noise` uses the same internal node voltages and AC matrix as the signal
analysis. At the device temperature, let `F = exp(VBE/VT)` and `R = exp(VBC/VT)` in
polarity-normalized voltages. Independent transfer events contribute these
one-sided current power densities in A²/Hz for unit emission coefficients.

| Terminal pair | Intrinsic spectral density |
| --- | --- |
| Collector to emitter | `2 q IS (F + R) / qb` |
| Base to emitter | `2 q (IS/BF + ISE) (F + 1)` |
| Base to collector | `2 q (IS/BR + ISC) (R + 1)` |

The quasistatic approximation treats the Early factor `1/qb` as a common
multiplier of the forward and reverse transport rates. At equal junction
bias the net transport vanishes while the two rates still add to the noise.
One base-collector event excites both terminals with opposite signs. Its
output power uses the squared magnitude of the difference of the complex
transfer impedances. The contribution vanishes with base and collector
tied at the intrinsic terminals. Each fixed lead resistance has an
independent thermal source. Numerical conductance adds no noise.

At equilibrium, equal NF and NR give a reciprocal small-signal model.
The solver uses the physical junction slopes, including leakage, for
Nyquist noise. Away from equilibrium it requires NF=NR=1, and unit
emission for a biased leakage branch with nonzero saturation current.
It rejects biased high-injection models (IKF or IKR), bias-dependent
spreading resistance and active excess phase. Junction, transit and
substrate capacitances filter the spectrum. This low-frequency model
does not include high-frequency carrier delay.

For bipolar flicker noise set `flicker_coefficient` (KF, default zero) and
`flicker_exponent` (AF, default one). The empirical one-sided power
`KF × |Ib|^AF / f` acts between the internal base and emitter. Ib is the
signed sum of the two physical base currents, including modeled leakage.
It excludes numerical shunts, displacement and lead currents. A zero
base current produces zero flicker power. For a scaled model representing
M independent copies with total current Ib, supply `KF × M^(1 − AF)` as
the effective coefficient. The Netlist Editor does this for `M`. A single
larger device (`AREA`) retains its coefficient.

## Junction field-effect transistors

Use `("J1", "drain", "source", Jfet("gate", model))` in `Circuit::new`.
`JfetModel::default()` selects `Channel::N`. Set `channel` to `Channel::P`
for a P-channel device. Both use a polarity-normalized threshold voltage
(default −2 V). `point.jfet_currents("J1")` returns currents **entering**
the drain, gate and source in that order. `point.current("J1")` gives drain current.

Set `JfetModel::kelvin` to the nominal measurement temperature, then call
`JfetTemperature::at(&nominal, kelvin)` from the unchanged model at each
operating point. The returned model carries its own thermal voltage,
threshold, channel coefficient, gate saturation current and depletion
parameters. The saturation exponent defaults to zero. A specified
percentage coefficient overrides the beta power law. The model uses
the adjusted gate potential and threshold in the doping tail.
Both series resistances are constant. Lead and channel noise use the
device temperature. For gate emission N other than one, equilibrium
noise follows the junction slope and biased noise returns an error.

VTO, BETA, LAMBDA and B set the channel law. RD and RS add series resistances.
IS controls gate junction current. CGS, CGD, PB and FC determine differential
capacitances for AC and integrated junction charges for transient runs.
The gate junctions stay attached to their physical terminals in reverse mode.
Gate conductance uses the derivative of the continuous current law. Tests
compare it with central DC differences around −5 thermal voltages, where the
pinned implementation changes to a reverse secant.

For noise, the simulator reuses one DC operating point across frequencies.
Let `h(u) = BETA (2 B u + 3 t u²)` with `t = (1 − B)/(PB − VTO)` for a
non-square-law channel. Integrating local thermal sources gives a noise
conductance of `∫h² du / ∫h du` over the conducting overdrive interval.
The implementation evaluates both polynomials with three-point Gaussian
quadrature and treats length modulation as a change of effective length.
It rejects negative local conductivity. For B=1 this reduces to the measured
drain conductance at equilibrium and two thirds of the transconductance in
saturation. Gate shot noise and thermal fluctuations of RD and RS are
injected at their own node pairs before summing output powers.

`DiodeModel` and `JfetModel` support `flicker_coefficient` (KF, default 0)
and `flicker_exponent` (AF, default 1). The one-sided intrinsic current
power density is `KF × abs(I)^AF / f`. KF must be nonnegative and AF
positive. I is the physical diode transport or intrinsic channel current.
The numerical shunt produces no noise. With KF zero, the solver omits
that contribution. This is a low-frequency model. The diode uses its local temperature.

`transient` initializes both charges at the solved internal node voltages.
For `transient_with_ic`, call `run.set_jfet_ic("J1", vgs, vds)?` before
stepping to supply signed intrinsic voltages. Unspecified charge starts at zero.
Clone the transient to retain charge and current history across a checkpoint.
`restart()` preserves charge and uses backward Euler on the next step.

## Level 1 MOSFETs

Use the drain and source as the two circuit terminals. Supply gate and bulk
in `Mos1`. Threshold and initial voltages are signed, including for PMOS.

```rust
use tiara_spice::{Circuit, Element::*, Mos1Geometry, Mos1Model};
let model = Mos1Model {
    vto: 1.0,
    kp: Some(50e-6),
    geometry: Mos1Geometry {
        width: 20e-6,
        length: 5e-6,
        ..Default::default()
    },
    ..Default::default()
};
let circuit = Circuit::new([
    ("VDD", "rail", "0", Voltage(5.)),
    ("VGG", "g", "0", Voltage(2.)),
    ("R", "rail", "d", Resistor(1000.)),
    ("M", "d", "0", Mos1("g", "0", model)),
])?;
let point = circuit.op()?;
let [drain, gate, source, bulk] = point.mos1_currents("M")?;
assert!((drain + gate + source + bulk).abs() < 1e-14);
assert!((point.voltage("d")? - 4.9).abs() < 1e-7);
# Ok::<(), tiara_spice::Error>(())
```

`current("M")` gives drain current. All terminal currents are positive
entering the device. Area, perimeter and diffusion squares are ordered drain
then source. Each junction with positive area and JS uses JS times its own
area. Remaining junctions use IS. RD and RS override sheet resistance.
The effective length is L − 2 LD. With no KP, specifying TOX selects
mobility times oxide capacitance per area. Without TOX the default KP is
20 µA/V² and only explicit overlaps contribute to gate storage.
The capacitance per area is `3.9 ε₀ / TOX`. The relative permittivity
3.9 is a model assumption. For ε₀ we use the
[CODATA 2022 value](https://physics.nist.gov/cuu/pdf/RevModPhys.97.025002.pdf#page=45)
8.8541878188 × 10⁻¹² F/m. Tests derive it independently from μ₀ and
the speed of light. For an explicit KP, varying TOX changes intrinsic
gate storage while leaving the channel current unchanged.

Use `Mos1Model::kelvin` for the nominal measurement temperature (300.15 K
by default). Pass `nominal.at_temperature(kelvin)?` to `Mos1` for each
operating temperature. Reuse the unmodified model at every point.
The [Level 1 convention](https://github.com/ngspice/ngspice/blob/master/src/spicelib/devices/mos1/mos1temp.c)
scales mobility and KP by `(Tnom/T)^(3/2)`, including the implicit gain
when TOX is absent. The silicon band gap sets the changes in surface
potential, signed threshold and body leakage. Bottom and sidewall charge
share a junction potential but use distinct grading factors. Thermal
voltage, channel noise and lead noise use the device temperature.
Series resistances are fixed and there is no self-heating model.

For `noise`, the Level 1 channel has local conductivity proportional to
overdrive. With source overdrive U > 0 and `r = max(0, 1 − abs(VDS)/U)`,
integrating the local sources gives a thermal noise conductance of
`(2/3) × βeff × U × (1 + r²/(1+r))`. The effective β includes geometry,
multiplicity and the same length modulation as the DC model. Body bias
changes U at the conducting end. At zero drain bias the conductance
equals the DC slope. In saturation it equals two thirds of gm. In cutoff
the channel is silent. Both diffusion junctions keep their physical areas
and terminals in reverse mode. Each series resistance contributes its own
thermal source. This quasistatic model omits induced gate noise.
Existing small-signal capacitances still filter the spectrum.

For flicker noise set `flicker_coefficient` (KF, default zero), positive
`flicker_exponent` (AF, default one), `tox` and `flicker_law`. A positive
KF requires a law and oxide thickness. The one-sided current power of
one intrinsic channel uses effective length L, width W, oxide capacitance
per area Cox, channel current I and transconductance gm.

| `Mos1Flicker` | Editor NLEV | Power density (A²/Hz) |
| --- | --- | --- |
| `Length` | 0 | KF × abs(I)^AF / (f L² Cox) |
| `Area` | 1 | KF × abs(I)^AF / (f W L Cox) |
| `Transconductance` | 2 or 3 | KF × gm² / (f^AF W L Cox) |

These [ngspice flicker conventions](https://github.com/ngspice/ngspice/blob/master/src/spicelib/devices/mos1/mos1noi.c#L141-L168)
use different KF units. TIARA selects only the flicker law with NLEV.
All selectors keep the integrated channel thermal noise described above.
For M parallel devices the engine uses each device's channel current or
gm, excludes body-diode and shunt currents, and sums M independent powers.

`transient` initializes from the intrinsic operating point. For an explicit
start, call `set_mos1_ic("M", vgs, vds, vbs)` before stepping. Clone the
transient to preserve the full history. A restart keeps the previous bias
and takes a backward Euler step. Meyer charge increments use average
endpoint capacitances and depend on the voltage path. This approximation
has no unique absolute gate charge for arbitrary multi-terminal paths.

The [ngspice Meyer partition](https://raw.githubusercontent.com/ngspice/ngspice/master/src/spicelib/devices/devsup.c)
uses a 25 mV lower bound on the voltage scale for dividing gate capacitance
between source and drain. TIARA uses that bound to preserve symmetry during
weak-inversion reversal. It leaves the DC channel equation unchanged.
The AC body gain differentiates the linear threshold extension under forward
bias. Body diodes use the exponential through reverse bias to keep the
current continuous. Gate-to-bulk transient charge follows the change in
VGB, including constant overlap. The pinned .NET runtime gives zero current
for an isolated CGBO step. Rust checks this case against C times ΔV / Δt.

## Level 2 MOSFETs

In the Netlist Editor, specify `LEVEL=2` on a local NMOS or PMOS model.
The default is Level 1. Both levels can appear in the same deck.

```spice
Narrow-channel amplifier
Vdd rail 0 5
Rload rail out 1k
Vg gate 0 DC 2 AC 1
M1 out gate 0 0 amp W=8u L=2.2u M=3
.model amp NMOS(LEVEL=2 DELTA=2 VTO=1 KP=50u PHI=.64
+ LD=.1u NEFF=1 TOX=25n KF=1e-27 AF=1.5)
.dc Vg 1 3 1
.ac LIN 2 1 10
.noise V(out) Vg LIN 2 1 100
.end
```

Level 2 defaults to 100 nm oxide. With `NSUB` above 1.45 × 10¹⁰ cm⁻³,
the editor derives missing PHI, GAMMA, VTO and CJ at nominal temperature.
Explicit PHI and GAMMA enter the threshold calculation. Explicit VTO or
CJ wins even when zero. TPG and NSS require NSUB and default to +1 and
zero respectively. The [temperature tests](../tiara-simulation/tests/edited_mos2_process.rs)
show how TEMP and DTEMP apply to individual devices.

The [transient tests](../tiara-simulation/tests/edited_mos2_transient.rs)
use `IC=VDS,VGS,VBS` with `.tran ... UIC` to start from a saved bias.
Without UIC the circuit starts at its operating point.

Use `Element::Mos2` with the same terminal order as Level 1. The example
sets the nominal threshold and gain explicitly and uses the default
100 nm oxide. The load resistor sets the external drain voltage.

```rust
use tiara_spice::{Circuit, Element::*, Mos2Model};

let mut model = Mos2Model::default();
model.common.vto = 1.;
model.common.kp = Some(50e-6);
model.common.gamma = 0.4;
model.common.geometry.width = 20e-6;
model.common.geometry.length = 5e-6;
model.vmax = 1e5;
let circuit = Circuit::new([
    ("VDD", "rail", "0", Voltage(5.)),
    ("VG", "g", "0", Voltage(2.)),
    ("R", "rail", "d", Resistor(1000.)),
    ("M", "d", "0", Mos2("g", "0", model)),
])?;
let point = circuit.op()?;
let [drain, gate, source, bulk] = point.mos_currents("M")?;
assert!((drain + gate + source + bulk).abs() < 1e-14);
let bias = model.channel_at([2., point.voltage("d")?, 0.])?;
assert!(bias.gm > 0. && bias.vdsat < point.voltage("d")?);
# Ok::<(), tiara_spice::Error>(())
```

`channel_at` takes physical intrinsic VGS, VDS and VBS. Account for series
drops first when using RD or RS. It reports channel current, gm, gds and
gmb relative to the drawn terminals. The signed onset and saturation
voltages refer to the conducting source, which swaps in reverse operation.
`mos_currents` includes body junctions and displacement currents.

The [channel equations](src/mos2.rs) integrate inversion charge to the
drain or the Grove–Frohman pinch-off point. DELTA uses one finger's width,
so changing the parallel multiplier preserves the threshold. NSUB and XJ
set source and drain charge sharing. NFS enables weak inversion. UCRIT
and UEXP control surface mobility. Positive VMAX selects the physical root
of Baum's velocity saturation equation. Zero disables it. With zero LAMBDA,
NSUB enables depletion-based channel shortening and NEFF sets the charge
scale in the velocity-limited case.

Use `Mos2Model::from_doping(channel, kelvin, tox, nsub, gate_type, nss)`
to derive PHI, GAMMA, VTO and CJ. TOX is in metres, NSUB in cm⁻³ and NSS
in cm⁻². Gate type is −1 for polysilicon of the substrate type, 0 for
aluminium and +1 for opposite-type polysilicon. Setting `nsub` directly
leaves explicit parameters intact. Use `at_temperature` on the nominal
model before binding a circuit at a different temperature.

The current and Meyer capacitance derivatives follow the active equations,
including the implicit velocity limit. The calculation uses a continuous
shortening limit at zero drain bias, a rational continuation under forward
body bias and a smooth lower bound on effective length at punch-through.
These choices can change slopes relative to the legacy implementation.
Use `set_mos_ic` to initialize the five storage branches before stepping.

Level 2 uses the SpiceSharp channel noise conductance `2 × abs(gm) / 3`.
The shared solver also includes junction diffusion and lead thermal noise.
For positive KF the default `Mos1Flicker::SpiceSharp` power density is
`KF × abs(ID)^AF / (f M W L Cox²)`, using total channel current, effective
length and oxide capacitance per area. Direct evaluation gives zero at zero
current. An explicit flicker law overrides the default.

## Level 3 MOSFETs

The [Netlist Editor example](https://github.com/MovGP0/TIARA/wiki/Netlist-editor#measure-a-level-3-mosfet-amplifier)
uses a local `NMOS(LEVEL=3 ...)` model. PMOS also accepts `LEVEL=3`.
The default follows Spice3f5. The TIARA model options `NGSPICE=1` and
`BADMOS=1` enable the corresponding solver flags. Both default to zero.
Use KAPPA and NSUB for channel shortening. Level 3 cards reject LAMBDA.

The [editor](../tiara-simulation/tests/edited_mos3_process.rs) evaluates
process overrides and the signed DELVT0 shift at nominal temperature.
For each device, the corrected dimensions are `W + XW − 2 WD` and
`L + XL − 2 LD`. Both must be positive. These dimensions also determine
the [gate charge](../tiara-simulation/tests/edited_mos3_transient.rs).
With positive KF and no explicit NLEV, the drawn `L − 2 LD` must also
be positive.

Use `Element::Mos3` in a Rust circuit. This common-source stage has 1 V
of overdrive and equal channel width and length. THETA reduces mobility
by a factor of 1.25, so the 1 kΩ load carries 0.4 mA.

```rust
use tiara_spice::{Circuit, Element::*, Mos3Model};

let mut m = Mos3Model::default();
m.common.vto = 1.;
m.common.kp = Some(1e-3);
m.theta = 0.25;
let circuit = Circuit::new([
    ("VDD", "rail", "0", Voltage(5.)),
    ("VG", "g", "0", Voltage(2.)),
    ("R", "rail", "out", Resistor(1e3)),
    ("M", "out", "0", Mos3("g", "0", m)),
])?;
let point = circuit.op()?;
assert!((point.voltage("out")? - 4.6).abs() < 1e-8);
# Ok::<(), tiara_spice::Error>(())
```

`channel_at([vgs, vds, vbs])` returns the signed intrinsic drain current,
its three derivatives, onset and pinch-off voltages. The [channel equations](src/mos3.rs)
include ETA drain feedback, DELTA edge charge, XJ charge sharing, NFS weak
inversion and VMAX velocity saturation. KAPPA and NSUB control shortening.
Leave LAMBDA at zero. The Newton and AC slopes include the derivatives
of these corrections, including terms omitted in legacy saturation slopes.

The default follows Spice3f5. Set `ngspice` to use temperature-dependent
intrinsic density, a cubic reverse-junction continuation and smoother
shortening across pinch-off. `bad_mos` selects legacy field and shortening
formulas. `with_process` derives missing PHI, GAMMA and VTO from doping
and retains the supplied bottom junction capacitance. Apply XL, WD, XW
and DELVT0 using `with_adjustments` before calling `at_temperature`.

The default flicker law uses total channel current with power density
`KF × abs(ID)^AF / (f W (L − 2 LD) Cox²)`. W and L are the drawn dimensions
of one finger. Mask corrections enter the channel and storage calculations.
Channel thermal noise uses `2 × abs(gm) / 3`. The shared MOSFET solver also
accounts for junction diffusion noise and series resistance noise.

## TIARA integration

The [simulation adapter](../tiara-simulation/src/linear.rs) binds parsed
TIARA parts to this crate. It retains schematic node order, source polarity
and the existing result table columns. DC bias and sweeps use TIARA's
finite conductance for a DC inductor. AC passes complex source phasors and
reports magnitude and phase, including voltage-controlled current sources.
TIARA's direct AC path still handles networks with no DC bias path.

The [transient driver](../tiara-simulation/src/dc_solver_fixed_grid.rs)
uses this crate for eligible linear steps. TIARA retains its reporting grid,
adaptive controller, device histories, initial conditions and one-sided
discontinuities. Both engines use the same `GearStep` coefficients. TIARA also keeps its own
semantics for resistors below the library minimum and nonpositive passives.

## Reproduce the checks

From the TIARA workspace root, run the analytical tests with Rust alone.

```sh
cargo test --locked -p tiara-spice -p tiara-simulation
cargo test --locked -p tiara-desktop --features ipc-tests --lib ipc_linear_analysis
```

One additional test requires PowerShell 7.3+, the .NET 10 SDK and access
to NuGet on first restore. Run it from the same directory.

```powershell
pwsh -NoLogo -NoProfile -File crates/tiara-spice/validation/Compare.ps1
```

[Program.cs](validation/Program.cs) runs the pinned SpiceSharp 3.2.3 package
and writes two tables under `.temp/spicesharp-dotnet`. The `unadjusted`
table retains the upstream 300.15 K result. The `results` table matches
the thermal voltage and MOS oxide capacitance per area. In the 100 nm
MOS1 comparison, the runner multiplies the upstream thickness by
`8.854214871 / 8.8541878188` to compensate for the difference in ε₀.
The original input remains unchanged in the baseline and in Rust.
The [MOS2 comparisons](tests/reference/mos2.rs) also rescale the upstream
DELTA and UCRIT for silicon permittivity, NSUB and NFS for depletion width
and surface charge, and thermal noise power for kT.
The [MOS3 comparisons](tests/reference/mos3.rs) use the same physical
constants and keep empirical flicker power independent of the kT scaling.
In NgSpice mode the upstream DC path adds GMIN at the junction and again
in the equivalent source. The matched run halves that setting for the 12
NgSpice DC rows to give the same total 1 pS shunt. The unadjusted table
retains the upstream default. Independent tests check DC and AC shunt
currents for both versions.
The [Rust comparison](tests/reference.rs) checks all five fields of each row,
including the independent variable where present. It rejects missing and
extra rows. The tolerance per field is `1e-13 + 1e-10 * abs(reference)`.

For the four diode rows at a −7 V supply, the comparison first verifies
the unmodified Rust bias and complex response against the inverse avalanche
law and series impedance. At −BV the Rust transport current is exactly
−IBV. SpiceSharp 3.2.3 fits its knee with an additional leakage term that
is absent from the avalanche current. This makes its effective IBV in
this fixture 0.999999655436 mA and shifts the terminal voltage by about
−8.73 nV. The comparison applies the independently calculated difference
to the four rows before checking the upstream output at the same tolerance.
The solver always uses the specified IBV.

The Rust device equations and noise model use `VT = kT/q` with the
[SI definitions of k and q](https://www.nist.gov/si-redefinition/definitions-si-base-units).
At 300.15 K this gives 25.864925786 mV. SpiceSharp 3.2.3 gives
25.864186385 mV at the same temperature. To isolate the equation checks,
the reference runner sets its nominal and operating temperatures to
`300.15 × (k/q)SI / (k/q)legacy`, about 300.15858 K. The JFET model also
needs explicit TNOM before calculating defaults. The adjustment applies
only to the comparison fixtures. It does not validate temperature sweeps,
material properties at other temperatures or upstream noise calculations.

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
| Four-terminal substrate excitation with separate real and imaginary rows at 16 AC points | 32 |
| Four independently sensed currents across the substrate knee, both polarities and methods | 128 |
| JFET bias at six points for two polarities and two model configurations | 24 |
| JFET small-signal currents at three frequencies per bias, separate real and imaginary rows | 144 |
| JFET terminal currents from a zero-bias start, both integration methods | 256 |
| MOS1 terminal currents at six bias points, two polarities and two series resistance configurations | 24 |
| MOS1 AC terminal currents at three frequencies, separate real and imaginary rows | 144 |
| MOS1 transient currents with GS and GD overlaps, both polarities and integration methods | 128 |
| Operating-point execution flags, repeat and rerun | 9 |
| Transient sampler callbacks and regular exports with two masks | 12 |
| 2,048-section RC ladder, DC tap voltages and source current from −2 to +2 V | 5 |
| Same ladder, complex output voltage and source current from 1 to 4 Hz | 4 |
| Nested dividers, private tap voltages and local sensor currents from −2 to +2 V | 5 |
| Same dividers, complex tap and sensor phasors at 10, 100 and 1,000 Hz per instance | 6 |
| Parallel RC group, DC tap voltage and two source currents from −2 to +2 V | 5 |
| Same group, complex AC response at 10, 100 and 1,000 Hz | 3 |
| Same group, backward Euler steps for a 256 Hz sine with two shared capacitors | 16 |
| Nested local solvers, parent link, tap, sensor current and load from −2 to +2 V | 5 |
| Same local solvers, complex tap and sensor at 10, 100 and 1,000 Hz | 3 |
| Same local solvers, backward Euler steps for a 256 Hz sine | 16 |
| MOS2 terminal currents at six bias points in each polarity | 12 |
| MOS2 real and imaginary terminal currents with gate, drain and bulk AC drives | 72 |
| MOS2 short-channel DC with XJ, NSUB and NFS, including weak inversion | 12 |
| MOS2 velocity saturation with VMAX | 6 |
| MOS2 backward Euler steps crossing pinch-off | 32 |
| MOS2 common-source gain and input and output noise at three frequencies | 6 |
| MOS3 terminal currents at six bias points in each polarity | 12 |
| MOS3 real and imaginary terminal currents with gate, drain and bulk AC drives | 72 |
| MOS3 short-channel DC with ETA, THETA, XJ, NSUB and NFS | 12 |
| MOS3 velocity saturation with VMAX | 6 |
| MOS3 NgSpice DC with and without BADMOS | 12 |
| MOS3 backward Euler steps crossing pinch-off | 32 |
| MOS3 common-source gain and input and output noise at three frequencies | 6 |
| **Total** | **3,218** |

For nested AC exports, SpiceSharp 3.2.3 can leave the inner instance one
frequency behind its parent. The comparison runner calls the child's
`IFrequencyUpdateBehavior.Update()` after the parent solve. The Rust test
also checks the phasors against the RC network equations at each frequency.

The matched bipolar fixtures use zero Gmin in both engines to isolate
transport and charge. The unadjusted table keeps the package default.
TIARA normally places 1 pS across each intrinsic base junction. These
currents return through the two connected terminals. They do not enter
gain division, high injection, diffusion storage, delay or noise sources.
The full base current crosses RB, but carrier current controls its value.
Set `BipolarModel::junction_shunt` in siemens to vary this in Rust.
[Shunt tests](tests/junction_shunts.rs) check both polarities at −1 V
normalized BC bias and compare the same high-injection device with and
without a conductance, including its complex admittance.

For bias-dependent RB, the comparison fixes RB at the measured DC operating
value to reproduce the upstream AC experiment. The solver itself includes
the resistance derivative. [Terminal tests](tests/bipolar.rs) compare it to
central differences of DC solutions for both polarities. For 16 reverse-bias
base admittances, the test verifies the DC derivative and bounds the upstream
difference by the reverse junction secants. The 3,218 rows count comparisons,
including these different predictions.

The second JFET configuration uses internal RD and RS in both runtimes.
After setting them, the reference runner calls `model.Parameters.CalculateDefaults()`
to initialize the corresponding conductances in SpiceSharp 3.2.3.
A separate Rust test compares the internal nodes with explicit resistors.
A separate held-bias regression checks that constant sources introduce no
first-step charging current. The pinned .NET version produces a spurious
gate current at nonzero VGS with gate-drain capacitance.
