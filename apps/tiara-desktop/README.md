# TIARA Tauri workbench draft

The active migration epic is `TIARA-8a4`. See the
[repository recovery snapshot](../../.beads/issues.jsonl) for its individual
issues and dependencies. `TIARA-8a4.2` tracks workflows from the current DesignSoft
documentation, including the TINA v17 User Manual. Product licensing and
activation are outside the port scope. [DesignSoft documentation](https://www.tina.com/document/)

`TIARA-diz.7.11` and `TIARA-diz.7.14` identify the original draft and migration
work in historical notes.

The Tauri workbench is the desktop application.
The draft uses React and Tauri 2. Circuit edits, undo, formats, connectivity,
and analysis use `tiara-core`. There is no second circuit model or
solver in JavaScript.

## Start

Start with this checkout and run `git lfs pull` at its root.
The named TINA examples in the walkthroughs refer to optional files from
a user's installation. The public tests use original inputs in
[`tests/fixtures`](../../tests/fixtures/) and run without those examples.

On Windows, install the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/):
the Rust MSVC toolchain, C++ build tools, and WebView2. Use Node 22.12 or later.
From the repository root:

```powershell
npm ci --prefix apps/tiara-desktop --ignore-scripts
cargo run
```

Run the install step on a fresh checkout and after frontend dependency
changes. The root launcher and Rider's **Cargo Run** start `npm run desktop`
in this directory. Tauri starts Vite on port 1420 and runs the desktop
binary with the `desktop` feature enabled. Close the workbench before
starting another development session. For a standalone build, use
`npm run desktop:build` in this directory.

To draw verified native stock symbols, set `TIARA_TINA_HOME` to the external
TINA installation before starting the draft. For example:

```powershell
$env:TIARA_TINA_HOME = 'C:\Program Files\DesignSoft\Tina 16 - Demo'
cargo run
```

The installation is read at runtime. Its files are not bundled. An unset or
invalid folder leaves native symbols as named placeholders.

### Viewing and exporting Gerber artwork

Choose **Open Gerber** beside **Open circuit**. Select up to 16 Gerber or
drill files together, one `.gbrjob` with local references or one fabrication
`.zip` up to 32 MiB. TIARA reads the ZIP in memory. A job inside the archive
sets the layer order. Without a job, the viewer uses archive order.
A layer can be up to 8 MiB and a job up to 1 MiB. **Solo** isolates one layer
and **Show all** restores the stack. Negative film shows openings.

Drag to pan, use the wheel to zoom at the pointer, and press **0** to fit
or **Esc** to return to the circuit. Coordinates are in millimetres.

Choose one layer beside **Export Gerber…**, review the conversion and save
a separate `.gbr`. The output contains plotted geometry with arcs approximated
by straight segments. It omits comments, layer functions and film polarity.
Keep the original drill files for machining.

### Showing component units and tolerances

Use **View → Units** to add units to numeric resistance, capacitance,
inductance, voltage and current labels on the schematic and print page.
Waveform expressions, model names and values that already have units stay
unchanged.

Use **View → Tolerance** to show the saved relative tolerance of a native
resistor, capacitor or inductor. For example, with **Units** enabled a
resistor can read **4.7 kΩ ±5%**. The same label appears in print preview.
Drafts and exported macros that carry these percentages need TSM version 13 or later.
The workbench remembers the tolerance setting between sessions. Turning
**Values** off clears both **Units** and **Tolerance**.

Only positive symmetric limits are shown. Components without a verified
tolerance, including General distributions with potentially asymmetric
limits, keep their original value labels. These display options leave
component values, parameter sweeps and simulation inputs unchanged.

### Showing physical pad numbers

Open a native `.tsc` circuit and choose **File → PCB library** to match
the catalogue used for the board. For example, select **TINA** for
`TINA.PCB/TINA.PDB` under `TIARA_TINA_HOME`. The TINA option also looks
for imported databases when the installed file is absent.

**View → Package Numbers** shows physical pad identifiers beside the
corresponding pins on the sheet and in print preview. The setting starts
on and persists independently of **Values**. Several pads on one pin
appear together. Switching libraries refreshes the labels without editing
the circuit.

A label requires a supported stock symbol, matching pins, and a known
footprint and unit. Unmapped pins stay blank. TIARA also omits numbers
when the database is missing or the saved pad swaps are invalid.

Native D flip-flops can show package numbers even when their timing model
is unavailable. For a shared 7474, the saved unit selects the corresponding
half of the package. If the drawing uses `DIL*14`, select the EDS library
under **File → PCB library** to use its pin assignments. For the UA741,
TIARA can display the five signal and supply pins and their DIP8 numbers.
The native op-amp model cannot yet run in the simulator.

To reuse the selection in a draft, enter the component selection or macro
scope and use **Export Macro**. Save native projects as `.tsc` to keep
their original records. TSM drafts and macros with package selections
require at least version 14, even when only a nested part has one. Older drafts
retain their previous minimum version when possible.

The file keeps the component, footprint, unit and pin swaps. Reopening it
looks up the pad labels in your current PCB library. An unavailable library
leaves the labels blank and preserves the selection for later use.

### Keeping digital timing in a macro

Select the circuit, including its inputs, output probes, grounds and wires.
Enter the selection and use **Export Macro**. Open the exported `.tsm`
and run **Analysis → Digital Timing Analysis...** with the same end time
and **Ideal components** setting. Saving a draft also keeps the models in
nested macro bodies.

When you copy between drafts in the same TIARA session, the timing models
and contacts move with the pasted parts. Pasting into a native circuit
cannot supply the original records required to save a `.tsc` file.

To see a four-stage register, open the MEAS digital example
`TC-01030800 Shift Register.TSC` with the TINA library installed and
set the end time to `250m`. QF1 through QF4 each shift one stage on
a rising clock edge. Turn off **Ideal components** to include the saved
device delays. SN7474, SN74LS74 and SN74HC74 have active-low preset and clear.
Uninitialized storage and simultaneous changes of D and a rising clock
can show X. Timing does not check setup and hold windows.

For a four-bit ripple counter, open `FPGA/counter/Binary_Counter.TSC`
with the TINA library installed. Run **Digital Timing Analysis** to
`16` seconds. CLK starts low at 1 Hz. QA through QD divide the frequency
by 2, 4, 8 and 16. The first rising edge arrives at 0.5 s. The counter
wraps to zero on the edge at 15.5 s. Turn off **Ideal components** to
see the 25 ns delay at each carry and the 40 ns falling delay at Q.

In **Digital Step-by-Step**, PS holds clear low for the first 100 ns.
Change PS to low to reset the counter and return it to high to resume.
CLK and the fixed high source cannot be driven from the step controls.

Open `SHFT4.TSC` and run to `1.8` seconds. The inverter makes each
falling edge of CLK advance the register. Q1 rises at 300 ms, then CLR
clears it at 400 ms. Q1 through Q4 rise in turn from 500 to 800 ms.
With **Ideal components** off, each clocked rise includes 10 ns for the
inverter and 25 ns for the flip-flop. In **Digital Step-by-Step**, you
can change D and CLR. PRE stays high and CLK runs at 10 Hz.

Open `HALFAVCC.TSC` with the symbol library installed. Run **Digital
Timing Analysis** to `1m` (1 ms). With **Ideal components** off, Sum rises
at 200.033 µs and Carry rises at 400.015 µs. In **Digital Step-by-Step**,
hold Input_A low. Carry stays low and Sum follows Input_B after 33 ns.

