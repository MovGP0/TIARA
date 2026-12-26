# Serial traffic in the simulated logic analyzer

Choose **Digital events**, connect the input lanes, then open **Serial decoder**.
Select one protocol and map each signal to a different enabled lane from D0 to D15.
With **Decode only**, the lane trigger still controls the capture. Any other
**Arm on** choice replaces that trigger until you switch back. Enter comparison
values in decimal. Increase **Time/div** so the acquisition includes a complete
transfer and the requested time before and after the trigger.

Use **Single** to wait for the first qualifying event and freeze the trace.
**Run** updates the capture and **Stop** holds it. Select the end time of an event
to move cursor A to the sample that qualified it. Hover over the time to see the
start in picoseconds. Some events begin before the visible window. The decoder
uses the earlier transitions to determine how they ended.

| Bus | Inputs and interpretation |
| --- | --- |
| RS232 | Select RX, TX or both. Set baud, idle polarity, bit order, 5–9 data bits, parity and 1, 1.5 or 2 stop bits. Printable characters appear beside the hexadecimal value. |
| I²C | SCL and SDA carry 7-bit addresses, a read/write bit, data bytes and ACK or NACK. A repeated start begins another address. An unobserved bus release never counts as a stop. |
| SPI | Sample MOSI, MISO or both at the chosen SCLK edge. Set a 1–32 bit word and bit order. Use active-high or active-low chip select, or set a timeout in picoseconds between sampling edges. |
| CAN | Feed a classical CAN transceiver output, idle high. Set baud and sample position. Standard, extended and remote frames use a shared de-stuffing and CRC checker with the scope. Data matches the leading four bytes, or the whole payload if shorter, most significant byte first. |
| LIN | Set baud and expected payload length (1–8 bytes). Sync and completed frames have separate rows. Identifier parity and the classic or enhanced checksum qualify each frame. IDs 60 and 61 always use the classic checksum. |
| FlexRay | Choose A or B and 2.5, 5 or 10 Mbps. The decoder checks byte boundaries, header and channel-specific frame CRCs. The CAS and MTS symbols share a wire encoding and appear as CAS/MTS. |
| I²S | Choose SCLK, word select and data. A word-select transition starts a slot. Standard I²S delays the data by one clock. Left or right justification removes padding at the corresponding end. Compare 1–32 bit signed words on either side. |

An X or Z at a required sample remains unknown or high impedance. It cannot
qualify a data match. A record ending mid-transfer can show **Truncated** or
**No stop observed**. These two statuses alone do not trigger **Error**.

For a short SPI example, drive D0 with `0101` and D1 with `0011` at 1 MHz.
Use D0 as SCLK, D1 as MOSI, rising edges, two bits, MSB first, and a 3,000,000 ps
timeout. Set **Arm on** to **MOSI word**, enter **1**, and place the trigger at
the left edge. The two rising edges at 1 and 3 μs sample 0 then 1. The event
ends at 3 μs.

## Verification

Run `cargo test -p tiara-instrument-logic-analyzer` for synthetic transition
tests. The desktop test `ipc_analyzer_and_pattern_run_the_half_adder` exercises
the SPI example through the generator and simulated circuit. The panel tests
live in `apps/tiara-desktop/tests/serial-analyzer.spec.ts`.

The timing and checksum checks use the [LIN 2.2A specification](https://www.lin-cia.org/fileadmin/microsites/lin-cia.org/resources/documents/LIN_2.2A.pdf#page=32)
and the [FlexRay 2.1A protocol specification](https://www.plus.ac.at/wp-content/uploads/2021/02/FlexRayCommunicationSystem.pdf#page=56).
