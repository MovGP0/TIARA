# Handheld LCR meter

This crate implements a simulated handheld meter based on the Keysight U1733C.
It owns the electrical readout and controls for one instance. The host owns the
circuit, the timing of measurements and the front panel.

## Connecting a meter

Create a `Meter` with an instrument channel and a pair of terminals. Collect
`Meter::request` from each active instrument on the circuit and submit the
whole batch to `CircuitId::test_impedances`. Supply a deck for each requested
frequency. A request without a frequency is for DC resistance. Only return
the results to the same circuit snapshot and requests that produced them.
The simulation layer rejects powered or coupled active test ports.

`Meter::measurement` returns the physical values in SI units before display
rounding. `Meter::update` accepts a settled reading. For streams, use
`update_with_stability` to distinguish a settled result from a changing one.
A held display stays frozen until released or refreshed with a stable input.
Use `display` after changing the recording view and `verdict` for component sorting.

TIARA compares consecutive successful passive solves separately for each
display. Matching raw port values qualify before display rounding. Changes
stay pending until repeated. A stationary load can qualify on the first solve
after Next or Rec because the previous reading is retained. Changing
frequency, function, model, secondary or threshold, starting calibration, or
resetting clears the baseline. This simulator rule assumes no hardware
settling time or tolerance.

## Manual function memory

The function key cycles through Z, L, C and R. Each recalls its own equivalent
model and secondary reading. Factory settings use series mode with phase for Z
and R, quality for L and dissipation for C. The secondary key cycles through
phase, dissipation and quality. On a series RL load, Q = X/R and D = R/X.
An undefined ratio is unavailable. ESR retains phase and DCR has no secondary.
Automatic identification keeps its own choices, even while locking a reading
for recording. The frequency is common to the AC functions.

`Profile::defaults` retains each pair when you switch functions or reload the
instrument. Profiles saved before this field existed retain the active manual
pair and start other functions at their factory defaults. Reset restores all
four pairs.

`Profile::preferred_limit` stores the last confirmed sorting bank and slot.
Older profiles and reset meters start at Factory 1. Restoring a profile never
starts a comparison. Only a successful `start_limits` changes the preference.

## How readings are derived

For impedance `Z = R + jX` and admittance `Y = G + jB`, the series model
uses `R`, `L = X/ω` or `C = -1/(ωX)`. The parallel model uses `1/G`,
`L = -1/(ωB)` or `C = B/ω`. An absent equivalent means the component
cannot be represented by a finite positive value in the selected model.
The display distinguishes open, short, overload and an unavailable equivalent.

The initial automatic range search starts at the lowest supported range.
The model retains the last ranging direction while the range is unchanged.
The primary display rounds to the nearest count. The simulator does not add
random measurement errors or emulate a physical source's compliance limits.

Open/short calibration uses a series lead impedance followed by a shunt
admittance across the component. Measuring the short gives the series term.
Subtract that term from the measured open and invert to obtain the shunt
admittance. For a subsequent reading, remove the series term, invert,
subtract the shunt admittance and invert again. This is a linear fixture model.
Calibration is stored for the selected fixed function, range and frequency
in the current instrument. Cancelling leaves the previous correction intact.

## References and checks

The [Keysight user's guide](https://www.keysight.com/in/en/assets/9018-03485/user-manuals/9018-03485.pdf#page=42)
describes the controls and range direction rules in chapter 2 and power-on
settings in chapter 3. The [U1730C electrical specifications](https://www.keysight.com/content/dam/keysight/en/doc/ungate/data-sheets/5990-7778.pdf#page=4)
give the ranges and resolutions. The fixture follows the equivalent circuit in
[Keysight's Impedance Measurement Handbook, figure 4-4](https://www.keysight.com/us/en/assets/7018-06840/application-notes/5950-3000.pdf#page=73).

Run `cargo test --locked -p tiara-instrument-lcr-meter` from the workspace.
The optional native test reads installed symbol geometry through
`TIARA_TINA_HOME`. All remaining tests use self-contained circuits and
analytical reference values.