A digital source connected directly to a logic indicator or an Output
probe can run without a gate. The source still needs its reference pin
where applicable. In **Digital Step-by-Step**, clock traces are read-only.

TSM version 24 keeps the second logic indicator symbol (registry 1121)
and its saved option bit. Both indicator styles observe pin 1. The option
does not change the sampled logic level.

TSM version 23 preserves coincident transitions in nonrepeating pulse
sequences. In `ad7400.TSC` and `ad7401.TSC` the source starts high, goes
low and returns high at 10 ns. Both rows remain editable and survive a
PSG file transfer. The digital trace stays high throughout.

TSM version 22 retains the reference names `GND`, `Gnd` and `DGND` on
one-pin clocks and pulse sources. These names survive pulse edits and
copying between drafts. The clock settings or pulse rows determine
digital timing. A reference name does not add a second pin.

TSM version 21 retains the digital supply voltage. The 12 V supply on
the VCC jumper drives a fixed high in digital timing. Grounding its pin
or tying it to another fixed driver stops the run. The logic models use
fixed delays independent of the voltage.
TSM version 20 adds the SN74HC00, 02, 04, 08, 10, 11, 20, 21, 32 and 86
gates, plus SN74LS04, SN74LS08 and SN7421. Reopen the native file to
recover models that an older draft marked unavailable.

TSM version 19 preserves one-pin clock and pulse sources, fixed high
sources and logic indicators. Re-export from the original TSC if an
older draft lacks these models. The FPGA example above uses four native
flip-flops. Variants containing HDL macros require additional support.

TSM version 18 saves SN74100 latches. The latch follows D while E is
high and holds the last value while E is low. It starts at X until
enabled. On the single-bit symbol, package numbers stay blank because
a 74100 has four bits per enable and the bit assignment is unverified.
TSM version 17 adds SN74LS112 JK flip-flops and SN74LS00 NAND gates.
TSM version 16 keeps the D flip-flop models, including inside nested
macros. Re-export older drawings from the native file to recover missing
models. Package numbers alone cannot select a timing model.

TSM version 15 preserves supported gate models, clock settings, pulse
sequences and direct pin contacts on digital sheets. The file keeps the
pulse repeat point and all four levels. Unsupported devices remain
unavailable. A rounded pin position cannot establish a direct connection.
Older files that already lost their models must be exported again from
the native circuit. This exchange does not include analog device models.

### Editing draft voltage and current signals

In a `.tsm` draft, open a voltage or current source's **Properties** and
select **Signal**. Choose pulse, sine, exponential, AM or FM. **Advanced
parameters** exposes pulse edge timing and sine delay, damping and phase.
Leave a pulse period blank for a single pulse. **Preview time** sets the
plot duration in seconds and accepts engineering suffixes such as `2m`.

The preview uses the same Rust evaluator as transient analysis. DC and AC
clauses remain in the value. Review the resulting source text before accepting
the signal, then accept **Properties** to commit one undoable edit. Cancel
leaves the circuit unchanged. Unrecognized syntax requires explicit replacement
in the Signal Editor. You can also keep editing the raw value. Native `.tsc`
generators retain their own signal controls.

### Placing and recording instruments

In a TIARA draft (`.tsm`), expand **Instruments** in the left component
browser. Choose an instrument and click the sheet. The original IEC-style
symbols put inputs on the left and outputs on the right before rotation.
The ammeter sits in series. For differential channels, connect both the
signal and its reference. An open reference does not imply ground.

Select a device and choose **Open** beside its reference in **Properties**.
Quick meters open directly. Placed instruments follow the schematic pins.
The bench multimeter uses a separate series ammeter for current readings.
Digital pattern outputs must connect to editable pulse inputs.

Start acquisition on the instrument, then press **Log data**. Each device
has its own log. Close the panel to leave it recording and open another
device. In **Properties**, use **Stop log**, **CSV** or **Clear log** on the
individual recording. For example, two oscilloscopes can capture different
nodes on the same simulation clock. Instruments that need different solver
modes still require separate runs.

Each log keeps its latest 65,536 values. CSV rows include the capture index,
axis, position, channel, value and unit. Signal sources log their programmed
settings. Use a measuring instrument to record the actual output.
Changing sheets stops acquisition and keeps the samples in memory. Editing
the circuit stops unattended logs. Export before deleting the instrument or
closing the document. Circuit files store the wiring and device placements.

### Using the simulated oscilloscope

Connect both terminals of each channel, open the scope and select **Run**.
Choose **Channels** to set the timebase, move a trace or read the manual
cursors. **Single** waits for one qualifying event. **Force trigger** on the
**Trigger** tab captures a waiting sweep and marks it as forced.

To compare two sine waves, connect them to CH1 and CH2, then open
**Display** and select **X/Y mode**. Equal in-phase signals form a line.
Equal amplitudes in quadrature form a circle in division coordinates when
both scales match. The optional Z input blanks samples at or below zero.
Turn X/Y off to return to the time trace. **Panes** can also show the X/Y
plot and channel results alongside the main trace.

| Task | Where to start |
| --- | --- |
| Find a short pulse | In **Trigger**, set pulse polarity, level and width. In **Analyze → Search**, step between matches on a stopped trace. |
| Capture bus traffic | Choose a bus trigger, map the signal lines to channels and configure the sampling or framing options. Use the event table to inspect decoded values and export CSV. |
| Compare filtered and raw signals | In **Math**, enable Math1, choose the input and select a filter. Set cutoff frequencies below half the sample rate. Use **Fit trace** for a new vertical range. |
| Measure a spectrum | Select **FFT** in a math slot. Set the window and frequency range. Raise the peak count to activate the marker list. Select a row to move the marker. |
| Record repeated events | In **Acquire**, select **Segments** for triggered bursts or **Record frames** for timed captures. Set the count and interval, then use the frame controls to review the recording. |
| Compare with an earlier capture | In **Files**, select a reference slot and channel, then store the trace. Save a reference file to reuse it in another session. |

**Acquire** changes the sampled signal. The optional 1 MΩ input changes
the circuit load, including when a placed scope's panel closes. The default
input is ideal. The 20 MHz channel limit needs sufficiently fast simulation
samples. **Trigger** coupling filters the event detector independently.
**Math** filters use a zero-phase frequency mask and assume a periodically
repeated record. A discontinuity at the boundary can produce ringing.
The FFT shows single-sided peak amplitudes corrected for window gain.

The virtual scope derives events from sampled simulation voltages. Choose
enough samples per bit and enough record depth to cover the full transaction.
I²C uses seven-bit addresses. Classical CAN decodes up to eight payload bytes.
Masked CAN data comparisons use the first four bytes in transmission order.
The video trigger recognizes simulated sync pulse timing. The DVM reads the
raw probe voltage independently of the displayed trace. The counter trades
time for resolution using simulated gates of 1, 10, 100 or 1,000 ms.

Each placed scope owns its controls and recording. A frame archive holds
up to 1,024 frames within 32 MiB per device. The actual capacity depends
on the record depth. Replay uses the captured settings. It does not advance
the simulation or append samples to the separate **Log data** history.
Use **Files** to save the current plot as SVG or export the visible interval
or full record as CSV. TIARA setup JSON stores acquisition and display
controls. Reference JSON stores an individual trace. Neither file changes
wiring. Save data before closing the document.

