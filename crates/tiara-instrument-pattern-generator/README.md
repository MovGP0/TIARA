# Simulated digital signal generator

Open **T&M → Digital signal generator → Simulated** on a digital circuit.
Connect each output to an editable pulse source and observe the driven net or
its downstream logic on the logic analyzer. A placed generator uses its
existing D0–D15 wiring. The two optional clock connections, C0 and C1, are
available on the panel. Each running generator owns its connected outputs
exclusively. Stop or disconnect it to restore the schematic's original
sources.

To run two placed generators together, start the first and turn on **Log
data** before closing its panel. Then open the second and select its own
schedule. Each generator keeps its wiring and event times. Closing a panel
without logging disconnects that device.

The [DG5000 User Guide, chapter 10](https://www.rigol.com/dam/global/downloads/brochures/en/user-manual/waveform-generators/DG5000_UserGuide_EN.pdf#page=180)
describes the pattern, memory, protocol and trigger controls. The following
timing and sequence conventions define TIARA's digital simulation.

## Lane patterns

Select D0–D15 to edit an individual line. Each enabled line produces one
state per clock period. Choose a constant, an alternating sequence starting
with zero, a counter bit, a clock with 50% duty cycle, or literal data
containing 0, 1, X and Z. X is unknown and Z releases the line. The selected
length is 1–4096 states. Switching protocols retains the lane data.

The PRBS presets use a Fibonacci shift register seeded with 1. Each step
outputs bit zero, then shifts the register right and inserts the XOR of the
listed bit positions at the high end. These tap positions and seed are
simulation choices. Each cycle, including every repeat and burst, restarts
at the seed. Different generators do not share register state.

| Stages | Feedback bit positions |
|---|---|
| 8 | 0, 4, 5, 6 |
| 16 | 0, 11, 13, 14 |
| 32 | 0, 1, 2, 22 |

## Memory and output modes

Enter a decimal word address from 0 to 131071 to open a group of four words.
The label above each word is its hexadecimal byte address. Type one to four
hex digits and press Enter. Unwritten words read as zero. Word 0 containing
`ABCD` supplies byte `CD` at offset 0 and byte `AB` at offset 1. Odd starting
offsets are allowed. The selected bytes must fit within 262144 bytes. TIARA
applies the protocol limit to the number of bytes transmitted.

| Mode | Maximum rate | Maximum output bytes |
|---|---:|---:|
| RS232 | 60 Mbaud | 35840 |
| SPI | 60 Mbit/s | 40960 |
| I²C | 15 Mbit/s | 10240 |
| Parallel | 100 Mword/s | 131072 |

- **RS232** drives logic levels on TX. The line idles high for one bit
  before the first low start bit. Each frame sends the low 5–8 bits of its
  byte, least significant first. Parity covers only transmitted bits. Stop
  lasts 1, 1.5 or 2 bits at high level. There is no additional inter-frame
  gap. The voltage path applies the bipolar output levels described below.
- **SPI** uses distinct clock, data and chip-select lines. CPOL selects
  the idle clock state. CPHA 0 samples on the leading edge and CPHA 1 on
  the trailing edge. The default is MSB first. LSB first is a simulation
  extension. A frame groups 1–3 bytes, with zero padding for a short final
  frame. Chip select remains inactive for one clock period between frames.
- **I²C** emits START, an optional seven-bit address and direction, the
  requested byte count, then STOP. Addressless transfers are writes. Each
  transmitted byte uses MSB first. SDA goes to Z for a slave ACK and for
  received bits. During reads the master acknowledges all but the last
  byte. Driven logic ones represent the high level. No slave response,
  clock stretching, pull-up model or bidirectional sampling is provided.
- **Parallel** sends a little-endian word per clock, padding a missing high
  byte with zeros. D0 takes bit 0 or bit 15 according to the bit order.
  Select C0 or C1 for a square clock delayed by 0, 90, 180 or 270 degrees.
  A mask always reads the selected bit of word 0, then word 1 and so on,
  regardless of data offset or order. A set bit releases every line marked
  for tri-state output for that word.

## Pod voltage output

**Digital events** targets editable logic inputs and keeps X and Z as
separate states. Voltage controls are unavailable on this path. Stop the
generator before changing the output path.

On a circuit supported by the transient solver, select **Voltage to ground**.
Choose an output node, select a pod bank and press **Run** or **Arm**.
Standalone voltage and logic patch leads are independent. Placed generators
use their existing connected pins. Use a scope, voltmeter or the logic
analyzer's voltage input on the same circuit to advance and observe the
waveform. All devices on the shared session must use compatible modes.

The [DG5000 channel controls, pp. 10-36–38](https://www.rigol.com/dam/global/downloads/brochures/en/user-manual/waveform-generators/DG5000_UserGuide_EN.pdf#page=186)
set the following ranges.

- **Digital** offers 1.8, 2.5, 3.3 and 4.0 V, a user level of 1.4–4.2 V,
  or Off. Editing the digital high also sets the analog high.
- **Analog** offers 1.4–4.9 V and an independent output switch. Setting
  analog high above 4.2 V changes digital high to three eighths of that
  value. TIARA follows the front-panel limit of 4.9 V. [Appendix C](https://www.rigol.com/dam/global/downloads/brochures/en/user-manual/waveform-generators/DG5000_UserGuide_EN.pdf#page=220)
  lists a conflicting 9.4 V maximum.
- **RS232** uses the analog bank only. Select a magnitude of 2.0–4.5 V.
  Logic 1, idle and stop use the negative voltage. Logic 0 and start
  use the positive voltage.

TIARA models a single bank of ideal ground-referenced outputs per generator.
For lane, SPI, I²C and parallel patterns, low drives 0 V and high drives
the selected voltage. Z releases the branch with zero current. Provide a
return path or pull resistor for a floating input. An active X has no
defined voltage, so the generator refuses to arm. Turning off the selected
bank stops the output. Avoid connecting two voltage sources to the same
node. The model omits output impedance, current limits and hardware rise
times.

Voltage playback starts at the current waveform clock when armed or edited.
Burst times are relative to that instant. An event in the elapsed interval
is refused. Internal steps preserve both sides of each voltage edge, including
edges between displayed samples. A batch allows up to 65,536 integration
steps. Reduce the observation window or source frequency for longer patterns.

## Timing

**Auto** starts at zero and inserts 0–30 seconds of idle time between
cycles. Zero repeats runs until the end of the observation. **Burst**
ignores the repeat and interval controls. Arming with **Internal** emits
one cycle at time zero. With **Manual** or **Simulated external**, enter
an absolute simulation time in seconds and send an event. There is no
hardware trigger input. Each accepted event emits exactly one cycle.
Events must arrive in time order and may start at the prior burst's end.
Overlapping events are refused. Stop, Reset, rearming, changing settings
or changing the wiring clears pending events. Acquisitions replay the
same accepted timeline. Extend the analyzer window to see later events.

Outside a cycle, lane data and parallel data float, parallel clocks are
low and serial lines use protocol idle levels. TIARA rounds absolute times
to picoseconds. Each device accepts up to 4096 queued events. A capture
is limited to one million simulated periods per generator and one million
output transitions across generators. Reduce the observation window,
output length or repetition count if a capture exceeds these limits.