### Virtual connections

Select a wire or a component pin in a draft. In **Properties** under
**Virtual connections**, choose the pin if needed, enter a label and press
**Apply**. Use **Remove label** to disconnect it. The label joins nodes
electrically. Dashed guides appear only on selection and use the closest
wire endpoints. They do not create junctions where they cross other wires.

| Label | Electrical destination on this sheet |
| --- | --- |
| `SENSE` | All pins and wires with the same case-sensitive connection name |
| `W12` | Wire with ID 12, shown in its Properties |
| `Q1.4` | Pad number 4, or the fourth pin on a symbol without pad numbers |
| `Q1:4` | Pin literally named `4` |
| `=U+A-S-Q1:OUT` | Pin named `OUT` on the component whose full reference is `=U+A-S-Q1` |
| `@W12` | Shared name `W12` (use `@` to quote a name that looks like a path) |

For example, on a voltage divider with a source `V1` and an upper resistor
`R1`, give `OSC1`'s `CH1+` the label `R1.2` and `CH1-` the label `V1:-`.
Only the two scope pins need labels. Select either end to check the links.
Correct missing or ambiguous paths before simulation. Drafts with these
labels use TSM version 33. Native TSC sheets do not support this feature.

### Quick voltage and current readings

TIARA recognizes the native open-circuit voltage tap and current arrow
when their symbol pins are available. The tap reads the difference between
**+** and **−** without drawing current. The arrow measures series current,
positive from terminal 1 to terminal 2 in the direction of the arrow.
Select either probe to see its quick meter. A reading requires a circuit
the simulator can solve.

Select **Voltmeter** or **Ammeter** from **Instruments** to place one in a
draft. Selecting a schematic meter opens its panel in Properties. You can
also tab to its symbol and press **Enter** or **Space**. Use **Tab** to move
between controls and **Enter** or **Space** to activate a key.

- Connect **V+** to the positive node and **COM** to the reference.
  The simulated input resistance is 10 MΩ on DC and 5 MΩ on AC. It loads
  the circuit while the panel or its log is active and leaves the saved wiring intact.
- Connect an ammeter in series. Positive current flows from **A** to **COM**
  through the indicated branch. The meter adds zero series resistance.
  Include a resistor in series to simulate shunt or lead resistance.
  Correct a parallel ammeter connection before starting any quick reading.

Open several meters to compare branches on one simulation clock. Each
numbered slot remembers **DC** or **AC** independently. The virtual meters
choose an SI prefix from each measurement and show up to six significant
digits. For example, a current of `0.000025 A` appears as **25 µA**.
**Hold** freezes this panel while sampling continues. Press it again to
resume. Changing mode, editing the circuit or closing the panel releases
Hold. Switching documents closes the panels.

Quick meters and the oscilloscope can run together. During a sweep the
meters use the scope's sample window, counting the periodic boundary once.
Stopping the sweep leaves the meters running. With only quick meters active,
the solver supplies 128 equally spaced samples over one cycle of the slowest
undamped sine source, or 1 ms without one. **DC** shows the signed mean.
**AC RMS** removes the mean before computing RMS. Pulses and signals that do not complete
whole cycles can give different readings between windows. Close or stop
impedance and LCR panels before measuring voltage or current. Close all
voltage and current panels to run a passive impedance test.

### Impedance and LCR readings

To measure a passive network, open `examples/IMPPLOT.TSC` and select **ZM1**.
In a draft without an installed library, choose **Impedance meter** or
**Ohmmeter** from **Instruments** and wire both terminals across
the network. Placing or selecting the meter opens its panel in Properties,
even when the inspector is hidden. To use the keyboard, tab to the symbol
and press **Enter** or **Space**. Selecting it again returns to the last
open view. The compact panel shows
magnitude and phase. Enter a frequency such as `2 kHz` or press **Freq** to
step through the presets. **Hold** freezes the reading, **Stop** ends live
updates and **Run** resumes them. **DC Ω** is available on ohmmeters.

Each numbered panel remembers its controls. An unused slot starts at the
schematic setting. **Use schematic** restores the component's setting and
**Reset** selects the panel default of 1 kHz. Changing the panel leaves
the circuit file untouched. Select another meter to open a second panel.
Use electrically isolated test paths to avoid interference. Closing
Properties or changing documents closes the panels.

Choose **Open LCR meter** on the same component for a U1733C-style
handheld panel. **Ai** identifies the component by phase. Set the threshold
under **Ai threshold**. **ZLCR** cycles through impedance, inductance,
capacitance and resistance. Hold the key for over one second or press
**S/P** to switch between series and parallel. **D/Q/θ** selects the
secondary reading. **DCR** requires a DC-capable ohmmeter. Both panels can
watch a single meter when their test frequency and AC/DC mode match.
Use **Show impedance meter** or **Show LCR meter** to switch between
open views. Stop one view before changing the test in the other.

Choose **LCR** under **Readout** for the measured component, **R + jX**
for the real and imaginary parts of impedance, or **|Z| ∠ φ** for magnitude
and phase. **Angle** switches between degrees, radians and gon. On **Hold**
these changes redisplay the same sample. DC, relative and aggregate readings
have no corresponding AC coordinates. The Ai threshold is stored to the
nearest degree regardless of the selected unit.

Each coordinate uses its own SI prefix, so a milliohm resistance and
a megohm reactance can both be read directly. **Hold** freezes the
reading and **Next** captures the next stable sample.
**Rec** cycles through maximum, minimum,
average and current readings. **Null** subtracts a reference. **Tol** uses
the current measurement as a reference. **Limit** offers 16 factory and 16 user
sets. Confirm with **Hold** or wait three seconds. Once a reading is available,
**Cal** applies ideal open and short standards to virtual leads. This is
a simulation of fixture calibration. **Stop** ends acquisition and clears
live memory. **Reset** restores defaults, then **Run** starts the meter again.

The native title bar remains available for window movement, size, and close.
The web menu has repeat-click, outside-click, Escape, arrow-key, and Tab handling.
Tauri does not supply these web menu interactions automatically.

The component browser cancels the previous placement tool when another
unavailable type, group or model is selected. Supported basic buttons activate
their own type. Installed models require a valid preview and **Place model**.

Choose **Select** or press **S** to drag a placed component. Movement snaps to
the grid, previews during the gesture and creates one Undo step on release.
Dragging a selected component moves its selected group; locked parts stay fixed.
Escape or right-click cancels an unfinished drag.

For a standalone debug executable, without an installer:

```powershell
npm run tauri -- build --debug --features desktop,custom-protocol --no-bundle -- --jobs 2
```

The executable is `target/debug/tiara-desktop.exe` at the repository root.
`npm run desktop:build` makes a release executable. Neither command starts it.
`npm run dev` supplies a read-only browser layout preview. Editing and solving
require the desktop bridge; the preview does not simulate successful operations.

## Desktop packages

From `apps/tiara-desktop`, run `npm ci --ignore-scripts` and use the command
for the host OS. Each command builds a release for the native Rust host,
embeds the web interface and writes a package under `target/release/bundle`
at the repository root.

| Host | Command | Package |
| --- | --- | --- |
| Windows x64 or ARM64 | `npm run desktop:package:windows` | `nsis/*-setup.exe` |
| Ubuntu 24.04 x64 or ARM64 | `npm run desktop:package:linux` | `deb/*.deb` |
| macOS Intel or Apple silicon | `npm run desktop:package:macos` | `dmg/*.dmg` |

These are unsigned preview builds. The Windows installer runs for the
current user and downloads the WebView2 bootstrapper if necessary. The
packaged app uses `io.github.movgp0.tiara` for its settings. Development
builds keep their separate `.draft` profile. TINA data and external SPICE
executables remain optional runtime integrations.

The [Desktop packages workflow](../../.github/workflows/desktop.yml)
uses native runners for all six combinations. Run it from Actions, or push
changes to the workflow, installer configuration or download site on main.
Each successful job uploads its package. The site build requires all six
packages and includes `SHA256SUMS.txt`. To deploy, select **GitHub Actions**
under **Settings → Pages**, run **Desktop packages** on main and select
**Publish all six verified packages to GitHub Pages from main**. A packaging
push to main also deploys if its last commit mentions `[publish preview]`.

The [wordmark](src/brand/tiara.svg) and [app icon](src/brand/icon.svg) are
editable SVGs. The wordmark defines one via and places it at trace junctions.
After editing the app icon, run
`npm run tauri -- icon src/brand/icon.svg --output ../../.temp/icons`
and copy only `icon.ico`, `icon.png` and `icon.icns` into `src-tauri/icons`.

## Try the implemented slice

1. Select **File > Open voltage divider**. Select **Fit** to fit the circuit.
2. Select **Run DC** or press **Ctrl+Alt+D**. Equal 1 kΩ resistors divide the
   10 V source to 5 V. Under Analysis, use DC Transfer Characteristic or
   Transient to set up a sweep or time-domain run. AC Analysis > AC Transfer
   Characteristic opens the frequency sweep dialog (**Ctrl+Alt+A**). Select
   amplitude, phase, Bode, Nyquist or group delay. Inspect the Curves and Table
   tabs. **Ctrl+Alt+L** repeats the last simulation request. **F5** redraws.
   Select **Open Analysis results** in the results strip, or **View > Analysis
   results**, for the full-size surface. Its curve list separates selection
   from visibility. Zoom in uses a rectangle; 100% restores automatic ranges.
   Cursor A and B read real samples. Arrow keys move A, Ctrl+arrows move B,
   and Shift+Left/Right scrolls the X range. Escape cancels tools and keeps
   this surface open. Close returns to the editor.

   Use **File → Print…** or **Ctrl+P** in Analysis results. **Curves** prints
   the current diagram, including its grouped rows, visible traces, axes and
   annotations. **Table** prints the displayed range of up to 100 rows for
   paginated data. Use **Previous** or **Next** to select another range.
   For an archived table, choose the curve first. Cancelling the system
   dialog leaves the result open. If a live sample changes during validation,
   review the updated result before retrying.

   Select traces in the curve list and press **Ctrl+C** or choose **Edit → Copy**.
   Selection and visibility are independent, so you can copy a hidden trace.
   **Edit → Copy all** includes every diagram and trace on the active page.
   In **Table**, both commands copy tab-separated samples beyond the displayed
   row range. Each trace keeps its own X values, including repeated times.
   On a phasor table, use **Copy all** to copy every vector.

   In **Curves**, copy sends an image to the clipboard. On Windows, analog
   and digital plots also include the sample text and, when the drawing fits
   the vector size limit, an enhanced metafile. If a selection is too large
   for the clipboard, select fewer traces and retry.

   To compare runs, copy an analog curve, open the destination results tab,
   select a row in **Curves** and press **Ctrl+V**. You can rename and restyle
   the pasted curves with **Edit → Curve properties**. Paste requires the
   same TIARA session and unchanged clipboard contents. Choose **Edit →
   Remove pasted curves** to restore the diagram before saving. Comparisons
   leave the underlying simulation samples unchanged.

   To edit an impedance meter, open `examples/IMPPLOT.TSC`, select ZM1
   and choose **Edit component properties**. Set **Test frequency (Hz)**
   to `50`, then save a copy and reopen it. Each meter keeps its own
   setting. Older numeric-only files require plain decimal Hz, for
   example `200000`. The newer format in `examples/Python/Parallel p.TSC`
   also accepts `200k`. An unsupported meter layout allows label edits
   only. AC Nodal still uses its requested frequency.

   For live readings, point `TIARA_TINA_HOME` at the TINA installation
   before opening the circuit. Choose **AC** in the Interactive mode
   selector, then **Interactive AC**. Each meter shows its impedance on
   the sheet. The strip above the schematic lists the test frequency,
   impedance and admittance for each meter. Edit a frequency or component
   value to refresh the readings. **Stop AC** restores the saved labels.
   Use passive circuits with isolated test paths. Powered circuits and
   meters whose test signals could interact produce a diagnostic.

   For **Analysis > Digital Timing Analysis...**, set `TIARA_TINA_HOME` to
   the installed TINA folder and open `examples/HALF_ADD.TSC`. Run to `1m`
   (1 ms) to see Input_A, Input_B, Sum and Carry. The first rising Sum edge
   is at 200.042 µs with the modeled TTL delays and 200 µs with **Ideal
   components** selected. Save the diagram as a TDR file from Analysis
   Results. The simulator accepts scalar pulse sequences and the SN7404,
   SN7408 and SN7432 gates in this file. It reports floating inputs, buses
   and unsupported devices before publishing a diagram.
   To change Input_B, select **PSG0** and open **Edit component properties**.
   Set row 2 to `300u` and **High**, then choose **Insert** beside that row.
   Set row 3 to `0.5m` and **Low**. Times are absolute seconds from the start
   of the run. The first row defines the default level at zero. Row 2 can
   also start at zero to change that level immediately. With **Repeat** off,
   several rows can share a time. Digital timing uses the last of those rows.
   With **Repeat** on, each time after row 2 must increase. Distinct times
   must resolve to different picoseconds. Choose **OK** and run the
   analysis again. Carry rises at 300.027 µs and falls at 500.019 µs with
   the modeled delays. The label and sequence share one undo step. Saving
   the TSC preserves the sequence. Editing is available for verified
   absolute-time pulse records, including two-pin revisions `0x42` and
   `0x44` and one-pin revisions `0x41` through `0x47`. Choose
   **Low**, **High**, **Dontcare (X)** or **HighZ (Z)** for any row,
   including the default. X means undefined. Z releases the line.
   Some files, including `CNT4ASY.TSC`, store `1.0` in the unused time
   field of the default level. For non-repeating sequences the editor
   shows zero and preserves the stored field. Enabling repetition writes
   zero so playback has a valid time origin.
   The copy in `examples/1st Steps/HALF_ADD.TSC` uses the second format.
   To loop the sequence, check **Repeat** and enter a **From row** number
   before the last row. For example, repeating from row 1 in the three-row
   sequence above makes Input_B rise again at 800 µs. The last row sets
   the level at exactly 500 µs. Later samples wrap to the selected interval.
   The TSC stores the repeat setting. Negative repeat values, such as
   `0x80000006` in `MEAS/TC-0500.TSC`, play once. TIARA shows **Repeat**
   unchecked to reflect playback. Editing the rows preserves the original
   signed value. Enabling repetition replaces it with the chosen row.
   **Add New** appends a low level at zero. **Remove Last** preserves the first row and **Clear** resets
   the draft to one low level. **Load** reads a `.psg` pulse generator file.
   **Save As** writes the draft to a separate `.psg` file without changing
   the schematic. The suggested name is `noname.psg` until you load or save
   a file in this dialog. PSG files store the rows only. Times accept both
   UTF-8 and legacy Windows micro signs. Export uses engineering prefixes
   such as `250u` and falls back to decimal seconds if rounding would move
   a transition. Loading a new file, clearing
   rows or removing a row keeps the chosen repeat number for you to check
   before applying. Canceling Properties discards the draft and keeps any
   exported file. Unsupported levels and malformed files leave the draft intact.
   On the same circuit, **Analysis > Digital Step-by-Step** shows a blue 0,
   red 1, black X or green Z on each net, following the
   [TINA manual](https://www.tina.com/document/) section 4.6.7.
   **Step Forward** advances to the next transition.
   **Play** advances automatically at two events per second. Pause to change
   an input. Use the level selector for all four states. Shared inputs
   cannot be changed manually. A manual change takes effect one picosecond after the displayed
   event and replaces that input's remaining pulses. **Reset** restores the
   current schematic sequence and returns to time zero. These controls leave
   the source file unchanged. Step-by-Step requests up to 256 future event
   times per page. Each request reconstructs the circuit from time zero.
   Both that replay and a timing analysis stop with an error if the run
   exceeds one million transitions.

   Both digital commands read native clocks on supported gate circuits.
   A clock holds its initial level until the start time, then alternates
   between its two saved levels at the specified frequency and duty cycle.
   The final level takes effect at the stop time, even if an edge falls
   at that instant. Step-by-Step shows the clock as a read-only signal.
   Jumpers with the same nonempty label connect distant wire segments
   and native gate pins on the same sheet. Labels match exactly, so
   `CK` and `~CK~` remain separate. Shift-click a wire to select all
   segments of its net, including segments across a jumper. Click without
   Shift to select one segment. A bus still selects a single segment.
   Cross-coupled gates retain their state. The solver starts uninitialized
   feedback at X until an input forces a value. In `MEAS/TC-0500.TSC`
   the clock runs while unforced latch outputs stay unknown. For a reset
   and set example, open `TC-01030400 Flip-flop elements, RS flip-flop.TSC`
   under `MEAS/Digital/Digital circuits` and run to `550m`. At 600 ms the
   example releases both active-low inputs together. Ideal gates report
   non-convergence. Equal physical gate delays can produce repeated
   transitions until the run ends or the transition limit is reached.

   Open `TC-01030000 Logic Gates.TSC` in the same folder and run to
   `790m`. With **Ideal components**, XOR rises at 50 ms, stays high when
   A and B exchange levels at 100 ms and falls at 150 ms. With the SN7486
   delays enabled, those edges occur 30 ns and 22 ns later, respectively.
   The binary comparator and full adder examples also use this gate.
   In `TC-01030300 Multiplexer.TSC`, each four-input SN7420 NAND takes
   22 ns to rise and 15 ns to fall. The saved pulse program changes the
   data inputs during selection. To reproduce the companion measurement
   through 790 ms, hold C0 through C3 high throughout the run.
   The four-input CMOS 4082 AND uses the fixed 210 ns digital delay on
   each edge from `examples/Spice/74190.CIR`.

   Open `TC-01030700 Synchronous Counter.TSC` and run to `335m` with
   **Ideal components** off. All four SN74LS112 stages sample together on
   the falling clock edge. Each changes its outputs 20 ns later. RCO goes
   high at count 15. ENP falls on the 30th clock edge. The enable gate
   takes another 19 ns to respond, so the register counts once more and
   holds 1110. In ideal mode the enable and clock changes coincide and
   the affected stages show X. For **Digital Step-by-Step**, set ENP low
   between clock edges to stop counting without a timing conflict.

   In `TC-01030500 Flip-Flops.TSC`, run to `1350m` with delays enabled.
   DG_Q first goes low 7 ns after CLK rises at 24.5 ms. A changes at
   100 ms while the latch is closed. DG_Q rises 16 ns after the next
   opening at 122.5 ms. For **Digital Step-by-Step**, change A between
   30 and 40 ms to see the latch follow data while the D flip-flop waits
   for another rising edge. The NAND pair drives both RS outputs high
   while A and B are both low.

   In `TC-01030600 Asynchronous binary counter.TSC`, run to `1950m`
   with delays enabled. Each stage clocks the next, so the carry from 7
   to 8 travels through four stages in 80 ns. The decade example wraps
   after 9. Both examples assert preset at 1.9 s.

   The solver uses the strong 0, 1, X and Z subset of the
   [IEEE 1164 logic tables](https://github.com/ghdl/ghdl/blob/master/libraries/ieee/std_logic_1164-body.vhdl).
   A low input forces AND low and a high input forces OR high, even if
   another input is X or Z. Shared pulse sources may have at most one
   driver that never releases the line. Conflicting active drivers produce
   X. If all release, the line reads Z. The solver rejects tied gate outputs.
   For a transition to X, TIARA uses the rise delay from 0 and the fall
   delay from 1. For a transition from X, it uses the delay for the new
   level. These timing choices still need comparison with TINA.

   **Analysis > Fourier Analysis > Fourier Series...** opens the Series dialog.
   Enter a sampling start time, base frequency and harmonic count. Calculate
   fills the coefficient grid and copies its text to the clipboard. Draw adds
   the result page. Format and harmonic-count changes can reuse the transform;
   every changed field disables Draw until Calculate succeeds again.
   For the divider, use start `0`, base frequency `1k`, harmonics `8`, and output
   `V(2)`. Its DC coefficient is 5 V; the higher coefficients are zero. A selected
   time curve can use **Process > Fourier... > Fourier Series...** in the result
   window. Its output and initial state are fixed by that source. Run Last
   Simulation reopens the Series dialog after a Fourier result. Spectrum remains
   pending. Saved component initial values remain a named unsupported condition.
   Each successful run adds a result page. Use its tabs to switch between
   complete runs. **Page name...** keeps the entered text, including blanks.
   **Delete page** removes the active page. **Clear all...** offers Discard
   and Cancel. Plot state
   stays with each page when switching or reopening the window. The empty
   results window can also be reopened from the editor.
   Use **View > Default curve width** or **Vector label style** for persistent
   defaults. Existing results keep their width; a later run uses the new one.
   Select curves, then use **Properties...** or **Edit > Curve properties**
   to stage a title, theme/custom color, pen style, width and visibility.
   Select X or Y beside **Axis properties...** to stage ranges, linear/log
   display, divisions, precision, number format, title and fonts. Manual scale
   uses the entered limits. **Automatic axis range** resets the selected axis;
   **100%** resets both ranges and keeps their label and font choices. These
   edits are shared with the compact plots. Non-positive log samples leave gaps.
   Cancel preserves the current presentation. Both result views share these
   changes; the raw table retains the original solver column names and values.
3. Select an unlocked component. Edit its reference, position, rotation or
   value in Properties. Use Undo and Redo.
4. Select a palette component, then click the sheet to place it. Escape returns
   to selection. `R`, `C`, `L`, `V`, and `G` select palette tools.
5. Select Wire (`W`), then click its two endpoints. Wires join explicit pin
   endpoints and use the existing core connectivity rules. Escape cancels.
6. Use the wheel or `+`/`-` to zoom. The wheel keeps the point under the cursor
   fixed. Middle-drag or the Pan tool moves the view. Home fits the circuit.
7. Use the panel rail buttons to show or hide panels. Drag the panel dividers
   or focus a divider and use arrow keys to change its size. Switch themes
   with the sun button.
8. Use the component group selector to browse the installed registry. The
   Installed models tab supports search, category filters, pages and details.
   Select a concrete component, inspect the preview, then select Place component
   and click the sheet. All 39 installed registry families have a Variant
   selector, including TTL/CMOS, ideal ADC/DAC and RF families. The native
   component catalogue adds 416 IC and converter choices. Select a
   model and use Place model for catalogue parts. Native macro catalogues add
   Arduino boards, shields, modules and bridge rectifiers. Their embedded symbols
   and pins are read from the installed TSM files. AutoShape entries use a labelled
   TIARA automatic package with catalogue terminal order. Save these parts in TSM
   documents; unsupported native TSC creation and simulation stay disabled.
   Without an installation, all 15 reference groups are
   shown with the five working TIARA components.
9. Use Insert to draw a line, arrow, rectangle, ellipse, bus, input or output
   marker. For a marker, click the signal terminal first and the reference
   terminal second. Double-click the marker or select **Set Label** in
   Properties. Escape discards the draft. Undo and Redo restore accepted
   labels without moving the terminals. Older records with no caption block
   or an unsupported subtype are read-only. Stored notes and shapes are drawn
   and included in Fit. Four other
   shape modes retain the reference's explicit unsupported-geometry labels.
10. Save the circuit as a **TIARA macro (`.tsm`)**, then open it again. The core
   format retains explicit pins, component values, wires, and macro metadata.
   This is TIARA's existing JSON macro format, not an original TINA binary macro.

### Create and place a macro

1. Choose **File → New TIARA macro** to work on an editable draft. On a
   draft sheet, choose **Tools → New Macro Wizard** or press **Ctrl+Shift+M**.
2. Browse to a local SPICE library or deck (`.lib`, `.mod`, `.cir`, `.sp`,
   `.spice` or `.sub`) or a TIARA `.tsm` schematic with labeled Macro Pin
   components. Select a model if the file declares several subcircuits.
   For an example, use the `Spice/UA741.CIR` file from the TINA examples.
3. Give the macro a name without spaces. SPICE models link to the original
   file by default. **Embed source** includes the entire UTF-8 library in
   the saved macro and the containing draft. Schematic bodies are embedded.
4. Choose a generated symbol or an available matching device. Check the
   terminal list against the source. Rename or move generated pins to
   change their appearance. Choosing a different terminal swaps the two
   connections. The electrical declaration order stays intact.
5. Choose **Save and place…** and select a separate `.tsm` file. Click the
   sheet or press **Enter** to place one instance. **Esc** abandons placement
   and leaves the saved file on disk. Undo removes the instance in one step.

TIARA saves mappings in version 10 drafts. The wizard supports local files
up to 8 MiB. It refuses stale sources, ambiguous declarations, encrypted
libraries and native TINA binary macros. Native `.tsc` placement, web
downloads, and simulation of imported subcircuits remain unavailable.

### Insert a saved macro

On a TIARA draft, choose **Insert → Macro** or press **Ctrl+M**. Select
a TIARA `.tsm` macro saved by the wizard (up to 64 MiB). Move the preview
to the desired location and click or press **Enter**. Press **Esc** or
switch tools to cancel. Choose the command again for another instance.

The instance keeps its own body and pin mapping when you save the draft.
Linked SPICE libraries remain linked. If the file has no saved terminal
mapping, use **Tools → New Macro Wizard** to assign its Macro Pins first.

### Create a hierarchical block

1. On a TIARA draft, choose **Insert → Block**. Give the block a name.
2. Enter pin names on each edge, separated by commas or new lines. For
   example, put `Vcc` on top, `A, B` on the left, `Q, ~Q~` on the right
   and `GND` on the bottom. Paired tildes draw an overbar.
3. Choose **OK** to review and edit the symbol. **Skip Wizard** starts
   the symbol editor with an empty layout. Enter 1 to 512 unique pin names
   that fit on the drawing grid.
4. Choose **Place**, then click or press **Enter** on the sheet. **Esc**
   cancels placement. Select the block and use **Enter Macro** to wire
   the inner terminals. **Back to parent sheet** returns to the circuit.

Drafts containing blocks require at least version 11. **Export Macro** from the
inner sheet saves a reusable block for **Insert → Macro**. This command
supports rectangular symbols on TIARA drafts. Hierarchical simulation
and native TSC placement are still unavailable.

### Edit a placed symbol

Select one unlocked block or generated macro on a draft. Choose
**Edit → Symbol** or right-click the selection and choose **Symbol**.
Change the name or the pin lists, review the preview, and choose **Apply**.
**Cancel** or **Esc** discards the preview. **Undo** restores the symbol
and its connections together.

- To move a pin to another edge, keep its name. Attached wires follow it.
- To rename a pin, keep it in its original slot. Apply a rename before
  moving that pin or changing the number of pins on an edge.
- Disconnect a block pin on the inner and outer sheets before removing
  it. A move that would join or detach another terminal is refused.
- Generated SPICE and schematic macros keep one pin per source terminal.
  A custom layout requires TSM version 12. The source and other instances
  stay unchanged. Installed library symbols and native TSC symbols are
  outside this editor's scope.

### Insert a title block

Choose **Insert → Title Block** on an editable sheet and open a `.tbt`
template. Enter the title, revision, date and other fields shown by the
template. Check the preview and choose **Free** or a corner of the current
printable page. **OK** adds the block and selects it. Dragging a block
switches it to free placement. Double-click to edit it again.

The template and text travel with the sheet in `.tsm` drafts and supported
`.tsc` files. Drafts with title blocks use version 9, including nested sheets. They appear in Print Preview and File → Export → Picture.
Print Preview requires at least one component. If an embedded template
cannot be rendered, the sheet shows a warning and TIARA stops the print or
picture export. A stored value longer than its template limit can stay as
it is while you change other fields.

TIARA reads TBT 1.0, 1.1 and 1.2 files up to 256 KiB. Use ASCII or include
a byte order mark for UTF-8 or UTF-16LE. It accepts black, white and red
font colours in version 1.2. Standalone template editing is unavailable.

### Insert a picture

Choose **Insert → Graphics** or press **Ctrl+G** on an editable schematic.
Open a PNG, JPEG (including JPE and JFIF), BMP, single-frame GIF, EMF or WMF
file up to 64 MiB. Move the preview and click to place it. Esc cancels.
The picture is now selected. Drag it to move it, double-click to adjust
its properties, or use Undo to remove the placement in one step.
Saving the sheet embeds the picture in the draft or supported native file.

By default, TIARA stores a raster picture as a bitmap inside an EMF.
In **Editor Options**, **Save new bitmap pictures as GIF** also applies
to future Windows bitmap pastes. It leaves existing pictures and vector
metafiles alone. GIF can lose detail above 256 colours. Conversion flattens
transparency against white, except when keeping a source GIF in GIF mode.

Vector metafile previews require Windows. A WMF without a placeable header
needs window extents and uses 100 units per inch. Print Preview requires
at least one component and waits for every picture on the sheet to load.
An unreadable picture stops printing so you can correct it first.

### Export a schematic picture

Choose **File → Export → Picture** and save with a `.png`, `.emf`, `.bmp`,
`.jpg`, `.jpeg` or `.gif` extension. TIARA captures the entire active sheet
on white, including visible net labels, junctions and embedded pictures.
Selection, zoom and pan do not change the exported area. An empty sheet
has no picture to export. Wait for placed pictures and formatted text to
finish loading before exporting.

Use PNG for a lossless bitmap or EMF for scalable linework on Windows.
TIARA uses a bitmap inside the EMF when a sheet includes a picture or
the SVG exceeds 4 MiB, and on other platforms. Raster output is limited
to 2,048 pixels per side. BMP uses 24-bit colour. JPEG uses quality 95
and GIF reduces the palette to at most 256 colours.

Cancelling leaves the file and circuit alone. If the drawing changes
while the file picker is open, review the sheet and export it again.
TIARA also refuses to overwrite an open circuit through a file alias.

New/open/close operations ask before discarding unsaved changes. Save uses
the last accepted path. Save As and the first save use a native file picker
and overwrite prompt. A failed read keeps the current sheet.
Backend errors appear in the message strip.

### Measuring and ordering output curves

Open the example divider. Place an Output from the resistor midpoint to
ground and label it `Tap:2`. Place another from the midpoint to the positive
source terminal and label it `Reverse:1`. Run **DC Transfer Characteristic**
with V1 swept from 0 to 4 V in three points. At 4 V, Tap reads +2 V and
Reverse reads −2 V. Reverse appears above Tap. The Table tab keeps the
original column order. Removing both markers restores the raw sweep traces.

The [TINA v16 manual](https://www.tina.com/docs/v16/Tina%2016%20QS%20MANUAL%202025.pdf#page=348)
describes two suffixes. A single colon and an integer split individual
curves into rows. A double colon, as in `Tap::2`, keeps repeated cases of
one output together. One indexed output triggers separation. Equal indexes
sort by caption and distinct outputs keep their own rows. Choose **Row** in
Analysis results to edit the axis properties of one row. Zoom and axis edits
carry over to the compact view.

Use **View > Separate curves** to draw one row per curve across the page.
**Separate outputs** groups repeated DC and AC cases by their original
output, even after you rename a curve. **Collect curves** returns each
diagram to a shared pair of axes. These commands preserve the table order,
selection, visibility and curve styles.

Saving a computed result as TDR stores a grid, axis titles and ranges for
each row. Reopening restores the saved order and lets you edit those axes
independently. In an imported analog archive, collecting or separating
rows updates the draft for Save and Save As. Layouts that would combine
incompatible axes or split a partial coordinate system are refused.

Marker measurements work in draft DC transfer and in supported draft and
native transient runs. Transient results retain node and excitation data.
Native AC transfer applies the same ordering across parameter steps.
Native TSC DC transfer remains unavailable.

## OpenIdea design reference

Reference: [l0ng-ai/openidea](https://github.com/l0ng-ai/openidea/tree/eb633f6ca60fcae71033c3fdc3df9a834f583e62),
revision `eb633f6ca60fcae71033c3fdc3df9a834f583e62`.
The reference declares Apache-2.0. Its NOTICE also identifies third-party
JetBrains and VS Code material. No reference source, icons, logos, fonts, or
third-party assets were copied into TIARA. The following layout ideas were
implemented with new TIARA source:

| Inspected OpenIdea file | Pattern | TIARA implementation |
| --- | --- | --- |
| `src/workbench/Workbench.tsx`, `Workbench.module.css` | Frame, separate panel surfaces, central editor, status bar | `src/Workbench.tsx`, `src/workbench.css` |
| `src/workbench/toolwindows/ToolWindows.tsx`, `ToolWindows.module.css` | Side rails, panel visibility, grid sizing, resize dividers | Workbench panel grid and accessible separators |
| `src/workbench/TitleBar.tsx` | Compact project header and command controls | TIARA header, web menu, and analysis toolbar |

The draft has fixed panel positions. It does not copy OpenIdea's tool-window
registration system, drag docking, IDE plugins, code editor, or AI services.
All toolbar and component graphics are TIARA-owned SVG geometry. The native
Windows `.ico` and application PNG are generated from `src/brand.svg` with
`tauri icon`. They are executable resources, not bitmap component or toolbar
icons.

## Boundaries

| Area | Draft behavior |
| --- | --- |
| Symbol bodies | The own five-part palette keeps its SVG bodies and explicit pins. Native stock parts use installed geometry selected by their verified source class. Lines, rectangles, ellipses, quarter arcs, supported text and Picture pixel runs are projected in local grid units. Unknown classes have marked placeholders. |
| Grid | An SVG pattern fills the current sheet bounds, including after panel or window size changes. |
| Zoom and pan | One camera transform controls the drawing, grid spacing, cursor coordinates, and snapped placement. Zoom range is 25–400%. |
| Menus | All nine visible reference roots and the full nested hierarchy. Keyboard navigation, accelerators, repeat and outside dismissal. Unconnected commands remain disabled. Presentation alone does not complete their migration. |
| Components | Installed registry groups, direct components and all 39 variant families, searchable catalogue pages, model details and previews from DDB, native macros or the component catalogue. TSM placement retains exact identity and pins. Internal devices are excluded; unavailable or unresolved geometry is named. Component parameter editors and unresolved model shapes remain open. |
| Native `.tsc` | Checked component and wire edits, history, and native save. Canonical stock pins are loaded before the saved checkpoint. Snapshot reads use prepared geometry. Unsupported edits and missing geometry are named. Unchanged copies retain every original byte. |
| Draft persistence | TIARA `.tsm` format. Basic macros retain version 1. DDB catalogue identities use version 2. Registry parts, automatic packages, native macro references and component-catalogue references use version 3, including nested bodies. Older readers cannot silently discard identity. Unsupported native export is refused. |
| Drawing scope | One sheet per circuit tab. Insert → Graphics places an embedded picture. Insert → Title Block adds editable template fields. File → Export → Picture captures the full sheet. Copy and Cut capture components, wires, buses, shapes, notes, and pictures together. Paste previews the selection in the active circuit. Click to place it or press Esc to cancel. On Windows, Paste also accepts clipboard metafiles and bitmaps. Select and drag a placed picture or double-click it to edit its properties. |
| Analysis | Draft circuits support DC operating point, DC Transfer Characteristic, Transient Analysis and AC Transfer Characteristic. Supported native circuits can run DC operating point, AC nodal and transfer analyses, phasor diagrams and transient analysis. The solver checks the circuit and requested options before publishing results. An installed external simulator can handle some circuits beyond the built-in solvers. |
| Results surface | Full-size chart/table surface with all five reference menu roots and ten toolbar slots. Real curve selection, visibility, rectangle zoom, core-rule zoom out, automatic ranges, live axes/grid visibility and A/B sample cursors. All measured point columns are drawn in both views. Persistent future-curve/vector-label defaults and staged standard curve presentation are connected. Stable result identities retain presentation across status refresh and reopen. File → Print sends the current diagram or displayed table range to the system print dialog. Edit supports selected and full-page copy, tab-separated samples and temporary analog comparisons between results tabs. Phasor Diagram Copy publishes a bitmap and includes an enhanced metafile on Windows. The remaining file, processing, annotation, axis, property and advanced cursor commands are tracked in Beads. |
| Layout | Side and bottom panel sizes, visibility and the toolbar preference persist in the workbench. Open circuits use document tabs. Drag docking and the full window catalogue remain open. |

Unresolved model shapes, component parameter editors, complete native creation
schemas, remaining primitive fidelity, and full application parity
remain open work. Native shapes
retain their source pen and fill. Native text retains its position, size,
style, color, and paired overbars. Glyphs stay upright when the part rotates
or mirrors. Font measurements extend hit and fit bounds. Missing fonts,
unsupported text code pages, and unknown primitive modes are named.
Non-integral Picture extent conversion is tracked separately. Picture runs
retain source pixels; they are document content, not toolbar artwork.

Catalogue model simulation is not connected yet. The core netlist refuses
these parts by name until exact model and terminal mapping is supported. A
model called R or GND cannot become a built-in component because of its name.
Reopening without a library keeps saved pins and a marked placeholder. A
changed library pin layout cannot silently replace the saved layout.

Analysis uses the active macro sheet, as the reference does. A changed circuit
or macro scope prevents an old pending result from replacing the current
result. A failed run retains the last successful result. Cancel restores the
last accepted dialog settings. Linear main DC sweeps and linear/logarithmic
nested sweeps use the core request validation and combined case limit.
Transient supports operating-point or zero initial values. Hysteresis, fine
DC, main logarithmic spacing, saved initial conditions, switch-model mode and
hidden excitation remain explicit refusals, as on main. Curves sample large
tables for drawing and the paged table retains every returned value. Set
`TIARA_SPICE` to the absolute path of a separately installed RSpice executable
to select it explicitly. The adapter can also locate a compatible executable
beside the application or on PATH. The application builds without RSpice.
The built-in solver uses the [MIT Rust port of SpiceSharp](../../crates/spicesharp/README.md)
for supported linear DC operating points and sweeps, AC analysis, and
backward Euler or trapezoidal transient steps. Live instruments use the
same transient step as batch runs. The application supplies the time grid,
waveform breakpoints and source values. Gear, nonlinear circuits and
special startup constraints retain their existing TIARA paths.

Help opens the installed CHM file and
it is disabled when no help file is found.

AC diagrams retain the source magnitude/degree-phase table. Amplitude is in V;
Bode amplitude is in dBV (1 V reference), with a separate phase axis. Phase is
unwrapped across continuous nonzero responses. Nyquist plots real against
imaginary voltage on linear axes. Group delay is a numerical derivative of
sampled phase in seconds; a finer sweep is needed near sharp phase changes.
Zero magnitude leaves gaps in phase, Bode magnitude and delay. Frequency axes
follow the selected linear or logarithmic spacing. No selected diagrams gives
a table-only result. The Loop Gain option reports its missing probe mapping.
An AC external engine must supply paired `V(node)` and `P(node)` columns in V
and degrees. Unknown phase conventions are refused. AC sweeps are limited to
100,000 frequency samples and derived diagrams to 1,000,000 curve points.
Large curves retain sampled extrema and never connect across missing values.

Result defaults use the core's best-effort user-settings store in
`result-preferences.json` under the Tauri app configuration directory. Width is
captured when a run starts, so a setting change during a run cannot restyle it.
All five standard pen styles are supported. Curve properties seed from the
first selected curve and apply to the shared selection. Source data stays
unchanged. Offset geometry and channel bindings are not connected yet;
their controls and native validation name that gap. New vector annotations
and the complete axis property dialogs remain open work.

Native rotation and mirroring are applied once by the frontend. Hit,
selection, and fit bounds include complete projected geometry and saved pins.
A TSM layout that differs from the own symbol keeps its pins and a marked
placeholder. The frontend and Rust adapter share the body paths, bounds
and pin layout defined in `glyph/symbols/draft.json`.

Native edits are checked by encoding and decoding the complete candidate
before acceptance. The core writer repeats this check before writing files.
Stored fields, mapped record IDs, and recursive macro bodies must survive.
Refused edits retain selection, history, and saved state. Native edits use
the original record class. New R, C, L, and voltage-source palette parts use
installed native pins; they do not use the TSM layout. New native Ground
records and movement of templates with finer-than-grid positions remain
refused under `TIARA-diz.7.13.6`. Unrelated edits retain those fine positions
and unknown flag bits. Original TINA application compatibility still needs
source and live verification; the self-reader checks do not prove it.
Native Ground uses its canonical body and preserves its opaque metadata.
Ground caption, value, rotation, and mirror changes are refused until their
original representation is recovered. The Tauri transform controls are
disabled for native Ground; own TSM Ground retains transform support.

## Checks

From this folder:

```powershell
npm run build
npx playwright install chromium
npm test
```

The browser tests run headless. They mock only the Tauri transport and test the
real frontend layout and input code. They do not prove native IPC or dialog
behavior. Rust adapter tests separately exercise core edits, the actual divider
calculation, a save/open round trip, refusal behavior, and byte-preserving native
copies. Installed adapter tests check native classes, RLC wire endpoints,
prepared geometry, label collisions, and explicit TSM pin preservation. The
owned JSON fixture is compared with Rust serialization and consumed by the
frontend tests. No installed symbol pixels are stored in that fixture.
From the repository root:

```powershell
cargo fmt --all -- --check
cargo check --workspace --jobs 2
cargo test --workspace --jobs 2
cargo clippy --workspace --all-targets --jobs 2 -- -D warnings
cargo check -p tiara-desktop --features desktop --jobs 2
cargo clippy -p tiara-desktop --all-targets --features desktop --jobs 2 -- -D warnings
```

The workspace uses the stable Rust channel, with Rust 1.100.1 as the
minimum. Run `rustup update stable` if the installed toolchain is older.
The repository requests rustfmt and Clippy in `rust-toolchain.toml`.

The optional `desktop` feature keeps native Tauri dependencies out of normal
headless core/adapter tests. Cargo versions are declared in the root manifest.
The local development CSP permits Vite's inline React refresh preamble and
loopback HMR connection. The packaged CSP does not permit inline scripts.
An additional browser test applies the configured development CSP to the
actual Vite response and verifies that the workbench starts. Another test
starts the production frontend under the packaged CSP. The `custom-protocol`
build feature embeds frontend assets so the standalone executable does not
need the development server.
Keep `Cargo.lock`: Tauri 2.10.1 requires the compatible 2.10.0 runtime pair in
this lockfile. Resolving the later 2.11 runtime pair caused a compile error.

Visual review and native interaction checks remain pending. The user locked
the UI during implementation. No desktop input or visual inspection is used
to claim completion of those checks.

Historical follow-up Beads: `TIARA-diz.7.12` covers native and visual review after unlock;
`TIARA-diz.7.13` covers native library geometry and native editing.
`TIARA-diz.7.14.2` tracks remaining commands and windows, `.7.14.3` tracks
complete component workflows, and `.7.14.4` tracks remaining editor controls.

## Reference inventory

`src/reference/main-ui.json` records the former interface at the Git tree hash in the inventory. It contains 329 menu entries,
58 window kinds, 15 component groups and 295 production UI source paths with
Git object hashes. It contains no installed component data.

The inventory is a historical snapshot. A menu entry may represent a
command whose implementation is still pending.
