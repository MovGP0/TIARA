# TIARA symbol libraries

Open either [KiCad](kicad/sym-lib-table) or [CERN](cern/sym-lib-table) in the Parts Library and load a library by name. Each table uses `${KIPRJMOD}` relative to its own directory. You can also open a single `.kicad_sym` file. Footprints, 3D assets, database plugins and external simulation models are separate resources.

These data files retain their upstream licences independently of the TIARA application. TIARA maintains these copies. Upstream projects have not reviewed or endorsed the changes.

| Source | Revision | Contents and attribution |
| --- | --- | --- |
| [KiCad Libraries contributors](https://gitlab.com/kicad/libraries/kicad-symbols/-/tree/63659d9742145fe38f5a04081971d3ca3944c313) | 10.0.9 | 22,937 symbols in 223 libraries and `Simulation_SPICE.sp`, [CC BY-SA 4.0 with KiCad design exception](kicad/LICENSE.md) |
| [CERN KiCad libraries](https://gitlab.com/ohwr/cern-kicad-libs/-/tree/4195920508ceb0670d11939a9a8e62dadd9b35bd) | 41959205 | 8,377 symbols in 29 libraries, [© 2024–2025 CERN](cern/.reuse/dep5), [CERN-OHL-P-2.0](cern/LICENSES/CERN-OHL-P-2.0.txt) |

## IEC reference designators in TIARA

Choose **IEC 60617** in the Parts Library to preview the EN IEC 81346-2:2019 reference for a reviewed connector. A generic D-sub shows `X?`, a VGA signal connector shows `XGA?` and a host receptacle with separate signal and supply contacts such as SFP shows `XZA?`. An active AFBR optical converter shows `TFD?`. TIARA replaces the question mark with a number on placement. Existing schematics keep their references.

Reviewed STM32 devices and CPUs use `KEB?`. Linear amplifiers use `TFA?`. The logarithmic converters ADL5303 and LOG114 use `TFC?`, and the TS881 voltage comparators use `BAB?`.

The original KiCad `Reference` field is shared across body styles. The Properties list shows that source field. Standard and other styles keep the source prefix. Unclassified parts retain their original prefix. A reference code does not establish a safe operating voltage.

## CERN audio and LEMO connectors

Select **IEC 60617** to distinguish female sockets (open arcs, 03-03-01) from male pins (solid bars, 03-03-03). The XLR face shows the latch at the top. Pin 1 is on the right on [NC3FD](https://www.neutrik.com/media/11073/download/st-nc3fd-v.pdf?v=1) and on the left on [NC3MD](https://www.neutrik.com/media/8390/download/nc3md-v-3.pdf?v=1). G is a separate shell terminal. The [NL4MD](https://www.neutrik.com/media/8492/download/nl4md-v-3.pdf?v=1) diagram marked **PCB** shows the component side of the board. The two positive contacts are above and below the centre.

**Check old LEMO_ECG.2B.542.CLN [alt] schematics before refreshing.** The previous alternate layout had two extra pins, 11 and 12, with no corresponding footprint pads. Identify those wires before replacing the part. Pads 1–10 keep their wiring positions. Pad 9 occurs twice in the PCB drawing and has one electrical terminal. Pin 10 is the shield. The inherited signal names come from CERN. Confirm the cable assignment before wiring. [LEMO part specification](https://www.lemo.com/pdf/ECG.2B.542.CLN.pdf)

## Phone plugs and jacks

The **IEC 60617** alternative uses telephone contacts (03-03-12 and 03-03-13). The longest plug bar is the tip. The shortest is the sleeve. The inset shows the order of the metal sections. R1 is the ring closest to the tip. The labels describe physical contacts without assigning a microphone or audio channel.

A normal contact such as TN touches its matching spring when the jack is empty. The drawing shows that mechanical state. TIARA keeps T and TN as distinct wiring terminals. On dual jacks the suffix identifies the unit, and a shared G terminal appears only on unit A. Check the specific part before bonding G to S.

## Combination and loudspeaker connectors

On an XLR and phone combo, unit A shows the XLR insert around the jack opening. Unit B shows the phone contacts. The NCJ10FI normal contact GN touches G at rest. The NCJ6FA footprint has two T pads for a single tip terminal.

On speakON parts the inset identifies the polarity pairs. Read the male view from 1+ at the top, then follow the pairs counterclockwise. The socket view mirrors the pin view. The polarity diagram is schematic. Use the manufacturer drawing for drilling. A TS mark on an NLJ2 indicates the shared phone opening. It adds no extra electrical terminals.

## XLR and Phoenix connectors

In KiCad's Connector_Audio library, choose **IEC 60617 socket** or **IEC 60617 pin** for the generic XLR connectors. The XLR6 alternatives show the [5+1 insert](https://www.neutrik.com/media/8427/download/nc6md-lx-2.pdf?v=1) with contact 6 in the centre. Check the insert layout before selecting a six-pole footprint. On switched parts, unit B shows N touching NC with the connector unmated. A Neutrik part with a fixed contact type has a single **IEC 60617** alternative. Look into the keyed opening with the latch at the top. The miniature shows the mating face. The surrounding terminals keep their original wiring positions.

SH means the mating connector shell. **1 = SH + panel** identifies a bond between pin 1, the shell and the front panel. On parts with a separate G terminal, **SH** indicates a shell connection and **SH + panel** includes the front panel. For NC3FAH2-DA, NC3FAV2-DA, NC3FBH2-DA, NC3FBV2-DA, NC5FAH-DA and NC5FAV-DA, the [Neutrik grounding diagrams](https://www.neutrik.com/media/10098/download/01%20NEUTRIK%20Section%20XLR%20Connectors%20PG%20EN%20202202-V23_opt.pdf#page=28) show a separate shell and panel contact. These symbols keep G independent of pin 1. The product summaries disagree, so verify continuity on the actual part before relying on that isolation.

[NC3MAFH-PH](https://www.neutrik.com/en/product/nc3mafh-ph) and [NC3MAMH-PH](https://www.neutrik.com/en/product/nc3mamh-ph) accept a Phoenix MSTB plug. The rectangular face shows the contact count. The female and male designations distinguish PCB layouts.

## DVI sockets

The DVI-D and DVI-I dual-link symbols show the same numbered connector face in Standard and IEC 60617. Use the blade to orient the drawing. DVI-I has four extra analogue contacts around the blade. Pin 8 carries VSYNC on DVI-I and has no electrical connection on DVI-D. The IEC drawing uses open arcs for socket contacts and a separate ring for the shell. The face is a visual aid. Only the terminals at the edge connect to wires.

## ISA, PCI and PCI Express contacts

The two columns in the middle of the symbol show the contact banks on opposite sides of the card. The gaps identify the keys. ISA 16-bit has an extra bank after the first 31 contacts per side. PCI 5 V omits positions 50 and 51. Universal PCI also omits 12 and 13. On PCI Express x1, x4, x8 and x16, the key follows contact 11 on each side.

These diagrams show the arrangement schematically. Use the numbered terminals for wiring and the footprint for board dimensions.

## USB connector diagrams

The marks inside the small connector outline show the wired contacts. A stacked USB 2 Type-A part shows both sockets together. USB 3 Type-A shows one socket per unit. Mini-B and Micro-B each have five contacts and different outlines.

Read the USB-C face with row A on the left. A1 is at the bottom on receptacles and at the top on plugs. Row B runs the opposite way. Each wired VBUS and GND pad has its own mark, even where several pads share one schematic terminal. The 24-position power-only variant shows its ten connected pads. [USB Type-C specification, section 3.2.3](https://www.usb.org/sites/default/files/USB%20Type-C%20Spec%20R2.0%20-%20August%202019.pdf#page=86)

## Modular jacks

Choose **IEC 60617** to see a miniature socket with its latch on the right. The caption gives the number of positions and contacts. For example, 6P4C has six positions and four contacts. The inset illustrates the contact count. For RJ variants, especially RJ38 and RJ48, use the part datasheet to map the numbered terminals to the physical positions. The shield and any LED terminals remain separate.

## CERN I²C buffers and UART bridge

**Check existing PCA9515 schematics before refreshing the library.** Pin 8 was incorrectly labelled GND. Connect it to VCC and keep pin 4 on ground. Leave pin 1 unconnected. Verify the nets and rerun ERC. [NXP PCA9515 pin table](https://www.nxp.com/docs/en/data-sheet/PCA9515.pdf#page=3)

In the Alternate style, paired arrows indicate bidirectional SCL and SDA paths. The IN and OUT suffixes on the hot-swap buffers identify the bus segments. On the SC18IM700, SCL is an open-drain output. RESET and WAKEUP use KiCad’s native active-low input style.

## D-sub mating faces

Select **IEC 60617** on a KiCad DE9, DA15, DB25, DC37 or high-density DE15, or a single two-row CERN D-sub with 9, 15, 25 or 37 contacts. Look into the connector with the wide edge at the left. Pin 1 is at the lower left on a plug and the upper left on a socket. The rounded mating-face diagram uses four circular arcs tangent to its straight edges. On KiCad variants with an SH pin, a separate dashed outline surrounds the contacts. SH terminates on this shield. The diagram inside it has no electrical connection. The numbered inset shows mating order even on sequential `[alt]` layouts. Use the footprint drawing for the board view.

The four KiCad DA15 layouts now name pad 11 `P11` instead of `P111`. Its number and position are unchanged.

## CERN D-sub connectors

**Before updating a 26-contact D-sub**, check the full layout name. The older `Connector D-sub 26 Female [alt]` and `Connector D-sub 26 Male [alt]` each had 44 signal pins and two mounting pins. Review every wire on 27–46. In the corrected drawings, 1–26 keep their positions, 27 and 28 move to the two mounting contacts and 29–46 disappear. Update the footprint assignment and verify the nets before routing.

On 72 D-sub and HD-sub layouts, choose **IEC 60617** to show sockets as open arcs and plugs as solid bars. Dashed lines group contacts mechanically. Both drawings use passive terminals. Numbered mounting contacts appear as separate rings in the IEC view. Check the package before wiring the shell. A `NoGND` layout omits those terminals.

For footprints with signal pads only, TIARA adds six standalone CERN layouts. Choose the 9-contact plug or socket or the 25-contact plug with `NoGND` in its name. For sequential pins use the corresponding `NoGND [alt]` layout. Check existing wires to the mounting contacts before switching. If a footprint has even one numbered shell pad, keep that connection represented on the schematic.

## DIN EN 60617 comparators and line drivers

In the KiCad libraries, choose **IEC 60617** to switch from the standard view. In CERN’s KiCad 9 Operational Amplifiers library, select the second body style (**Alternate** in TIARA). A part whose name ends in `[alt]` is a separate layout with its own choice of styles.

- For a voltage comparator, read **UCOMP** inside the rectangle. **X** is the non-inverting input and **Y** the inverting input. An internal threshold appears beside Y on single-input devices. Read each comparison at the corresponding output. An underlined diamond identifies an open collector or open drain. Check the pull-up and any latch or shutdown control.
- On the [INA200 series](https://www.ti.com/lit/ds/symlink/ina200.pdf#page=14), the upper stage amplifies the shunt voltage. The lower stage compares CMPIN with 0.6 V. OUT and CMPIN are separate pins. On the [TS881](https://www.st.com/resource/en/datasheet/ts881.pdf#page=4), both packages offer the comparator drawing in `Amplifier_Operational`.
- On a line driver or receiver, a small triangle inside the rectangle indicates the direction of amplification. Each downward triangle marks a three-state output. Look for one on each output of an [MC3487](https://www.ti.com/lit/ds/symlink/mc3487.pdf). The [DS89C21](https://www.ti.com/lit/ds/symlink/ds89c21.pdf) has hysteresis on the receiver side. The [DS7820](https://www.silicon-ark.co.uk/datasheets/ds7820-datasheet-national-semiconductor.pdf#page=1) drives its output high when the strobe is low.

In `Power_Management`, the [TSM102 and TSM102A](https://www.st.com/resource/en/datasheet/tsm102.pdf#page=1) have comparator outputs on pins 1 and 16. Units 2 and 3 are op amps. Place unit 5 for the supply pins, reference input REF on 8 and shunt cathode K on 9.

For the [MAX9611 and MAX9612](https://www.analog.com/media/en/technical-documentation/data-sheets/MAX9611-MAX9612.pdf#page=11), X is 2.5 times the voltage across RS+ and RS−. Y is the SET voltage. In normal comparator mode, the pulled-up output is high for X > Y on MAX9611 and X < Y on MAX9612. The [open-drain output](https://www.analog.com/media/en/technical-documentation/data-sheets/MAX9611-MAX9612.pdf#page=13) needs an external pull-up. The comparison marks assume that optional timing and latch functions are disabled.

When refreshing old schematics, check the [LMH7324](https://www.ti.com/lit/ds/symlink/lmh7324.pdf#page=13) exposed pad 33. Its pin is passive and electrically isolated from VEE. The MAX941 ground is pin 6. The LTC6752 and LTC6754 parts with an LE/HYST pin use it for latch enable and hysteresis adjustment. Rerun the electrical rules check after updating symbols.

### CERN interface pin styles

In the [KiCad Pin Table](https://docs.kicad.org/10.0/en/eeschema/eeschema.html#pin-table), filter by **Body Style** before changing **Graphic Style**. For DIN EN 60617-12 polarity indicators, choose **Input low** (`input_low`, 12-07-03) or **Output low** (`output_low`, 12-07-04). Keep the Standard pin separate when it needs a different appearance. The pin number, contact, name and electrical type stay the same in both views. KiCad draws the wedge on the lead.

Use **Tri-state** for an output with a selectable high-impedance state. KiCad uses this electrical type for ERC. The downward triangle inside the IEC body is the separate three-state qualifier (12-09-08). The horizontal triangles indicate channel direction. Differential minus inputs retain their pair signs and plain leads.

The [SN75C1167](https://www.ti.com/lit/ds/symlink/sn75c1167.pdf#page=3) uses active-low pin 4 for both receivers and active-high pin 12 for both drivers. On the [SN65C1168](https://www.ti.com/lit/ds/symlink/sn65c1168.pdf#page=4) and [SN65LVDM051](https://www.ti.com/lit/ds/symlink/sn65lvdm051.pdf#page=2), pins 4 and 12 enable the drivers independently. Both receivers stay active. The [SN75LBC179A](https://www.ti.com/lit/ds/symlink/sn75lbc179a.pdf#page=3) has separate transmit and receive paths with no enable pins.

### CERN LVDS repeaters

- On the [SN65LVDS100 and SN65LVDS101](https://www.ti.com/lit/ds/symlink/sn65lvds100.pdf#page=3), pad 4 supplies the VBB reference. Leave pad 1 open. The 100 drives LVDS levels and the 101 drives LVPECL levels.
- The [SN65LVDS104](https://www.ti.com/lit/ds/symlink/sn65lvds104.pdf#page=16) has four independent enables. The [SN65LVDS108](https://www.ti.com/lit/ds/symlink/sn65lvds108.pdf#page=3) requires both ENM and the individual enable for each output pair. A disabled pair is high impedance.
- On the [SN65LVDS22](https://www.ti.com/lit/ds/symlink/sn65lvds22.pdf), read the select signals in S1, S0 order. With 00 both outputs repeat input 1. With 01 both repeat input 2. Use 10 for straight routing and 11 to swap the channels. The drawing labels input 1 with selector value 0 and input 2 with 1. Each driver also has its own enable.

### CERN industrial, serial and audio drivers

- The [L6374FP](https://www.st.com/resource/en/datasheet/l6374.pdf#page=12) compares all four inputs with REF on pad 11. The internal reference is 1.25 V. A high or open input on 12 puts the outputs into high impedance. The underlined diamond on DIAG denotes an open-drain output.
- Both [MC3488A](https://www.kondik.cz/user/related_files/mc3488a-d.pdf#page=2) channels invert. The conventional view uses a bubble and the rectangular view uses a wedge at each output. Check the package before placement. P1 and P1G use PDIP-8, while the D version uses SOIC-8.
- The [DRV135UA](https://www.ti.com/lit/ds/symlink/drv135.pdf#page=3) has a single input on 4 and balanced outputs on 8 and 1. The sense inputs on 7 and 2 correspond to those outputs in that order.

### CERN RS-422 and RS-485 interfaces

- The [MAX3030E](https://www.analog.com/media/en/technical-documentation/data-sheets/max3030e-max3033e.pdf#page=10) enables all four drivers when pad 4 is high or pad 12 is low. On the [MAX3094E](https://www.analog.com/media/en/technical-documentation/data-sheets/max3093e-max3094e.pdf#page=8), pad 4 enables A and C and pad 12 enables B and D. Read the alternating group numbers beside the receive arrows.
- On the [MAX3097E](https://www.analog.com/media/en/technical-documentation/data-sheets/max3097e-max3098e.pdf#page=6), pin 9 combines the three alarms. The bar with vertical end caps indicates a delay. A capacitor between pin 8 and ground sets the delay. Leave pin 8 open for the minimum delay.
- On the [MAX3280E](https://www.analog.com/media/en/technical-documentation/data-sheets/max3280e-max3284e.pdf#page=6), the positive input is A on pad 5. The receiver is always enabled.

### Selecting an LVDS receiver in CERN Analog & Interface

Choose **Alternate** to see the differential polarity, control groups and internal termination.

- The [MAX9122](https://www.analog.com/media/en/technical-documentation/data-sheets/max9121-max9122.pdf#page=1) has a nominal 107 Ω resistor across each input pair. The [MAX9173](https://www.analog.com/media/en/technical-documentation/data-sheets/max9173.pdf#page=6) needs external termination. Use `MAX9173ETE` for the exposed-pad QFN. Its pin numbers differ from those of the TSSOP.
- On the [NB3N4666C](https://www.onsemi.com/pdf/datasheet/nb3n4666c-d.pdf#page=3), either enable can turn the outputs on. On the [ADN4668](https://www.analog.com/media/en/technical-documentation/data-sheets/adn4668.pdf#page=11), both enable conditions must hold. The number 1 next to each signal arrow links it to EN1.
- The [NBA3N012C](https://www.onsemi.com/pdf/datasheet/nba3n012c-d.pdf#page=2) has a 100 Ω resistor between pads 3 and 4.

### CERN differential line interfaces

In `Analog & Interface`, choose **Alternate** for the DIN EN 60617 drawing. The numbers next to the signal arrows refer to the matching EN control.

- On the [DS90LV012A and DS90LT012A](https://www.ti.com/lit/ds/symlink/ds90lt012a.pdf#page=3), pin 3 is positive and pin 4 negative. Pin 3 is at the bottom of the pair on the LV and at the top on the LT. The LT includes a 102 Ω typical termination.
- Use `SNx5LVDx390` for SN75LVDS390D and `SNx5LVDT390` for SN75LVDT390D. The [T version](https://www.ti.com/lit/ds/symlink/sn65lvds390.pdf#page=18) includes four 110 Ω terminations. Pin 16 enables channels 1 and 2. Pin 9 enables 3 and 4.
- The [SN75172](https://www.ti.com/lit/ds/symlink/sn75172.pdf#page=10) enables all channels when either G is high or the active-low input is low. The [DS90LV048A](https://www.ti.com/lit/ds/symlink/ds90lv048a.pdf#page=11) requires EN high and the active-low input low or open.

### CERN LVDS channels

Choose **Alternate** in the CERN `Analog & Interface` library. Each horizontal triangle indicates the direction of signal flow. The + and − signs identify the two legs of a differential pair. A downward triangle marks an output that can go high impedance.

- On the [SN65LVDS1DBV](https://www.ti.com/lit/ds/symlink/sn65lvds1.pdf#page=3), drive D on pad 5. Y on 4 follows D and Z on 3 is its complement. On the [SN65LVDT2D](https://www.ti.com/lit/ds/symlink/sn65lvdt2.pdf#page=4), leave 3, 4 and 6 open. The LVDT2 and [LVDT388A](https://www.ti.com/lit/ds/symlink/sn65lvdt388a.pdf#page=18) drawings include a 110 Ω resistor across each input pair.
- The [SN65LVDS348](https://www.ti.com/lit/ds/symlink/sn65lvds348.pdf#page=3) requires EN high and the inverted enable low or open. On the [SN65LVDS391](https://www.ti.com/lit/ds/symlink/sn65lvds391.pdf#page=4), pin 1 enables channels 1 and 2, and pin 8 enables 3 and 4. EN1 and EN2 refer to the numbered groups within each unit.
- On the [SN65LVDS1050](https://www.ti.com/lit/ds/symlink/sn65lvds1050.pdf#page=1), drivers point right and receivers point left. Pin 12 high enables both transmitters. Pin 4 low enables both receivers.

### CERN differential receivers and line drivers

The [NE521](https://www.onsemi.com/download/data-sheet/pdf/ne521-d.pdf#page=2) compares A with B when the common strobe S and the corresponding channel strobe are high. Low S forces both outputs high. Low 1G or 2G forces that channel high. On the [TLV3604](https://www.ti.com/lit/ds/symlink/tlv3604.pdf#page=3), X and Y follow pins 3 and 4 even when the layout reverses. Pin 1 is the noninverting output.

In CERN’s `Analog & Interface` library, choose **Alternate** for the DIN EN 60617 drawing. The [THS6042](https://www.ti.com/lit/ds/symlink/ths6042.pdf#page=1) here is the eight-pin SOIC (D). Use the separate `Operational Amplifiers` layout for the PowerPAD (DDA) package. D1 has its positive input on pin 3 and D2 on pin 5.

- On the [LM306](https://www.ti.com/lit/ds/symlink/lm306.pdf#page=1), either strobe low drives the output high. X follows pin 2, even in the layout with the inverting input above it. On the [LM361M](https://www.ti.com/lit/ds/symlink/lm361.pdf#page=2), each low strobe forces its own output low.
- On the [MAX4374 and MAX4375](https://www.analog.com/media/en/technical-documentation/data-sheets/MAX4373-MAX4375.pdf#page=9), COUT1 can latch. COUT2 follows the second comparator continuously. With an external pull-up, COUT2 is high above 600 mV on MAX4374 and below 600 mV on MAX4375.
- On the [LTC5564](https://www.analog.com/media/en/technical-documentation/data-sheets/5564fc.pdf#page=10), VP is the internal peak detector signal before amplification. LEN high holds VCOMP. VOUT continues to follow the detector.

On the [LT1739](https://www.analog.com/media/en/technical-documentation/data-sheets/1739fas.pdf#page=7) and [LT6300](https://www.analog.com/media/en/technical-documentation/data-sheets/6300f.pdf#page=7), place unit 3 for supplies and bias control. Both outputs go high impedance in shutdown. Connect the [LT1739 exposed pad](https://www.analog.com/media/en/technical-documentation/data-sheets/1739fas.pdf#page=2) to V−.

Twenty additional layouts come from [CERN revision 91d41b8e](https://gitlab.com/ohwr/cern-kicad-libs/-/tree/91d41b8e333f38b67f7a79947e9d53bbd20ddf6b). They are separate from the 8,377 original CERN imports. Check these connections when replacing an older symbol.

- The [THS6204IPWP](https://www.ti.com/lit/ds/symlink/ths6204.pdf#page=3) has four channels. Outputs 23, 20, 17 and 14 correspond to D1 through D4. Each adjacent pair shares bias controls. The exposed pad is isolated.
- The [TLV7031QDBV](https://www.ti.com/lit/ds/symlink/tlv7031-q1.pdf#page=3) has a push-pull output on pin 1. In either layout X is pin 3 and Y is pin 4. The step inside the rectangle indicates hysteresis.
- On [OPA593](https://www.ti.com/lit/ds/symlink/opa593.pdf#page=3), rewire the old seven-pin alternate. Connect pins 6 and 13 to V−. The two active-low flags need pull-ups. On [INA293B](https://www.ti.com/lit/ds/symlink/ina293.pdf#page=3), remove the old alternate’s REF wire. OUT is pin 1.
- Use the ten-lead MSOP for [AD8271](https://www.analog.com/media/en/technical-documentation/data-sheets/AD8271.pdf#page=7). Pins 1–4 are resistor terminals P1–P4. The negative supply goes to pin 5. For [AD8274](https://www.analog.com/media/en/technical-documentation/data-sheets/AD8274.pdf#page=5), connect pin 5 to OUT for gain ½. Use AD8274_a and connect pin 2 to OUT for gain 2.
- On [QPL1823](https://www.qorvo.com/products/r/ra007063#page=21), leave 1, 6, 10 and 12 open. Ground 3, 4 and 13. On [TQP3M9018](https://www.qorvo.com/products/r/ra004860#page=8), use grounded lands for all fourteen pins marked NIC.

On the [AD8145](https://www.analog.com/media/en/technical-documentation/data-sheets/ad8145.pdf#page=8), units 1–3 receive the red, green and blue channels. Units 4 and 5 are comparators with hysteresis. In the alternate view, X is the lower, noninverting input. Y is the upper, inverting input. Place unit 6 for power and the active-low disable control.

- Both AD8273 layouts put 12 kΩ at the inputs and 6 kΩ at the sense and reference pins. Check older AD8273_a drawings where the values were reversed.
- Review no-connect pads after updating AD8494, ADA4312-1 or ADA4004-4ACPZ. On the [ADA4312-1](https://www.analog.com/media/en/technical-documentation/data-sheets/ada4312-1.pdf#page=5), place unit 3 for the supplies, shutdown control, current adjustment and thermal pad. On the [ADA4004-4ACPZ](https://www.analog.com/media/en/technical-documentation/data-sheets/ADA4004-1_4004-2_4004-4.pdf), connect pad 17 to V−.
- For the [ADA4870ARRZ power SOIC](https://docs.rs-online.com/d7bb/0900766b814c1b06.pdf#page=7), TIARA connects feedback pad 8 and output pads 14–17 internally. The fault signal on pad 2 is an analog output. Bias the [AD8376](https://www.analog.com/media/en/technical-documentation/data-sheets/ad8376.pdf#page=6) open-collector outputs externally.

### KiCad UART line transceivers

**Check the THVD1450 footprint before refreshing a board.** Earlier copies assigned VSON to THVD1450DR. TI lists [THVD1450DR as SOIC-8](https://www.ti.com/product/THVD1450/part-details/THVD1450DR). If the board uses VSON, replace that symbol with **THVD1450DRB** and verify its footprint, the order code in the BOM and the new pad 9 connection. The [thermal pad](https://www.ti.com/lit/ds/symlink/thvd1450.pdf#page=5) has no internal electrical connection. Solder it to the board. TI recommends connecting it to GND for heat transfer.

For the half-duplex parts derived from LTC2850xS8, pin 6 is A and pin 7 is B. Pin 1 (RO) can go high impedance. The [THVD1400 and THVD1420](https://www.ti.com/lit/ds/symlink/thvd1420.pdf) have one-eighth unit load, allowing up to 256 receivers within the bus loading limit. Their data rates differ at 500 kbps and 12 Mbps respectively.

On the half-duplex [SN65HVD178x](https://www.ti.com/lit/ds/symlink/sn65hvd1780.pdf#page=4), A and B share the transmit and receive paths. DE high enables the driver. Pull RE low to enable the receiver. When RE is high the receiver output on pin 1 goes high impedance. The IEC view shows the two enables separately.

For full duplex, the [THVD1451](https://www.ti.com/lit/ds/symlink/thvd1451.pdf#page=6) has always-active paths. Wire A and B to the incoming pair and Y and Z to the outgoing pair. The inversion marks belong on B and Z. Check the part suffix before choosing the data rate. [MAX3488 and MAX3490](https://www.analog.com/media/en/technical-documentation/data-sheets/MAX3483-MAX3491.pdf) share this pinout, with rates of 250 kbps and 10 Mbps respectively.

### KiCad Interface drivers and receivers

**Check the supply before using an older AM26LS31 schematic.** All five [AM26LS31](https://www.ti.com/lit/ds/symlink/am26ls31.pdf) packages use **5 V** on VCC, pad 16. The old description incorrectly specified 3.3 V. The [AM26LV32](https://www.ti.com/lit/ds/symlink/am26lv32.pdf) receiver uses 3.3 V and has a reduced common-mode range.

- The [SN65LVDS1 driver](https://www.ti.com/product/SN65LVDS1) supports 630 Mbps. The [SN65LVDS2 and SN65LVDT2 receivers](https://www.ti.com/lit/ds/symlink/sn65lvds2.pdf#page=3) support 400 Mbps. Only the LVDT2 has the internal 110 Ω resistor. Check any nets connected to the SOIC versions’ NC pads before refreshing the symbols.
- On the [FIN1019](https://media.digikey.com/pdf/data%20sheets/fairchild%20pdfs/fin1019.pdf#page=1), the upper section receives when RE is low and the lower section transmits when DE is high. On the [LTC1519](https://www.analog.com/media/en/technical-documentation/data-sheets/15189fa.pdf#page=5) and [LTC1689](https://www.analog.com/media/en/technical-documentation/data-sheets/16889fa.pdf#page=5), each pair has an active-high enable. Place unit 3 for the supplies.
- For the [TB5D](https://www.ti.com/lit/ds/symlink/tb5d2h.pdf) and [TB5R](https://www.ti.com/lit/ds/symlink/tb5r1.pdf) families, E1 low and E2 high disables the outputs. The TB5R1 has 50 mV of hysteresis. The TB5R2 uses a −125 mV threshold offset.

### CERN line drivers and receivers

Choose **Alternate** for the DIN EN 60617 drawing in `Analog & Interface` and `Standard Logic`. The two styles use the same connection points.

- Check **EN** before sharing a bus. Either asserted enable turns on an [AM26C31](https://www.ti.com/lit/ds/symlink/am26c31.pdf#page=12). The [DS90LV047A](https://www.ti.com/lit/ds/symlink/ds90lv047a.pdf#page=13) and [SN65LVDS047](https://www.ti.com/lit/ds/symlink/sn65lvds047.pdf#page=1) require EN high and the active-low enable low or open.
- Recheck pin 13 of the [DS26C32ATM](https://www.ti.com/lit/ds/symlink/ds26c32at.pdf#page=2) when updating an older drawing. Pin 13 is OUTB. Pin 5 is OUTC.
- On the [74240](https://assets.nexperia.com/documents/data-sheet/74HC_HCT240.pdf#page=2) and [74244](https://assets.nexperia.com/documents/data-sheet/74HC_HCT244.pdf#page=2), each group of four has its own active-low enable. The 240 inverts the signal. Compare pin numbers when switching to the `_a` layouts. Their second bank starts at pin 11 with A1, while the zero-based layouts start at pin 17 with A0.

### CERN Standard Logic variants

- On the [75LBC179](https://www.ti.com/lit/ds/symlink/sn75lbc179.pdf#page=3), **Y on pin 5 follows D. Z on pin 6 inverts D.** An older standard drawing put the bubble on Y. Check the actual pin numbers before changing a board. B on pin 7 is the inverting receiver input.
- The [EP16](https://www.onsemi.com/download/data-sheet/pdf/mc10ep16-d.pdf#page=2) and [EP16VA](https://www.onsemi.com/download/data-sheet/pdf/mc100ep16va-d.pdf#page=2) differ in input bias and output gain. Choose `100EP16VA` for the high-gain part. VBB is a reference output. Leave it open when unused.
- Choose `74HC7541D` for [Schmitt-trigger data inputs](https://fritzler-avr.de/HP/TTL/74HC7541.pdf#page=1) and `74541_a` for the [CD74ACT541E](https://www.ti.com/lit/ds/symlink/cd74act541.pdf#page=3). Each needs both enables low. On the [74162244](https://www.onsemi.com/download/data-sheet/pdf/74lvth162244-d.pdf) and [742244ABQ](https://assets.nexperia.com/documents/data-sheet/74LVC2244A.pdf#page=2), each numbered enable controls four channels. Match EN1 to the outputs marked 1, EN2 to 2 and so on. The resistance shown is internal.
- Pad 21 is a separate contact on the exposed-pad layouts. Follow the exact package instructions. For instance, [Nexperia’s 74LVC2244ABQ](https://assets.nexperia.com/documents/data-sheet/74LVC2244A.pdf#page=3) allows the land to float or connect to GND.

## Before reimporting Regulator_Linear

**Check LDK130PU board nets after reimport.** [ST table 1](https://www.st.com/resource/en/datasheet/ldk130.pdf#page=6)
recommends grounding DFN6 pad 5 even though it is internally unconnected.
The updated symbols place pad 5 on the same ground connection as pad 2.
Verify both pads are routed to ground on existing boards. Leave unused
bypass pins unrouted.

**Review NCP163 WLCSP boards before changing footprints.** The
[onsemi drawings](https://www.onsemi.com/download/data-sheet/pdf/ncp163-d.pdf#page=21)
specify [0.15 mm pads for 567KA](kicad/TIARA.pretty/WLCSP-4_0.64x0.64mm_Layout2x2_P0.35mm_Pad0.15mm.kicad_mod)
and [0.20 mm pads for 567JZ and 567XW](kicad/TIARA.pretty/WLCSP-4_0.64x0.64mm_Layout2x2_P0.35mm_Pad0.2mm.kicad_mod).
Load the [TIARA footprint table](kicad/fp-lib-table) and confirm
the 0.035 mm radial mask expansion with your fabricator. The two
unconfirmed 514 codes keep their old footprint. Verify the full order
code and pad diameter before using either.

**Recheck ROHM BDxxFC0WFP boards.** The previous TO-252-4 footprint
has 1.14 mm pitch. The [ROHM drawing](https://fscdn.rohm.com/en/techdata_basic/ic/package/Jisso_TO252-5-1-2_Rev004s_E2%28MSL1%29.pdf#page=6)
specifies 1.27 mm. Load the [TIARA footprint table](kicad/fp-lib-table)
and verify the [new land pattern](kicad/TIARA.pretty/ROHM_TO252-5_TabPin3_P1.27mm.kicad_mod)
on existing boards. Pad 3 is the ground fin only. The trimmed centre
lead has no land. Review paste coverage with your assembler. The GA3,
GA5 and FC0 regulators specify overcurrent protection and thermal
shutdown. Do not rely on the previous overvoltage protection claim.

**Check NDP6802SF boards before fabrication or power-up.** The previous
symbols for `NDP6802SF-33`, `NDP6802SF-50` and `NDP6802SF-A2` reversed
the input and output pad numbers. The [SF three-lead diagram and table](https://datasheet.lcsc.com/datasheet/pdf/408289d9de72ed18b68ae60283d7f306.pdf?productCode=C20415513#page=3)
show **1 IN, 2 GND, 3 OUT**. The correction keeps the input on the left
and output on the right, so the drawing can look familiar even when the
pad numbers differ. Existing schematics can retain embedded copies.
Refresh or replace the symbol and verify the schematic nets, PCB pad
assignments and routed connections. The MC78L, L78L and MCP1804 MB
parts retain 1 OUT, 2 GND, 3 IN.

**Check the device revision before connecting pin 4 on TPS730.** On
the [fixed-output five-pin version](https://www.ti.com/lit/ds/symlink/tps730.pdf#page=3),
older chips use a noise reduction capacitor on pin 4. New chips have
no internal connection there. The library keeps the passive `NR` pin
for existing designs. The TPS793-EP bypass pin now has the passive
type as well. Adjustable feedback pins keep their input type.

**Allow sufficient headroom for AP2112.** Its recommended supply range
is 2.5–6 V. The minimum voltage used to measure line regulation varies
with output voltage. The descriptions now give both ranges. Check the
[dropout specifications](https://www.diodes.com/datasheet/download/AP2112.pdf#page=4)
for your load current.

**Distinguish the two TLV713 outputs.** `TLV713185PDBV` supplies 1.85 V.
Its previous description showed 1.8 V, the rating of `TLV71318PDBV`.
Check the [TI output options](https://www.ti.com/product/TLV713P)
before ordering. The symbol identifiers, footprints and wiring are unchanged.

**Check current ratings and ordering codes on LP2985 and TC designs.**
The TC2185 3.0 V description previously said 50 mA. The correct rating is
150 mA. KiCad's `VxCTTR` suffix is part of the library name. Use the
[Microchip ordering table](https://ww1.microchip.com/downloads/en/DeviceDoc/21662F.pdf#page=17)
to select the actual code, such as `TC2185-2.8VCTTR`. For LP2985, the
3.1 V entry points to LP2985-N and 10 V requires legacy silicon. Pin 4
on LP2985, TC2014, TC2015 and TC2185 now accepts a reference bypass
capacitor without requiring an input driver.

**Review pin 4 on AP131, MIC5205, MIC5219 and SPX3819 designs.**
The fixed-output parts use a passive `BP` terminal for a reference bypass
capacitor. Check any driver you added to satisfy an input-pin warning.
The adjustable parts still use `ADJ` as a feedback input. Pin positions
and default footprints are unchanged. For MIC5219 in SOT-23-5, 500 mA
is a peak rating. Check the [package and thermal limits](https://ww1.microchip.com/downloads/en/DeviceDoc/MIC5219-500mA-Peak-Output-LDO-Regulator-DS20006021A.pdf)
before choosing the load current.

**Check L79L output voltages before ordering.** Older descriptions listed
−5 V for every ST package. L79L08, L79L12 and L79L15 specify −8 V, −12 V
and −15 V respectively. Match the design to the full part code and check
the [ST electrical characteristics](https://www.st.com/resource/en/datasheet/l79l.pdf#page=6).
For TO-92 parts, measure the lead spacing before choosing a footprint.
The default inline footprint has 1.27 mm pitch. The wide version has
2.54 mm pitch for formed leads.

**Use the CB suffix for new MCP1703A SOT-23A designs.** TIARA adds
nine CB entries to the 22,937 original KiCad symbols. For example, choose
`MCP1703Ax-330xxCB` for the 3.3 V variant. Old MCP1703A TT references still
resolve. Check the [ordering table](https://ww1.microchip.com/downloads/en/DeviceDoc/20005122B.pdf#page=29)
against your bill of materials before switching to the same voltage in CB.

Both names now select `Package_TO_SOT_SMD:SOT-23-3` for the
[1.63 mm nominal body](https://ww1.microchip.com/downloads/en/DeviceDoc/20005122B.pdf#page=18).
Check the land pattern before updating an existing board. The MCP1700 TT
uses the narrower `SOT-23`. Its package code stays TT.

**Review the land pattern on existing AP2127N3 boards.** The 1.2 V and
1.5 V symbols now default to `Package_TO_SOT_SMD:SOT-23-3`. They previously
selected `TSOT-23`, which has different pad positions. Compare the board and
stencil against the [manufacturer's suggested layout](https://www.diodes.com/assets/Datasheets/AP2127.pdf#page=21)
before updating footprints. Pin numbers and schematic positions stay the same.

**Check the enable signal on APE8865U4 regulators.** Pin 1 enables the
regulator when high. The previous overbar on `EN` indicated the opposite.
For U5 and Y5, pin 3 still indicates active-low shutdown. Pin 4 is the
`BP` reference bypass connection, previously labeled `BYP`. Refresh cached
symbols and review any mappings by pin name. Pin numbers and positions
are unchanged. [Package diagrams](https://www.tme.eu/Document/ced3461ed31ea70a3c416fb648e0cde7/APE8865-3.pdf#page=3)

**Review pin 1 on existing `LD1117V` designs.** The previous symbol called
this pin ground. ST identifies it as the [adjustment input](https://www.st.com/resource/en/datasheet/ld1117.pdf#page=6).
Refresh the symbol and verify the feedback network against the intended
output voltage. The pin positions are unchanged. The fixed `LD1117V18`,
`LD1117V33` and `LD1117V50` still use pin 1 for ground.

**Check designs that use `TPS76329`.** The previous entry described a 2.8 V
regulator under the wrong name. The corrected library uses `TPS76328` for
the [2.8 V part listed by TI](https://www.ti.com/lit/ds/symlink/tps763.pdf#page=6).
An exact lookup of `Regulator_Linear:TPS76329` will fail after the update.

Confirm the intended output voltage against your design and bill of materials.
Only if the design calls for 2.8 V, change the symbol reference to
`Regulator_Linear:TPS76328` and check its value and connections. Otherwise
select the correct regulator for your circuit. This update leaves existing
schematics untouched.

## Using a KiCad database library

1. Open **Parts library** and load the symbol libraries that your database references. Their nicknames must match the database. For example, a row that uses `Device:R` needs the `Device` library. You can load footprint libraries separately for pad checks.
2. Choose **Open library file…** and select a [KiCad database profile](https://docs.kicad.org/10.0/en/eeschema/eeschema.html#database-libraries) with the `.kicad_dbl` extension. You can also load an enabled **Database** entry from a local `sym-lib-table`. Check the part key, source symbol, field mappings and exclusions. Inspection works offline.
3. Check the destination and credentials in the trusted source file. Choose **Connect and import…** and confirm the native prompt to read the mapped columns through an installed ODBC driver. Use a read-only account. The profile can use a DSN or an installed driver name in a connection string. A connection string takes precedence. Login details stay in the native application.
4. Search the imported snapshot by part key or field value. A sub-library named `Resistors` with key `R47` produces `Resistors/R47`. Global keys and unnamed sub-libraries use `R47` directly. Placement preserves the base drawing and terminals with the mapped fields, footprint, SPICE assignment and exclusion flags.

TIARA accepts configuration versions 0 and 1. The inspector reports KiCad's display preferences. TIARA uses its own schematic labels. The catalogue holds a session snapshot without background refresh or database writes. A missing source symbol, invalid exclusion flag or duplicate key cancels the entire import. Resolve the cause and retry. The session limit is 50,000 entries. Local KiCad symbols are stored separately in the [persistent symbol library](../apps/tiara-desktop/README.md#saved-symbols). A database import also limits row data to 32 MiB and expanded source symbols to 128 MiB.

## Using a KiCad HTTP library

1. Choose **Parts library → Open library file…** and select a [KiCad HTTP profile](https://docs.kicad.org/10.0/en/eeschema/eeschema.html#http-libraries) with the `.kicad_httplib` extension. You can also load an enabled **HTTP** entry from a local `sym-lib-table`. Opening the profile reads its settings offline.
2. Check the displayed server. Choose **Connect to library…** and review the native confirmation before allowing TIARA to send the profile token. Use trusted profiles with HTTPS. Plain HTTP is available only on loopback. Keep files containing tokens out of source control.
3. Pick a category and select **Browse parts**. Search by name, ID, description or field value. If more than 200 parts match, refine the filter. Load the referenced symbol library under its expected nickname, then choose **Import part** to fetch that part’s full details. TIARA keeps its local artwork and applies the remote fields, footprint and exclusion flags.
4. Use **Place on draft** as for any other library symbol. To end access, select the profile again and choose **Disconnect**. This clears the cached lists. Imported symbols remain available locally. Closing the parts dialog leaves the session authorized until you disconnect or quit TIARA.

TIARA supports the [KiCad REST v1 API](https://dev-docs.kicad.org/en/apis-and-binding/http-libraries/index.html). It uses direct requests to the configured server and refuses redirects. The category and current part lists refresh on a browse request after the configured cache intervals. TIARA defaults to 600 and 60 seconds respectively. Each response is limited to 4 MiB. Remote edits, background synchronization and automatic replacement of existing symbols are unavailable.

## Simulating a placed symbol

Open a draft, place a library symbol and wire its terminals to scalar nets. Inspect **SPICE assignment** in the parts library. TIARA reads the saved [KiCad simulation fields](https://docs.kicad.org/10.0/en/eeschema/eeschema.html#simulation-model-editor) and checks the physical pad numbers each time it generates the netlist. For example, `Sim.Pins` set to `2=+ 1=-` makes pad 2 the positive terminal even if pad 1 appears first in the drawing.

| Sim.Device | Sim.Type | Sim.Params |
| --- | --- | --- |
| `R`, `L`, `C` | Empty | Positive `r`, `l` or `c` |
| `V`, `I` | `DC` | `dc` |
| `V`, `I` | `SIN` | `ampl`, `f` and optional `dc`, `td`, `theta`, `phase` |
| `V`, `I` | `PULSE` | `y1`, `y2`, `tr`, `tf`, `tw`, `per` and optional `td` |
| `V`, `I` | `EXP` | `y1`, `y2`, `td1`, `tau1`, `td2`, `tau2` |
| `V`, `I` | `PWL` | Quoted, increasing time and level pairs such as `pwl="0 0 1u 5 2u 0"` |

For an ideal passive or DC source, edit **Value** on the placed part when the principal parameter is absent. An explicit parameter takes precedence. Enter `4k7` for 4700 Ω, `1M` for one million or `1m` for one thousandth. Add `ac=1 ph=30` for a unit small-signal drive at 30 degrees. Omitting `ac` gives zero AC drive. For a sine source, `dc` also sets the waveform offset. The other transient sources accept an optional DC bias for operating-point analysis.

The **Simulation_SPICE** library includes voltage and current sources with explicit assignments. A reference or drawing alone cannot establish the model. Excluded symbols produce no device card. Missing or conflicting maps, extra parameters, expressions and unsupported devices produce diagnostics. Checking a local subcircuit interface does not authorize loading its file during a simulation.

### Voltage-controlled sources and differential probe

In **Simulation_SPICE**, `ESOURCE` sets the output voltage to the gain times the control voltage. `GSOURCE` sets the output current in amperes using a transconductance in siemens. Pins 1 and 2 form the positive and negative output pair. Pins 3 and 4 sense the positive and negative inputs. For both symbols TIARA accepts a single numeric multiplier in the KiCad `Sim.Params` field, for example `type="E" model="-2"`. Arbitrary raw statements and nonlinear gains are unsupported.

For a differential voltage measurement, select **VOLTMETER_DIFF**, choose **Bind local model…** and select [Simulation_SPICE.sp](kicad/Simulation_SPICE.sp). Wire the two inputs and measure pin 3 relative to ground. With −2 V on pad 1 and +3 V on pad 2 the probe outputs −5 V.

### Semiconductor models

Each mapped semiconductor gets its own local `.MODEL` card. TIARA binds the model and instance parameters together for operating points, DC sweeps, AC and transient analysis. For example, the **Simulation_SPICE** diode specifies `rs=50m cjo=10p`, giving a series resistance of 50 mΩ and zero-bias capacitance of 10 pF. Changing the displayed part value does not select a different semiconductor model.

| Sim.Device | Sim.Type | Model terminals in SPICE order | Example Sim.Params |
| --- | --- | --- | --- |
| `D` | Empty | `A K` | `is=2p n=1.5 rs=20` |
| `NPN`, `PNP` | Empty or `GUMMELPOON` | `C B E`, optional `<S>` | `bf=150 area=2` |
| `NJFET`, `PJFET` | `SHICHMANHODGES` | `D G S` | `beta=2m vto=-2` for an N-channel part |
| `NMOS`, `PMOS` | `MOS1` | `D G S B` | `kp=200u vto=1 w=8u l=2u` for an N-channel part |

Wire the fourth pad of a substrate symbol explicitly. TIARA checks all pads, including the [optional bipolar substrate](https://docs.kicad.org/doxygen/sim__model__ngspice__data__bjt_8cpp_source.html) when present. The three-pin **Simulation_SPICE** power MOSFETs specify `VDMOS`. That family is currently unsupported. Use **NMOS_Substrate** or **PMOS_Substrate** only when a four-terminal level-one MOSFET describes the circuit.

### Bind a semiconductor from a local file

In the Parts Library, select a symbol with one of the assignments above. Use **Bind local model…** to choose a file of standalone `.MODEL` declarations. TIARA uses the symbol’s `Sim.Name` when present. Otherwise, enter the model name for a file with several declarations or leave the name blank for a single declaration. Review **File parameters** before choosing **Place on draft**.

The draft stores numeric values for that placement. It never follows `Sim.Library` or reopens the selected file. Repeated placements with the same tool reuse the selection. Opening the catalogue entry again starts with its original settings. To try the import with **Simulation_SPICE** → **D**, save this line as `example.lib`.

```spice
.model Example D (IS=2p N=1.5 RS=20)
```

The symbol’s `rs=50m` overrides the file’s `RS=20`. Its `cjo=10p` also stays in effect. SPICE file values use `M` for milli and `MEG` for mega. KiCad fields use `m` for milli and `M` for mega. TIARA rejects conflicting model families, unsupported levels, ambiguous names, includes and control statements.

### Bind a local subcircuit

For a `SUBCKT` symbol, **Check SPICE subcircuit…** compares terminals without changing the placement. To simulate it, choose **Bind local model…** and review **Subcircuit definitions saved in the draft**. TIARA copies the chosen declaration and its local dependencies into that placement. It checks the stored definitions again before generating the circuit.

Map every physical pad, including hidden supplies, to a terminal in `Sim.Pins`. An exact terminal name takes precedence over its one-based position. For a declaration with terminals `2 1 3`, the entry `A=2` connects pad A to the first terminal. For `in+ in- out`, it connects A to the second terminal. TIARA rejects two assignments that resolve to the same terminal. Numeric `Sim.Params` override matching defaults. Each placement gets independent internal nodes and element names. Optional terminals must have a resolvable default. Explicit overrides of optional terminals are unsupported.

This path accepts self-contained subcircuits supported by TIARA’s macro compiler, including passive networks and calls to other supported local subcircuits. It rejects includes, control statements, unknown parameters, recursive calls and unsupported elements or expressions.

### Simulate the single-pole op-amp

Place **OPAMP** from **Simulation_SPICE**, wire both inputs, both supplies and the output, then bind `kicad_builtin_opamp` from [Simulation_SPICE.sp](kicad/Simulation_SPICE.sp). The model subtracts a 10 mV input offset before applying its default gain of 20,000. A 20 Hz pole shapes its response. The 10 Ω series resistance forms a divider with your load. The clamp diodes limit the internal voltage near the rails, so the loaded output can fall short of the supply voltage. This is a generic model without device-specific slew rate or output current limits.

To measure small-signal gain, bias the positive input 10 mV above the negative input and apply an AC signal. Set the supply drives to zero for AC. Inside the imported subcircuit, sources without an AC clause contribute only to the bias. You can override `POLE`, `GAIN`, `VOFF` and `ROUT` using numeric `Sim.Params` entries.

The compiler supports single-token scalar expressions such as `{GAIN/100u}` using parentheses, addition, subtraction, multiplication and division. In SPICE literals, `M` means milli and `Meg` means mega. Each instance has its own local diode definitions. Unknown parameters, nonfinite results, functions and unsupported model cards stop expansion.

## Changes by TIARA

On 2026-12-23 TIARA packed the KiCad libraries with the upstream `tools/kicad_lib_pack.py` using the repository as input and its `sym-lib-table` for the table. TIARA made both tables portable, omitted the CERN database entry and made the CERN symbol libraries visible. The CERN symbol source comes from `SchLib`. The two trees keep separate namespaces so that identical part names can coexist.

The [IEC 60617 database](https://webstore.iec.ch/en/publication/2723) is the reference for the symbol review under Beads epic `TIARA-thzb`. The review is in progress. Inclusion in this collection does not imply conformance.

### Hahn, Murata and CUI AC/DC modules

All 242 entries in `Converter_ACDC` have an optional IEC 60617 drawing.
Load the TIARA footprint table alongside the symbol table for the two
revised packages.

**Change the Hahn HS-400xx symbol and footprint together.** The
[manufacturer photo](https://www.hahn-trafo.com/hubfs/bilder/serienprodukte/schaltnetzteil-technik/erp-eco-design/HS_Erp_mit_oeko.jpg)
marks 7 negative and 9 positive. The old symbol exchanged those numbers
and the old footprint exchanged the corresponding pads. Mixing revisions
can reverse the output. Use `TIARA:Converter_ACDC_Hahn_HS-400xx_THT_Rev2`
for all seven revised symbols. With the label upright, the AC pads are
5 on the left and 1 on the right. The DC pads are 7 on the left and 9 on
the right. Review saved pad swaps, routed nets and markings on the actual
module before applying power. The [HS series sheet](https://www.hahn-trafo.com/hubfs/pdf/serienprodukte/schaltnetzeil-technik/HS_ErP.pdf)
gives the ratings and shows the leads from underneath.

For BAC05S05DC, use `TIARA:Converter_ACDC_Murata_BAC05SxxDC_THT_Rev2`.
Pin 3 remains unconnected. Keep the isolation barrier clear of copper on
every layer and check the board against [Murata page 9](https://www.murata.com/products/productdata/8809982558238/KAC-BAC05.pdf#page=9).

The six [CUI PBO-3](https://www.belfuse.com/media/datasheets/products/power-supplies/PBO-3.pdf#page=5)
symbols use the discontinued vertical package. Connect the required C1
between pins 5 (positive) and 7 (negative). The output is on 12 (positive)
and 10 (negative).

The two Rev2 footprints adapt [KiCad Libraries contributors' AC/DC footprints](https://gitlab.com/kicad/libraries/kicad-footprints/-/tree/a2aff252521d9e11c0b157b3d99c910e47f3ccfc/Converter_ACDC.pretty)
under [CC BY-SA 4.0 with the KiCad design exception](kicad/LICENSE.md).
TIARA changed the Hahn pad numbers and pin 1 markings and enlarged
the Murata copper keepout. The original model references remain.

### Hi-Link AC/DC modules

The 45 Hi-Link entries offer an optional IEC drawing. Check existing **HLK-30MxxC** boards before powering them. The [manufacturer's top view](https://www.hlktech.com/en/Goods-331.html) on page 13 puts neutral at KiCad pad 1 and line at pad 2. Earlier symbols inherited the opposite assignment. Review saved symbols, pad numbers and routed nets together. Updating a library alone cannot correct existing wiring.

The [HLK-30Mxx](https://www.hlktech.com/en/Goods-332.html) pin table on page 11 retains line at 1 and neutral at 2. Its drawing labels both contacts AC. Check the exact module markings. Both series use 3 for DC− and 6 for DC+.

The smaller modules label both inputs AC. On [HLK-12MxxA](https://hilinkpower.com/Uploads/ProductClass/yg1ykzrxqhytj.pdf#page=3), pad 3 is positive and 4 negative. On [HLK-2Mxx](https://www.hlktech.com/en/Goods-39.html), [HLK-PMxx](https://www.hlktech.com/en/Goods-12.html), [HLK-5Mxx](https://www.hlktech.com/en/Goods-16.html), [HLK-10Mxx](https://www.hlktech.com/en/Product/Details/29) and [HLK-20Mxx](https://www.hlktech.com/en/Goods-49.html), pad 3 is negative and 4 positive. Verify lead spacing on PM and 30MxxC modules before using the shared footprints.

### Vigortronix AC/DC modules

**Review existing VTX-214-015-1xx boards before applying power.** The
previous symbol put line on pad 3 and reversed the DC outputs. The ten
15 W entries now follow the manufacturer's PCB top view. Updating the
library alone does not repair an existing schematic or PCB. Check the
symbol in the schematic, the netlist, footprint orientation and routed
connections against the module markings and manufacturer drawings.

| Series | Line | Neutral | Unused | DC− | DC+ |
| --- | --- | --- | --- | --- | --- |
| [VTX-214-010](https://www.vigortronix.com/wp-content/uploads/2022/01/VTX-214-010-1-Series-D0034-1.pdf#page=3) | 1 | 2 | — | 4 | 3 |
| [VTX-214-015](https://www.vigortronix.com/wp-content/uploads/2022/01/VTX-214-015-1-Series-D0035.pdf#page=3) | 1 | 2 | 3 | 4 | 5 |

D0035 pages 1 and 3 mark pin 3 as unused. Page 2 calls it FG. The
[manufacturer's schematic library](https://www.vigortronix.com/product/15-watt-ac-dc-converter-1-series/)
marks it NC, which is how TIARA represents it. Check the exact module
revision with Vigortronix if its markings differ.

Both styles keep the same terminal locations. The optional IEC 60617
view uses the editable rectifier mark. Both `-103` models are 3.3 V.
Both `-107` models are 7.5 V.

### RECOM AC/DC modules

The 31 RAC entries in `Converter_ACDC` include 28 order codes and three
generic `xx` templates. The optional IEC 60617 view uses editable strokes
and arcs. Both views share the same terminals.

The [RAC20-K](https://recom-power.com/pdf/Powerline_AC-DC/RAC20-K.pdf#page=1) selection table lists 830 mA for the 24 V
single-output model and 410 mA for the 48 V model. Check designs that
used the former 840 mA or 420 mA values. On single-output boards pad 3
is absent. Dual-output boards use it for the negative rail and pad 4 for
common. The dual models require 10% minimum load for regulation.

For [RAC04-GA](https://recom-power.com/pdf/Powerline_AC-DC/RAC04-GA.pdf#page=6) and [RAC04-GB](https://recom-power.com/pdf/Powerline_AC-DC/RAC04-GB.pdf#page=6), review the keepout
around unused pad 3. The current KiCad footprint restricts front copper
only and permits vias. The drawings do not specify which layers to use.
Check the layout separately.

### Traco AC/DC modules

The 76 Traco entries in `Converter_ACDC` have an optional IEC 60617
rectifier view. Both views share the same active terminals. The selectable
mark uses a square, a diagonal, two arcs and three DC strokes. On the
dual-output TMLM 04 parts it sits 1.27 mm left of centre to clear `Common`.

**Check existing input wiring.** The bottom views on pages 4 and 5 of the
[tmlm](https://www.tracopower.com/products/tmlm.pdf#page=4) datasheet show different input assignments. The pad
numbers below refer to the assigned KiCad footprints. Older symbols
labelled both contacts `AC`.

| Models | Line | Neutral |
| --- | --- | --- |
| TMLM 05 and 10 | 4 | 3 |
| TMLM 20 | 3 | 4 |

TMLM 04 includes all seven contacts. Pins 1 and 7 are unused, as is pin
4 on single-output models. The symbol does not enforce the manufacturer's
PCB keepout. Check the layout against page 4. For [tpp15_d](https://www.tracopower.com/sites/default/files/products/datasheets/tpp15_d_datasheet.pdf#page=5)
also check the routing restriction under the module.

### Mean Well AC/DC modules

The 54 IRM and MFM entries in `Converter_ACDC` share their active pins
between the default drawing and the IEC 60617 rectifier view. The optional
view uses an editable square, diagonal, two arcs and three DC strokes.
The SMD versions of [IRM-02](https://www.meanwell.com/Upload/PDF/IRM-02/IRM-02-SPEC.PDF#page=4) and [IRM-03](https://www.meanwell.com/Upload/PDF/IRM-03/IRM-03-SPEC.PDF#page=4) now
include the ten unused pads as hidden no-connect pins. The through-hole
IRM-03 keeps its single unused pin.

Use the output rating for the selected voltage. For example, the 3.3 V
[MFM-10](https://www.meanwell.com/Upload/PDF/MFM-10/MFM-10-SPEC.PDF#page=2) and [MFM-15](https://www.meanwell.com/Upload/PDF/MFM-15/MFM-15-SPEC.PDF#page=2) modules are rated at
8.3 W and 11.6 W respectively. The descriptions give the input-to-output
withstand test voltage. Refer to the manufacturer's curves for derating.

### Isolated DC/DC library coverage

All 1,174 models in `Converter_DCDC_Isolated` offer Standard and IEC 60617
views. Standard remains the default. The IEC drawing uses four open
strokes for the isolated converter mark. Both views use the same terminals.

- The [RPA60](https://recom-power.com/pdf/Powerline_DC-DC/RPA60-FW.pdf#page=1) part numbers without a suffix omit the control
  lead. The shared footprint reserves pad 3 for the /P and /N variants.
  In existing designs, check wires that previously reached CTRL.
- The [ATA](https://www.advancedenergy.com/getmedia/71c6c5cd-5033-4d43-8e3d-8b5b18c40fde/ENG-ATA3W-235-01-11-29-24.pdf#page=4) control input is labelled ON/OFF. Pin 8 is common
  on dual outputs and unconnected on single outputs.
- The [NSD10-S](https://www.meanwell.com/Upload/PDF/NSD10-S/NSD10-S-SPEC.PDF#page=2) and [NSD10-D](https://www.meanwell.com/Upload/PDF/NSD10-D/NSD10-D-SPEC.PDF#page=2) entries are family
  templates. Pin 4 is unused on the single version and common on the dual.
- The [Ag9900M](https://silvertel.com/images/datasheets/Ag9900M-datasheet-ultra-miniature-isolated-Power-over-Ethernet-POE-module.pdf#page=23) low-profile DIL diagram applies to Ag9905LP.
  The current order code is Ag9905-LP. Pads 1 and 2, 5 and 6, and 7 and 8
  form three shared terminals.
- The [ADuM6000](https://www.analog.com/media/en/technical-documentation/data-sheets/adum6000.pdf#page=9) symbol retains its four visible NC pins. Select
  the footprint for the ordered RW or RI package before laying out a board.

### Murata CRE1, MGJ2, MGJ3, NCS1, NMA and NXE converters

The [MGJ2](https://pim.murata.com/asset/pim4/isolatedGateDrivePower/KDC_MGJ2_PDF_ISOLATEDGATEDRIVEPOWER#page=1) selection table gives separate limits for the positive
and negative rails. For example, the 1509 output code gives +15 V and
−8.7 V. The [MGJ3](https://pim.murata.com/asset/pim4/isolatedGateDrivePower/KDC_MGJ3_PDF_ISOLATEDGATEDRIVEPOWER#page=13) symbol shows which pins to use for IGBT,
SiC and MOSFET drives. Its three configurations share the same four
output terminals. Both body styles retain the configuration labels.

The [CRE1](https://pim.murata.com/asset/pim4/isolatedDCDCconverter/KDC_CRE1_PDF_ISOLATEDDCDCCONVERTER#page=12) DC suffix identifies a single-output DIP. The
[NMA](https://pim.murata.com/asset/pim4/isolatedDCDCconverter/KDC_NMA_PDF_ISOLATEDDCDCCONVERTER#page=7) DC and SC suffixes distinguish DIP and SIP versions of a
dual-output converter. The [NXE1](https://pim.murata.com/asset/pim4/isolatedDCDCconverter/KDC_NXE1_PDF_ISOLATEDDCDCCONVERTER#page=9) and [NXE2](https://pim.murata.com/asset/pim4/isolatedDCDCconverter/KDC_NXE2_PDF_ISOLATEDDCDCCONVERTER#page=11) models
share one footprint. Leave pad 14 disconnected. On [NCS1](https://pim.murata.com/asset/pim4/isolatedDCDCconverter/KDC_NCS1_PDF_ISOLATEDDCDCCONVERTER#page=10),
pin 3 is the control input.

### XP Power ISU02, JTD15, JTD20 and JTE06 converters

The [ISU02 remote input](https://www.xppower.com/storage/portals/0/pdfs/SF_ISU02.pdf#page=2)
leaves the converter on when open. Current into pin 2 turns the converter off.
On single outputs pin 9 is the return and pins 6 and 7 stay disconnected.
On dual outputs pins 9 and 6 share the common.

The [JTD15](https://www.xppower.com/storage/portals/0/pdfs/SF_JTD15.pdf#page=5)
and [JTD20 pin tables](https://www.xppower.com/storage/portals/0/pdfs/SF_JTD20.pdf#page=5)
assign remote control to pin 6 and positive output to pin 3. This resolves
a conflicting reference to pin 3 in the JTD20 remote control paragraph.
Pin 4 trims the single output or connects the dual output common.

The [JTE06](https://www.xppower.com/storage/portals/0/pdfs/SF_JTE06.pdf)
dual models pair pads 3 and 2 for the input return, 22 and 23 for the
positive input, and 16 and 9 for the output common.

### Traco TEN 20WIN and UIR converters

On [TEN 20WIN](https://www.tracopower.com/ten20win-datasheet#page=5),
pin 4 trims the single output or connects the dual output common.
The original [TEN 20](https://www.tracopower.com/ten20-datasheet#page=3)
shares the footprint but omits pin 4 on single-output models.

The standard [TEN 30UIR](https://www.tracopower.com/ten30uir-datasheet#page=5)
and [THN UIR](https://www.tracopower.com/thn10uir-datasheet#page=5)
models connect the hold-up capacitor to BUS on pins 3 and 1 respectively.
These symbols describe the BUS versions. The optional UVLO and missing-pin
variants have different connections.

On [TEP 150UIR](https://www.tracopower.com/tep150uir-datasheet#page=5)
and [TEP 200UIR](https://www.tracopower.com/tep200uir-datasheet#page=5),
the signal table ends at 11. KiCad uses 12 for all four case mounts.
The manufacturer specifies a 150 µF, 200 V capacitor between BUS and −Vin.

### Traco TEN WIRH, TEN 80WI, THR 40WI and THL WI

The [TEN 10WIRH pin table](https://www.tracopower.com/ten10wirh-datasheet#page=5)
also applies to the standard TEN 3WIRH and 6WIRH. Connect the positive
input to pads 22 and 23 and the return to pads 2 and 3. On dual outputs,
pads 9 and 16 share the output common. On single outputs, pads 9 and 11
stay disconnected and pad 16 carries the negative output.

On the six-pin TEN and THR parts, pin 3 controls the output. Pin 6
trims single outputs and carries the negative rail on dual outputs.
On [THL models](https://www.tracopower.com/thl40wi-datasheet#page=5),
pin 6 controls the output and pin 4 changes from trim to common.

### Traco TEL 12, TEL 12WI, TMR 1 and TMR 1SM

On both TEL 12 families, pin 8 is unconnected on single-output models
and carries the common output on dual-output models. The [TMR 1 pin
table](https://www.tracopower.com/products/tmr1.pdf#page=4) assigns
common to pin 5 on dual-output parts. Single-output parts omit pin 5.

The [TMR 1SM](https://www.tracopower.com/products/tmr1sm.pdf#page=4)
uses pin 2 for remote control. On dual-output parts, pins 9 and 6
share one common terminal. On single-output parts, pin 9 is the
negative output and pins 6 and 7 are unconnected.

### Traco TMR 10WIR, TMR 2WI and TDU 1

**Read the input group before comparing isolation tests.** The
[TMR 10WIR test table](https://www.tracopower.com/products/tmr10wir.pdf#page=4)
gives 2,250 VDC for the 24 V and 48 V groups. Codes beginning with
72 designate 110 V nominal input and a 3,000 VDC test. Both tests
last 60 seconds. The [TMR 10-2410WIR product page](https://www.tracopower.com/model/tmr-10-2410wir)
lists 3,000 VDC without a duration. The library uses the more specific
60-second value from the table.

The [TMR 2WI data sheet](https://www.tracopower.com/products/tmr2wi.pdf#page=3)
specifies a 1,500 VAC test for 60 seconds. Traco marks this series
as not recommended for new designs.

### Traco TES 1, TRI 1SM and TRI 10

The same pad can serve different purposes within a series. On
[TRI 1SM](https://www.tracopower.com/products/tri1sm.pdf#page=4)
single-output parts, pins 6 and 7 are unconnected and pin 9 is −Vout.
Dual-output parts use pins 6 and 9 for common and pin 7 for −Vout.
On [TRI 10](https://www.tracopower.com/products/tri10.pdf#page=4),
pins 23 and 24 share the input return. Each pair uses a
[KiCad 10 pin stack](https://klc.kicad.org/symbol/s4/s4.3/).
Both pad numbers are shown at one connection point.

On [TES 1](https://www.tracopower.com/products/tes1.pdf#page=3),
NTC means leave the terminal unconnected. This applies to pin 8 on
single-output parts and pin 10 on dual-output parts.

### Traco TRI 1, TMV, TMV-EN and TEA 1HI

**Check the isolation units on TRI 1 parts.** Nine through-hole
entries previously gave 3,000 VDC. The [TRI 1 electrical table](https://www.tracopower.com/products/tri1.pdf#page=3)
specifies 3,000 VAC for 60 seconds and 8,000 VDC for one second.
It lists the working voltage separately at 480 VAC.

The through-hole TRI 1 uses pin 6 for −Vout. The TMV, TMV-EN and
TEA 1HI families use pin 5 for −Vout. Pin 6 is common on dual-output
TMV and TMV-EN models. The [TMV](https://www.tracopower.com/products/tmv.pdf#page=3)
and [TMV-EN](https://www.tracopower.com/products/tmv-en.pdf#page=3)
60-second isolation tests use DC and AC respectively.

### Isolated SIP-4 converters

The Murata MEE3, Mean Well SMU02L-24N and Traco TBA 1, TEA 1, TME and
TMU 3 symbols share a pin layout. Pins 1–4 are −Vin, +Vin, −Vout and
+Vout. The body dimensions vary across eight footprints. The 24 V
input versions of [TME](https://www.tracopower.com/products/tme.pdf#page=4)
and [TMU 3](https://www.tracopower.com/products/tmu3.pdf#page=5)
each need an extra millimetre of body width compared with their
lower input voltage versions.

**Check the suffix when selecting a Traco part.** TBA1-0511 and
TEA1-0505 use the four-pin layout. The corresponding E versions use
the SIP-7 layout with the opposite input polarity on pins 1 and 2.

### Traco THB 10, TRI 15, TRI 20 and TRN 3 converters

**Check input polarity by family.** Pin 1 is +Vin on the
[THB 10](https://www.tracopower.com/products/thb10.pdf#page=5),
[TRI 15](https://www.tracopower.com/products/tri15.pdf#page=4) and
[TRI 20](https://www.tracopower.com/products/tri20.pdf#page=4).
On [TRN 3](https://www.tracopower.com/products/trn3.pdf#page=4),
pin 1 is −Vin. TRN3-05 models accept 4.5–13.2 V with a nominal input
of 9 V. Pin 4 is present only on dual-output versions.

The descriptions give maximum current per output. Family names are
poor guides to the power available at a particular voltage. For example,
THB10-1211 delivers 5.1 V at up to 1.6 A. The 60-second isolation
test is separate from the working voltage, which depends on the
applicable standard for THB 10.

### Traco SIP-7 converters

**Traco marks all 12 [TRA 3 models](https://www.tracopower.com/products/tra3.pdf#page=1)
as not recommended for new designs.** These parts remain available for
existing circuits and are searchable by `NRND`.

The TMA, TBA 1E, TBA 2, TEA 1E and TRA 3 descriptions now distinguish
the 60-second isolation test from continuous operation. Dual-output
currents are per rail. Only the dual-output parts have a common pin 5.
The [TMA drawing](https://www.tracopower.com/products/tma.pdf#page=4)
shows different body widths for the 5/12 V and 15/24 V input groups.
Use the assigned footprint even when the electrical pinout matches.

### Murata MEE1 single-output converters

**MEE1S0309SC is discontinued.** The part remains available for existing
designs. [Murata’s selection guide](https://pim.murata.com/asset/pim4/isolatedDCDCconverter/KDC_MEE1_PDF_ISOLATEDDCDCCONVERTER#page=1) directs users to
contact Murata for an alternative. The other 21 SIP-4 models are listed
as recommended and in production in revision `KDC_MEE1.N01`.

The descriptions give rated output current for each model. The
[1000 VDC isolation figure](https://pim.murata.com/asset/pim4/isolatedDCDCconverter/KDC_MEE1_PDF_ISOLATEDDCDCCONVERTER#page=2) applies to a one-second
flash test. It does not specify a continuous working voltage.

### XP Power IA and IH dual-output converters

**Check IH isolation by the complete part number.** The [IH order
codes](https://www.xppower.com/storage/portals/0/pdfs/SF_IH.pdf#page=3)
specify 3000 VDC for a plain H suffix. Higher ratings require distinct
H4, H5 or H6 options. The IH D and DH packages have different output
positions. Use the footprint assigned to the exact variant.

The [IH series](https://www.xppower.com/storage/portals/0/pdfs/SF_IH.pdf#page=1)
includes 16 models with ±3.3 V outputs rated at 200 mA per rail.
That gives 1.32 W total at nominal voltage, below the 2 W family rating.

On [IA DIP packages](https://www.xppower.com/storage/portals/0/pdfs/SF_IA.pdf#page=4),
KiCad pads 1, 2, 3, 4, 5 and 6 correspond to DIP positions 1, 7, 14,
11, 9 and 8 respectively. Pad 2 is NC. The two drawing styles use
the same numbers and wire locations. The 48 V input parts link to
the historical selection tables and are marked as legacy.

### XP Power ITX and ITQ converters

**Recheck 114 PCB footprints before fabrication.** The old IT series
SIP-9 pattern has a hole at position 9 and lacks one at position 5.
The following parts need a hole for the unused lead at position 5.

- [ITX](https://www.xppower.com/storage/portals/0/pdfs/SF_ITX.pdf#page=5) dual-output parts and all -R and -HR parts
- [ITQ](https://www.xppower.com/storage/portals/0/pdfs/SF_ITQ.pdf#page=4) parts without the -H suffix

Load the [TIARA footprint table](kicad/fp-lib-table) and check the
[seven-lead SIP-8 footprint](kicad/TIARA.pretty/XP_POWER_ITX_ITQ_SIP-8_21.85x9.2mm_P2.54mm.kicad_mod)
against your module and board. Confirm the 0.85 mm drill with your
fabricator. The update leaves existing boards untouched. The other
66 variants retain their KiCad footprints.

### Traco isolated DC/DC converters

**Recheck existing designs using TEC2-1215WI.** The old description said
3.3 V. [Traco specifies 24 V at 83 mA](https://www.tracopower.com/tec2wi-datasheet#page=1).
The library update leaves saved circuits untouched.

For the 115 reviewed TEC and TMR converters, select IEC 60617 to show
the isolation mark. Standard remains the default. Both styles use the
same connection points. On single-output parts the return is pad 7.
On dual-output parts pad 7 is common and pad 8 is the negative output.
Keep the secondary separate from the input return unless the design
explicitly connects them.

### CERN power MOSFETs, dual JFET and Darlington pairs

The Standard and IEC 60617 views keep the same wire locations. Both corrected
gate labels matter when selecting a device or checking the package map.

| Device | Connection check |
| --- | --- |
| [Vishay SiRA90DP](https://www.vishay.com/docs/67854/sira90dp.pdf) | Pin 4 is the gate. Sources 1 through 3 are bonded. The four schematic sites marked D share one drain with the five D lands on the CERN footprint. |
| [Toshiba XPQ1R00AQB](https://toshiba.semicon-storage.com/info/XPQ1R00AQB_datasheet_en_20230608.pdf?did=152793&prodName=XPQ1R00AQB) | Pin 1 is the gate. Sources 2 through 8 are bonded. Pin 9 is the drain and heatsink. |
| [Vishay U430](https://media.digikey.com/pdf/Data%20Sheets/Vishay%20Siliconix%20PDFs/U430%2CU431.pdf#page=1) | The two channels have source, gate and drain on 1, 2, 3 and 7, 6, 5 respectively. Pin 4 is the case. Each of the seven pins stays independent. |
| onsemi [BDW93C](https://www.onsemi.com/download/data-sheet/pdf/bdw93c-d.pdf#page=2) and [BDW94C](https://www.onsemi.com/download/data-sheet/pdf/bdw94c-d.pdf#page=2) | The NPN and PNP pairs have base 1, collector 2 and emitter 3. Each drawing shows both stages, two shunt resistors and the clamp diode. Its cathode faces the collector on BDW93C and the emitter on BDW94C. |

The dedicated Darlington symbols fit both TO-220 orientations. Existing generic
bipolar drawings remain available to other parts. The internal circuit shows
the connections only. No resistor values or simulation parameters are implied.

TIARA saves a repeated passive pad alongside independent pins in TSM version
44. One-pad devices still use version 40 when no other feature requires a
later reader. A repeated number must have identical visible passive names and
shapes at distinct positions. It cannot also belong to a bond group.

### CERN Panasonic relay coils and contact states

Both drawings follow the de-energized or reset view. The [GN](https://industry.panasonic.com/ac/cdn/e/control/relay/signal/catalog/mech_eng_gn.pdf#page=8) and [GQ](https://industry.panasonic.com/ac/cdn/e/control/relay/signal/catalog/mech_eng_gq.pdf#page=7) use coil terminals 1 positive and 8 negative. The [DS1E](https://industry.panasonic.com/ac/cdn/e/control/relay/signal/catalog/mech_eng_ds.pdf#page=7) and [DS2E](https://datasheet.octopart.com/DS2E-M-DC24V-Panasonic-datasheet-10519843.pdf#page=5) have one and two changeover contacts respectively. The [JS1](https://datasheets.b-cdn.net/files/JS1-12V-F-Panasonic-datasheet-9686065.pdf#page=3) has a non-polarized coil on 2 and 5.

The [DK1A and DK2A](https://industry.panasonic.com/ac/cdn/e/control/relay/power/catalog/mech_eng_dk.pdf#page=6) have one and two normally open contacts. [DSP1](https://industry.panasonic.com/ac/cdn/e/control/relay/power/catalog/mech_eng_dsp.pdf#page=8) and [ST1](https://industry.panasonic.com/ac/cdn/e/control/relay/power/catalog/mech_eng_st.pdf#page=5) each have one make and one break pole. Both poles of [DSP2A-L2](https://industry.panasonic.com/ac/cdn/e/control/relay/power/catalog/mech_eng_dsp.pdf#page=9) are open after reset. Set uses 1 positive and 16 negative. Reset uses 2 positive and 15 negative. On the [S2 and S4EB](https://industry.panasonic.com/ac/cdn/e/control/relay/power/catalog/mech_eng_s.pdf#page=6) the footprint positions 6 and 7 are unused. Only S2 closes 3–2 and 9–8 at rest.

[TX2](https://industry.panasonic.com/ac/cdn/e/control/relay/signal/catalog/mech_eng_tx.pdf#page=4) uses 270 mW at 48 V and [TX2-TH](https://industry.panasonic.com/ac/cdn/e/control/relay/signal/catalog/mech_eng_txth.pdf#page=7) uses 140 mW at 12 V. [TXS2-L](https://static.datasheets.com/doc/11624077-panasonic-txs2sa-l2-3v-ds.pdf#page=6) reverses a single winding to reset with 1 negative and 12 positive. The [12 V latching coil](https://static.datasheets.com/doc/11624077-panasonic-txs2sa-l2-3v-ds.pdf#page=2) uses 35 mW. The [TXS2SS](https://industry.panasonic.com/ac/cdn/e/control/relay/signal/catalog/mech_eng_txs.pdf#page=3) surface-mount version uses 50 mW at 4.5 V.

The [NC4D-JP](https://industry.panasonic.com/ac/cdn/e/control/relay/power/catalog/mech_eng_nc.pdf#page=11) uses 5 positive and 4 negative. Its four changeovers and the two or four [SP-P](https://media.digikey.com/pdf/Data%20Sheets/Panasonic%20Electric%20Works%20PDFs/SP%20Relays.pdf#page=5) poles keep their original wire ends. The [SF4D](https://mediap.industry.panasonic.eu/assets/download-files/import/ds_61407_en_sf4d.pdf#page=3) has 17–18 closed and 19–20 open at rest. The [SFS3](https://industry.panasonic.com/ac/cdn/e/control/relay/safety/catalog/mech_eng_sfs.pdf#page=7) closes 3–4. Its two socket overlays expose only the coil, with positive terminal 1 on opposite sides.

[TQ2](https://industry.panasonic.com/ac/cdn/e/control/relay/signal/catalog/mech_eng_tq.pdf#page=13) leaves positions 5 and 6 unused. TQ2-L2 uses them as the negative ends of the set and reset windings. The [TQ2-2M-12V](https://industry.panasonic.com/global/en/products/control/relay/signal/number/atq20322) has a separate symbol with an MBB label and the IEC 60617-7 sequence contact mark (07-02-06). These are drawing and pin assignments. They do not model contact timing.

### CERN MOSFETs, inductive drivers and Murata windings

The new **IEC 60617** views use the same terminals as **Standard**. The simplified transistor views show channel mode and polarity. Use Standard to inspect the device-specific protection circuit. The NUD driver views retain their internal resistor and clamp networks in both styles. These are schematic drawings. They do not provide simulation models.

- For the normally-on [LND150N8](https://ww1.microchip.com/downloads/en/DeviceDoc/LND150-LND250-N-Channel-Depletion-Mode-DMOS-FETs-Data-Sheet-20005454A.pdf#page=6), choose the separate LND150N8 symbol in [Transistors](cern/SchLib/Transistors.kicad_sym). Its solid channel distinguishes it from the generic enhancement-mode symbol. Gate is 1, source is 2 and drain is 3. The SOT-89 tab shares source and uses the same pad 2 in the CERN footprint.
- On [NTMFS002P03P8Z](https://www.onsemi.com/download/data-sheet/pdf/ntmfs002p03p8z-d.pdf) and [NTTFS5116PL](https://www.onsemi.com/download/data-sheet/pdf/nttfs5116pl-d.pdf), check all existing nets before updating. TIARA joins sources 1–3 and drains 5–9. Gate 4 stays separate. The three copper areas numbered 9 on the 511AB footprint belong to the same drain pad.
- On [NTA4153N and NTE4153N](https://www.onsemi.com/download/data-sheet/pdf/nta4153n-d.pdf), gate pin 1 connects to the protection diodes before the series resistor. On [NTZD3155C](https://www.onsemi.com/download/data-sheet/pdf/ntzd3155c-d.pdf), unit 1 is N-channel with source 1, gate 2 and drain 6. Unit 2 is P-channel with source 4, gate 5 and drain 3.
- [NUD3105](https://www.onsemi.com/download/data-sheet/pdf/nud3105-d.pdf#page=2) has a 1 kΩ gate resistor and a 300 kΩ pull-down. [NUD3124](https://www.onsemi.com/download/data-sheet/pdf/nud3124-d.pdf) and [NUD3160](https://www.onsemi.com/download/data-sheet/pdf/nud3160-d.pdf) use 10 kΩ and 100 kΩ respectively. NUD3124D has two independently controlled drivers.
- In [Inductors & Transformers](cern/SchLib/Inductors%20%26%20Transformers.kicad_sym), leave pad 2 of the [56100C](https://docs.rs-online.com/016f/0900766b813ecf34.pdf#page=2) open. Only the 56T family fits the tap. On [78613/3MC](https://www.ic-1101.com/files/05/78604-9c.pdf#page=4), connect the primary to 1 and 3 with center tap 2, and the secondary to 6 and 4. Leave 5 open. The [78602/2JC](https://docs.rs-online.com/97eb/A700000006415384.pdf#page=2) has primary 1–6 and two independent secondaries, 2–5 and 3–4. The first number of each pair marks the dotted end.

### CERN Omron relays and MRF101 source tabs

The 32 Omron entries in [Relays](cern/SchLib/Relays.kicad_sym) keep **Standard** as the default. Choose **IEC 60617** to change the drawing without moving a wire. The diagrams show contacts at rest or in the reset state. The styles describe wiring and do not simulate coil operation.

- On [G2R-1A-E](https://omronfs.omron.com/en_US/ecb/products/pdf/en-g2r.pdf#page=9), pads 3 and 6 share the common terminal. Pads 4 and 5 share the make contact. On [G5V-1](https://omronfs.omron.com/en_US/ecb/products/pdf/en-g5v_1.pdf#page=4), pads 5 and 6 share the common terminal. Check for wires that previously treated these pairs as separate nets.
- [G6A-434](https://media.digikey.com/pdf/Data%20Sheets/Omron%20PDFs/G6A.pdf#page=7) has four changeover poles. G6AK has separate set and reset windings. Apply positive voltage to 1 relative to 16 to set it, or to 2 relative to 15 to reset it. G6AU, G6KU and [G6SU](https://omronfs.omron.com/en_US/ecb/products/pdf/en-g6s.pdf#page=5) reverse the voltage across one winding. Read the signs on the **S** and **R** rows from left to right.
- [G6B-2014P](https://omronfs.omron.com/en_US/ecb/products/pdf/en-g6b.pdf#page=9) has two normally closed poles. G6B-2114P and [G6C-2114P](https://omronfs.omron.com/en_US/ecb/products/pdf/en-g6c.pdf#page=7) close 6–5 at rest and 3–4 when operated. G6B-2214P has two normally open poles. [G6L-1F](https://media.digikey.com/pdf/Data%20Sheets/Omron%20PDFs/G6L.pdf#page=5) has a single normally open contact on 2–4.
- Leave the two new **NU** terminals on the [G6H-2](https://www.100y.com.tw/pdf_file/G6H-2-12VDC.pdf#page=6) coil unit unwired. They represent unused physical pins 5 and 6. **NC** on the contact units means normally closed. On [G6K RF](https://omronfs.omron.com/en_US/ecb/products/pdf/en-g6k_2f_rf.pdf#page=4), all CASE pads share the shield, including all ten on RF-T. G6J-2 has no catalogue row in either checked revision. Select a mounting variant before assigning a footprint.
- In [Transistors](cern/SchLib/Transistors.kicad_sym), [MRF101AN](https://www.nxp.com/docs/en/data-sheet/MRF101AN.pdf#page=1) has gate 1 and drain 3. MRF101BN swaps them. Both have source 2. Only the horizontal footprints with a separate fourth pad use the source bond between 2 and 4. Check for conflicting nets when replacing these symbols in an existing design.

### CERN RF filters and bias tee

When replacing a library symbol in an existing design, check the following nets before reusing its wiring. Saved TIARA drawings embed their old symbols.

- [LFCN-291-1PM+](https://www.minicircuits.com/pdfs/LFCN-291-1PM%2B.pdf#page=3) and [DLFCG-540+](https://www.minicircuits.com/pdfs/DLFCG-540%2B.pdf#page=2) both take RF inputs on pads 1 and 6. Route outputs from 3 and 4. Remove any old ground connection from pad 4. Ground pads 2 and 5 on the LFCN. Leave them isolated on the DLFCG. The latter is a 100 Ω differential filter with a passband from DC to 540 MHz.
- [TCBT-2R5G+](https://www.minicircuits.com/pdfs/TCBT-2R5G%2B.pdf) is a bias tee. Feed DC into pad 1 and leave 2 isolated. Use pad 4 for RF and 3 for combined RF and DC. Disconnect old ground wires from pads 2 and 4. The manufacturer requires an external 10 nF capacitor from the DC feed to ground. It is a separate component on the board.
- On [SYBP-1275](https://www.minicircuits.com/pdfs/SYBP-1275%2B.pdf), reconnect ground pads 1 and 2 after updating the symbol. Their local x coordinate moved 0.254 mm left, from −4.826 mm to −5.08 mm, to align with the 1.27 mm schematic grid. Pad numbers and footprint positions are unchanged.
- Generic LFCN and SXBP symbols cover multiple order codes. Check the specific part's passband in its data sheet. The body drawing identifies the signal path and returns. It supplies no measured frequency response or internal component values.

### CERN static relays, transistor pairs and RF transformers

- The [Finder 34.81.7.005.9024](https://cdn.findernet.com/app/uploads/S34EN.pdf#page=4) is a solid-state relay. Connect 5 V DC control to A1+ and A2−. The 24 V DC output is polarized, with 13 positive and 14 negative. The IEC style uses a unidirectional static switch based on IEC 60617 symbols 07-25-03 and 07-26-01. Both views keep the same two units and wire locations. The drawing describes terminals only.
- The [93.11 socket](https://cdn.findernet.com/app/uploads/S34EN.pdf#page=13) can also take a mechanical relay. For the 34.81, the relay footprint supplies the four through holes. The socket overlay includes the unused hole 12 and two overlapping control lands. The standalone `93.11_a` has all five holes. Its pin name 11 is the socket marking and its pad number 13 matches CERN copper. The [94 series](https://cdn.findernet.com/app/uploads/S55EN.pdf) and [97.12](https://cdn.findernet.com/app/uploads/S46EN.pdf) overlays expose only the coil terminals. Use the complete `94.12_a` or `94.14_a` to wire those sockets independently.
- On the [BC857RA](https://assets.nexperia.com/documents/data-sheet/BC857RA.pdf#page=2), pads 6 and 7 share one collector, and pads 3 and 8 share the other. The [BCV61](https://assets.nexperia.com/documents/data-sheet/BCV61.pdf) and [BCV62](https://assets.nexperia.com/documents/data-sheet/BCV62.pdf#page=2) current mirrors instead connect both bases to pad 1 internally. The four external terminals remain distinct. The [BC847PN](https://www.diodes.com/datasheet/download/BC847PN.pdf) has a 45 V collector-emitter limit and a 50 V collector-base limit in magnitude.
- For the Mini-Circuits CD542 package, use the pin table for the exact part. The secondary dot moves from 6 on [ADT2-1T+](https://www.minicircuits.com/pdfs/ADT2-1T%2B.pdf) to 4 on [ADT2-1T-1P+](https://www.minicircuits.com/pdfs/ADT2-1T-1P%2B.pdf). Pin 2 is a primary center tap on [ADTT1-1+](https://www.minicircuits.com/pdfs/ADTT1-1%2B.pdf), a secondary center tap on the 75 Ω [ADT1-1WT+](https://www.minicircuits.com/pdfs/ADT1-1WT%2B.pdf) and unused on [ADTL1-12](https://www.minicircuits.com/pdfs/ADTL1-12.pdf). The latter is a 20 to 1200 MHz transmission-line transformer.

### CERN Finder contacts and paired semiconductor leads

Use the IEC 60617 body style for a rectangular coil and make, break or changeover contacts. The default retains the CERN artwork. Coil and contact units keep the same external wire positions in both styles.

- [40.61](https://cdn.findernet.com/app/uploads/S40EN.pdf#page=3) and [41.61](https://cdn.findernet.com/app/uploads/S41EN.pdf#page=3) have one changeover contact each. The two leads for each connection share one site. Check the three nets at pairs 11/21, 12/22 and 14/24.
- [50.14 and 50.16](https://cdn.findernet.com/app/uploads/S50EN.pdf#page=4) use forcibly guided contacts. The 4220 and 5420 variants each have two normally closed poles. The other two or four poles are normally open. The drawing records the contact arrangement. It does not simulate mechanical interlocking.
- The [55.34](https://cdn.findernet.com/app/uploads/S55EN.pdf#page=4) has four changeover poles. The [62.23](https://cdn.findernet.com/app/uploads/S62EN.pdf#page=3) has three in the imported 0000 variant. For the [67.23](https://cdn.findernet.com/app/uploads/S67EN.pdf#page=3), the x300 version has three normally open contacts. Its 8 V order option describes the coil. The specified 50 A contact rating depends on the load and operating conditions in the guide.

Check the voltage and current limits of the [IXDN75N120](https://www.littelfuse.com/assetdocs/littelfuse-discrete-igbts-ixdn75n120-datasheet?assetguid=48530af2-9a76-4243-8aa2-d1f5b314aa78). The data sheet gives 1,200 V and a collector current limit of 150 A at a case temperature of 25 °C or 95 A at 90 °C. Both emitter contacts are accessible. TIARA joins them for ideal schematic connectivity. This does not model lead inductance in a Kelvin connection.

The [BFU530X](https://www.nxp.com/docs/en/data-sheet/BFU530X.pdf) uses emitter leads 2 and 4. The [BFG135](https://www.nxp.com/docs/en/data-sheet/BFG135.pdf) and [BFG541](https://www.nxp.com/docs/en/data-sheet/BFG541_CNV.pdf) use 1 and 3. Check emitter assignments by package when replacing symbols.

[SYTX2-451-5W](https://www.minicircuits.com/pdfs/SYTX2-451-5W%2B.pdf#page=2) uses isolated configuration C. Check that the primary is wired to 4 and 1 and the secondary to 5 and 8. Dots mark 4 and 5. Only 2, 3, 6 and 7 are grounds.

### CERN external contacts and RF terminals

A relay can have PCB coil pins and separately wired switch contacts. When comparing a footprint, TIARA lists the latter under **Wire separately off the PCB**. The optional hidden symbol property `TIARA_ExternalPins` takes a comma-separated list of visible passive pin numbers, for example `4,6`. The contacts remain available for wiring and netlisting. Comparison rejects unknown or duplicate numbers, hidden or selectable contacts, other electrical types and any overlap with copper. Unlisted pins still need matching copper lands. A valid comparison covers the entire package.

The [Pickering 63](https://www.pickeringrelay.com/wp-content/uploads/pdfs/62-63-high-voltage-reed-relays.pdf) uses PCB pins 1 and 2 for the coil. Connect the two top terminals separately. The drawing keeps CERN identifiers 4 and 6 for those contacts, now on unit 2 only. Form A is normally open. Form B is normally closed and requires the positive coil connection at the red mark. Check the physical orientation before assembly. On the Meder MRE05-1A79-BV043, pin 2 connects to the shield. TIARA leaves 4 and 6 flagged as missing until the mounting arrangement of that exact variant is confirmed.

The [Finder 46.52](https://cdn.findernet.com/app/uploads/S46EN.pdf#page=11) uses two changeover contacts. Normally closed pins 12 and 22 conduct to 11 and 21 at rest. The 97.12 socket needs distinct normally open contacts 14 and 24. Check existing boards against the copper-side drawing, including both coil connections. [Coil code 9.024](https://cdn.findernet.com/app/uploads/S46EN.pdf#page=4) specifies **24 V DC**. For all four relay symbols, the standard view remains the default. The alternative uses IEC 60617 operating devices and make, break or changeover contacts.

**Recheck existing RF wiring when updating these parts.**

- [IXYS DE275-102N06A, figure 5](https://datasheet.octopart.com/DE275-102N06A-IXYS-datasheet-180481430.pdf#page=4) shows six leads and an isolated substrate. In CERN footprint order, gate is 2 and drain is 5. TIARA joins the four sources 1, 3, 4 and 6. Remove any old connection to the fictitious EP 7 and check that 6 is on the source net.
- [Mini-Circuits SYTX1-52HP-15W](https://www.minicircuits.com/pdfs/SYTX1-52HP-15W%2B.pdf#page=2) has a 20 to 520 MHz passband. The dotted terminals are 1 and 8. The other ends of the primary and secondary ports are 4 and 5. [Configuration G](https://blog.minicircuits.com/lexicon-of-balun-and-transformer-configurations/) passes DC. Its drawing shows two transmission paths across the device. Ground 2, 3, 6 and 7 externally. The CERN AH1647-4 footprint assigns the centre copper to 6, so there is no separate pad 9.

### CERN reed relays, RF parts and planar cores

Check earlier schematics that use the [Coto 9117](https://www.cotorelay.com/wp-content/uploads/2014/09/9011_series_reed_relay_datasheet.pdf#page=2) or [DLFCN-290](https://www.minicircuits.com/pdfs/DLFCN-290%2B.pdf). On the 9117, coil pin 1 is positive. The diode bar faces pin 1. Pins 3 and 4 form one normally open contact. On the filter, disconnect any ground wire on pad 4 before routing it as the second RF output. Inputs are 1 and 6, outputs are 3 and 4, and both ground pads 2 and 5 need return connections. TIARA keeps those two pads separate so each connection can be checked.

The [BFP720](https://www.infineon.com/assets/row/public/documents/24/49/infineon-bfp720-ds-en.pdf?fileId=5546d46265f064ff01663896583f4e98#page=1) has one base on 1, one collector on 3 and two emitter leads on 2 and 4. TIARA keeps both emitter numbers visible and joins them internally. The mechanical E cores and matching I plates stay in the bill of materials and on the board without adding a simulated winding.

**Do not route from either 27E046 drawing.** [TE](https://www.te.com/en/product-1419106-4.html) specifies a three-pole KUP socket with 11 terminals. The CERN footprint and primary drawing expose only A1 and A2. The independent `[alt]` drawing has ten numbered contacts. Both entries retain their original pin positions pending a verified footprint.

### CERN crystal contacts, oscillator controls and RF switches

**Check crystal case connections before updating existing boards.** The same four-corner layout can mean different things. TIARA keeps each original endpoint and makes the electrical rules follow the declared function.

| Part | External wiring | Internal connection |
| --- | --- | --- |
| [Epson MA-506](https://download.epson-europe.com/pub/electronics-de/quartz/ma505_6.pdf) and [Abracon ABS25](https://abracon.com/Resonators/abs25.pdf) | Connect the crystal to 1 and 4. Leave 2 and 3 open. | The generic NC symbol no longer draws a jumper between 2 and 3. |
| [Murata XRCGB24M000F1H17R0](https://atta.szlcsc.com/upload/public/pdf/source/20210703/FCEDB519F7C27805F8168E21B6A1FBB7.pdf#page=3) | Use 1 and 3. Leave both other corners unwired. | The drawing shows a copper link between 2 and 4. They share one unused terminal. A wire at either corner triggers an error naming that pad. |
| [Jauch SMU5](https://www.jauch.com/downloadfile/57fde33fcf08a_1e93273696ac089e6d0e/smu5.pdf) | Use 1 and 4 for the crystal. | Contacts 2 and 3 share the metal case. |
| [Wenzel 501-27514-14](https://wenzel.com/wp-content/parts/501-27514.pdf) | RF output on 1, +15 V on 2 and electrical tuning on 3. | Package B has six leads. Contacts 4, 5 and 6 share the case ground. |
| [Wenzel Onyx IV 501-22578-01](https://wenzel.com/wp-content/parts/501-22578.pdf) | RF output on 1, ground on 2, tuning on 3, 4 open and +12 V on 5. | The old description put the supply on the unused lead. |

The [SiT5302 33VQ](https://www.yxc.hk/uploadfiles/2021/11/SiT5302.pdf?AspxAutoDetectCookieSupport=1#page=2) needs `Oscillator 1VC 2GND 3CLK 4VDD` in the catalogue. Pin 1 tunes the frequency. Check any existing enable wire. The [Si571](https://www.skyworksinc.com/-/media/SkyWorks/SL/documents/public/data-sheets/Si570-71.pdf#page=30) uses separate VC and OE inputs. The [LMK61E07](https://www.ti.com/lit/ds/symlink/lmk61e07.pdf#page=3) carries SDA and SCL on 1 and 2. On the [LMK61E2](https://www.ti.com/lit/ds/symlink/lmk61e2.pdf#page=3) those positions are enable and address selection, with SDA and SCL on 7 and 8. The [AD2S99](https://www.analog.com/media/en/technical-documentation/data-sheets/ad2s99.pdf#page=2) loss-of-signal output requires a pull-up.

The [ZMSW-1211](https://www.minicircuits.com/pdfs/ZMSW-1211.pdf) drawings represent the PCB side of the assembly. All five JJ77 mounting and case lands carry pad number 1. Its SMA and control connections belong to the external wiring. The second view shows mating connectors and has no separate catalogue row.

The older VX-501-0253 enable code, the third MS3V mounting land, individual case assignments in the generic four-pad ground family and the mixed four-pin voltage-controlled oscillator options remain under review.

### CERN protection diodes and oscillator options

**Review existing wiring before replacing a symbol.** The updated drawings keep the original wire endpoints. Several functions at those positions were wrong. Recheck the board against the package drawing before routing.

| Device | What to check |
| --- | --- |
| [DRTR5V0U2SR](https://www.diodes.com/datasheet/download/DRTR5V0U2SR.pdf) and [DRTR5V0U4SL](https://www.diodes.com/datasheet/download/DRTR5V0U4SL.pdf) | The two-channel array uses ground on 1 and VCC on 4. The four-channel part used a copy of that circuit. Its protected lines are 1, 2, 4 and 5, ground is 3 and 6 stays open. Remove any old connection from 4 to VCC. |
| [CDSOT23-T03LC](https://www.bourns.com/docs/product-datasheets/cdsot23-t03lc_t36lc.pdf) and [ESD122](https://www.ti.com/lit/ds/symlink/esd122.pdf#page=3) | CDSOT23 has a common anode on 3. ESD122 uses ground on 1 and two separate protected lines. Confirm the DFN orientation before assigning the two channels. |
| [LC03-3.3B](https://www.littelfuse.com/assetdocs/littelfuse-tvs-diode-array-lc03-3-3-datasheet?assetguid=D83420F8-A78B-4E54-BDF9-C8F98DE21314) and [IDL08G65C5](https://www.infineon.com/assets/row/public/documents/24/49/infineon-idl08g65c5-ds-en.pdf#page=2) | The surge protector joins 1 and 8, 4 and 5, and the four middle contacts 2, 3, 6 and 7. ThinPAK pads 1 and 2 stay open, 3 and 4 share the anode and 5 is the cathode. |
| [HSMP-3866](https://www.rxelectronics.si/datasheet/54/HSMP-3866-TR2G.pdf) | RF ports are 1 and 3. Pin 2 biases the series pair. Pins 4 and 5 bias the shunts. Check any nets originally labelled GND or VBUS. |
| [FP-1310-5I](https://www.vniva.com/pdf-c8/FP-1310-5I-50SMF-FCAPC.pdf#page=6) | The laser cathode goes to 2, the monitor anode to 3, and the two share 4. Keep ground on 1. The CERN case lands on 5 remain separate pending verification. |
| [VS-40HF100](https://www.vishay.com/docs/93513/vs-40hfrseries.pdf) and [VS-70HFR](https://www.vishay.com/docs/93521/vs-70hfrseries.pdf) | Pad 1 is the stud, cathode on the first part and anode on the second. The circle represents a flying lead without a second PCB pad. Model it separately if the netlist needs both ends. |

The oscillators offer Standard and IEC 60617 views. In both, the [SiT3372](https://www.sitime.com/datasheet/SiT3372#page=15) E package joins its center pad to ground. The [SiT9365](https://www.sitime.com/api/gated/SiT9365-datasheet.pdf#page=14) E package has an electrically isolated thermal pad. Both B packages omit it. The [Si511](https://www.skyworksinc.com/en/products/-/media/SkyWorks/SL/documents/public/data-sheets/si510-11.pdf#page=14) and [Si545](https://www.skyworksinc.com/-/media/SkyWorks/SL/documents/public/data-sheets/si545-datasheet.pdf#page=2) order codes in this snapshot select active-high enable on pin 1. Check the third option letter when choosing another part.

For [Si570](https://www.skyworksinc.com/-/media/SkyWorks/SL/documents/public/data-sheets/Si570-71.pdf#page=29) order code `570CAC000121DG`, select `Oscillator SILICON-LAB_Si570-CMOS`. Pin 5 must stay open. The existing differential symbol drives both 4 and 5. The CMOS variant is an additional TIARA entry outside the original review count. Database users must update the matching catalogue row separately.

The unverified optical case and substrate connections, Municom polarity, MEMS actuator return, LP1A4 mounting unit, crossed FCI lens and flat packages, and three-pad TO-220-HFLIP variants remain under review. The bridge footprint FAIRCHILD_GBU_H places its separate MECH1 mounting hole outside the four electrical terminals.

### CERN navigation switches, optical devices and clock controls

**Check existing boards before replacing these symbols.** The library keeps the previous wire endpoints. Corrected pin names and device functions can expose wires that were connected to the wrong land. Compare the resulting netlist with the actual board.

| Device | Wiring and migration |
| --- | --- |
| [ST SPT02-236DDB](https://www.st.com/resource/en/datasheet/spt02-236ddb.pdf#page=1) | **The common cathode is the center land 2 in CERN's ST_UQFN-2L.** The old drawing showed it on 3. Outer lands 1 and 3 are A1 and A2. Check both nets and the polarity of the two branches. |
| [Pletronics OLA5007-100.0M](https://media.digikey.com/pdf/Data%20Sheets/Pletronics%20PDFs/OLA5007-100.0M.pdf#page=1) | **The supply on 5 is 5 V nominal.** The old description said 12 V. Pins 3 and 4 were marked NC. The [package drawing](https://media.digikey.com/pdf/Data%20Sheets/Pletronics%20PDFs/OLA5007-100.0M.pdf#page=3) assigns voltage control to 3 and reference output to 4. Pin 1 carries RF and 2 connects to the case and ground. |
| TE [1-1825010-4](https://www.te.com/en/product-1-1825010-4.html) and [2-1825010-2](https://www.te.com/en/product-2-1825010-2.html) | **Both CERN descriptions say 115 V DC.** TE specifies 20 V DC for the first switch and 115 V AC or 28 V DC for the second. Verify the exact switch and load conditions before selecting a rating. |
| [ALPS SKQUCAA010](https://s3.amazonaws.com/snapeda/datasheet/SKQUCAA010_ALPS.pdf#page=2) and [APEM MU-AS90R](https://www.apem.com/storage/datasheets/files/PCB_MU_serie/media/PCB-MU-serie.pdf#page=2) | The three left contacts are A, B and C. Pad 4 is common, 5 is the fourth direction and 6 is the center push. APEM calls these three contacts D, E and F. The previous APEM drawing showed the center push on 4. |
| [APEM PT65](https://www.ic-components.pt/files/d7/PT65727.pdf#page=1) | Code 21 connects dial positions 1, 2, 3 and 0 to terminals 1, 2, 3 and 4. TIARA joins the two commons for that part. The weighted 1, 2, 4, 8 template covers several families and leaves its commons separate. Both drawings now have a single electrical unit. The [terminal diagrams](https://www.ic-components.pt/files/d7/PT65727.pdf#page=4) distinguish decimal and weighted switches. |
| [Lorlin CK1049](https://www.mantech.co.za/Datasheets/Products/CK-SERIES_LORLIN.pdf#page=3) and [Unimec 15502 and 15552](https://cdn-reichelt.de/documents/datenblatt/C200/UNIMEC-TASTER.pdf) | CK1049 uses one pole A. B, C and D belong to other versions of the shared footprint. The Unimec modules close 1–2 and 7–8 at rest. The other position closes 3–4 and 5–6. Wire any changeover commons on the board. |
| [Avago SFH250](https://media.digikey.com/pdf/Data%20Sheets/Avago%20PDFs/SFH250%2CSFH250V.pdf) and [SFH756](https://www.infinite-electronic.kr/datasheet/b5-SP000063814.pdf) | The SFH250 receives light and its two arrows now point inward. The SFH756 emits light. Its catalogue entry incorrectly calls it a photodiode detector. Both CERN footprints assign anode to 1 and cathode to 2. |
| [SEMiX302KT16s](https://datasheet.octopart.com/SEMIX302KT16S-Semikron-datasheet-11750210.pdf#page=4), [SK 120 KQ](https://www.pilianidis.gr/images/sync_products/01-SK120KQ12/SK120KQ12.pdf#page=3) and [2N6400](https://docs.rs-online.com/8e02/0900766b813a45f9.pdf#page=1) | TIARA joins the SEMiX terminals in groups 1–9, 2–5 and 3–4–7. The SK 120 pairs 10–11 and 14–15. The horizontal 2N6400 connects anode 2 to tab 4. Check for joined nets on reload. |
| [CLA60MT1200NTZ](https://www.allelcoelec.com/datasheets.59/CLA60MT1200NTZ.pdf#page=4) | CERN numbers the two small leads 1 and 2 and the large tab 3. In this footprint T1 uses 1, gate uses 2 and T2 uses 3. The manufacturer's schematic uses 3 for the gate and 2 for T2. |
| [SP3012-06UTG](https://www.littelfuse.com/assetdocs/tvs-diode-array-spa-sp3012-datasheet?assetguid=9fbe09c9-efee-4022-a889-ca0005cd9b07#page=1) | The seven extra pads need PCB traces to their opposite contacts. Route pairs 1–14, 2–13, 3–12, 4–11, 5–10, 6–9 and 7–8. Pin 10 is ground. TIARA keeps each pair separate until wired. |
| [TPD1E05U06DPY](https://www.ti.com/lit/ds/symlink/tpd1e05u06.pdf#page=3) and [uClamp3301H](https://datasheet4u.com/pdf/574145/UCLAMP3301H.pdf#page=4) | Pin 1 protects the line and 2 returns to ground. The old electrical types were interchanged. |
| [Renesas XL](https://www.renesas.com/en/document/dst/xl-family-low-phase-noise-quartz-based-pll-oscillators-datasheet?r=123676) and [XU](https://www.renesas.com/en/document/dst/xu-family-low-phase-noise-quartz-based-pll-oscillators-datasheet) | Leave pin 5 open for the single-ended XLH option. XLL and XUL use pin 5 for the complementary output. All three options enable on 1. Leave pad 2 open. |
| [Epson RTC-8564JE](https://download.epsondevice.com/td/pdf/brief/RTC-8564JE_en.pdf) and [SiTime SiT3821](https://media.digikey.com/pdf/Data%20Sheets/SiTime%20PDFs/SiT3821.pdf#page=2) | On the Epson clock, SCL 6 is an input, SDA 7 is bidirectional and interrupt 10 is open drain. Disabling the CMOS clock forces it low. The SiTime 7050 package uses OE on 2 and puts outputs 4 and 5 in high impedance when disabled. |

Nine entries still need evidence. Verify DS16C1-8 commoning, the PT65721L508 assignment to the weighted template, the exact STS240PC04 contact sequence and the two mounting lugs both numbered 7 on the A211MD9AQ04 footprint. The SKNa 20 has one numbered lead and no routable stud return. Check the three omitted SP3012-03 lands, the STH1W44-LP monitor return, the Rakon ROX2522S4 package and the [OS560 reference option](https://www.ecsimple.com/files/a5/os560-2005-015.pdf#page=2) before use.

### CERN switch contacts, protection terminals and clock supplies

**Review existing schematics before updating.** Some drawings included terminals which do not exist on the part. Disconnect wires from removed pins and check the new netlist against the board.

| Device | Wiring and migration |
| --- | --- |
| [ESD7016MUTAG](https://www.onsemi.com/download/data-sheet/pdf/esd7016-d.pdf#page=1) and its alternative | Both drawings now expose eight numbered pins. Remove any wires to 9 and 10. The two footprint tabs marked NC have no electrical function. Check the choice of VBUS or ground on 3 and the ground return on 6 against the [application circuits](https://www.onsemi.com/download/data-sheet/pdf/esd7016-d.pdf#page=6). |
| [Semtech SL12.TC](https://www.micro-semiconductor.de/datasheet/60-SL12.TCT.pdf#page=5) | **Disconnect ground from pad 3 and leave it open.** Use 1 and 2 for the protected circuit. |
| [Littelfuse SLVU2.8HTG](https://www.littelfuse.com/assetdocs/tvs-diode-array-spa-slvu2?assetguid=db7f7519-f00a-4448-9e4f-404cf8bc4400#page=3) | Pad 3 is the common junction. One configuration protects the line on 3 with both 1 and 2 grounded. Check which configuration the board uses. |
| [PESD3V3S4UD](https://assets.nexperia.com/documents/data-sheet/PESD3V3S4UD.pdf) and [PESDxS5UD](https://assets.nexperia.com/documents/data-sheet/PESD15VS5UD.pdf) | Assign the diode units to the same physical package to share the anode. The four-channel part joins 2 and 5. The five-channel part shares 2. A second package has its own anode. |
| [RClamp0524PA](https://www.mouser.com/datasheet/2/761/SEMT_S_A0005071119_1-2575775.pdf) and [RClamp0544T](https://www.mouser.com/datasheet/2/761/SEMT_S_A0000112816_1-2575500.pdf) | The 0524PA footprint combines the two ground positions 3 and 8 into one 1.55 × 0.4 mm land numbered 3. Pins 6, 7, 9 and 10 are unused. The 0544T returns through exposed pad 9 and leaves 5–8 unused. |
| E-Switch 1004P3 and [NKK UB225](https://www.nkk.com/documents/products/illuminated_pushbutton/ub2/ub2illuminated.pdf#page=4) | The four toggle poles have commons 2, 5, 8 and 11 and an off position in the middle. Mounting tabs remain separate. The UB225 closes 1–3 and 4–6 at rest, then 1–2 and 4–5 when pressed. |
| [Würth 461011220101](https://www.we-online.com/components/products/datasheet/461011220101.pdf) | Pads 1 and 2 are one side of the detector, 3 and 4 the other. Check for nets that will join on reload. |
| [TT EN16AB](https://www.ttelectronics.com/TTElectronics/media/ProductFiles/Datasheet/EN16AB.pdf) and tilt switches | The encoder uses unit A only. Its two empty drawing units were removed. `Tilt Switch Type1_1` illustrates five operating positions. Its 20 repeated terminals were removed. Replace any electrical placement with the actual tilt switch and reconnect it. The illustration is excluded from simulation, board transfer and the BOM. |
| [FXO-LC53](https://media.digikey.com/pdf/Data%20Sheets/IDT/FXO%E2%80%90LC53_Series.pdf#page=6) and [ECX2-LMV](https://ecsxtal.com/store/pdf/ECX2-LMV.pdf#page=3) | VDD on Fox pin 6 is a supply input. Both parts leave pin 2 open and put outputs 4 and 5 in high impedance when disabled. The FXO-HC73 drawing keeps the pin positions of the respective CERN revision. |
| [IDT 8N4Q001](https://www.renesas.com/ja/document/dst/idt8n4q001-datasheet#page=2) and [Kyocera KT7050A](https://ele.kyocera.com/sites/default/files/assets/products/crystal-device/kt7050_e.pdf) | Leave IDT pad 1 unused. SDATA on 9 is an input. Disabled outputs 6 and 7 enter high impedance. The Kyocera uses ground on 10 and enable on 8. Leave 1, 2, 3, 6 and 7 open. |

Six entries still require confirmation before use. The [MCMT5 drawing](https://www.tautec-electronics.de/Datenblaetter/Schalter/MCMT5.pdf#page=3) marks 2 as dummy. The five-way CERN entry still has E on 2 pending the exact variant drawing. B and D now agree with the artwork on 4 and 6. Verify bracket continuity on the NKK G12JHD and B12JJVC and the KVG O.30.800813-LF reference direction. TIARA continues to reject overlapping contacts on the RBS 040200. The [available drawing](https://docs.rs-online.com/05f0/0900766b8066b85f.pdf#page=1) identifies the part as RBS 040100 in its title block, so it cannot establish the 040200 contact pairs. The [five-pin AXIOM45](https://www.axtal.com/cms/docs/doc86233.pdf#page=3) supplies VREF on 2. CERN also assigns an AXIOM45ULN-24 revision 1 to this drawing. Check its revision before placement. [ULN revision 5](https://www.axtal.com/cms/docs/doc91628.pdf#page=3) has seven pins with VREF on 3.

### CERN illuminated switches, protection arrays and oscillator controls

**Check existing boards before replacing symbols.** This group keeps the original library keys, pad numbers and wire endpoints. Correcting a label leaves the existing wire attached to the same pad. TIARA's internal connections can join nets that older drawings treated as separate.

| Device | What to check |
| --- | --- |
| [Infineon ESD5V3L1U-02LRH](https://media.digikey.com/pdf/Data%20Sheets/Infineon%20PDFs/ESD5V3L1U-02LRH.pdf#page=4) | **The protected signal belongs on pin 1 and ground on pin 2.** The previous names were reversed. Check the physical orientation and both nets. |
| [CTS 228ADS2](https://www.ctscorp.com/Files/DataSheets/Switches/Tactile-Switches/CTS-Switches-Tactile-228A-Series-Datasheet.pdf#page=6) | Unit A is one normally open switch. Pads 1 and 2 form one side, pads 3 and 4 the other. Unit B contains the antiparallel LEDs. The [ordering table](https://www.ctscorp.com/Files/DataSheets/Switches/Tactile-Switches/CTS-Switches-Tactile-228A-Series-Datasheet.pdf#page=1) distinguishes AW (amber and white) from RG (red and green). CERN lists the RG part number for both. |
| [MEC 3A](https://www.apem.com/storage/datasheets/files/MEC_switches_serie_MULTIMEC3A/media/MEC-switches-serie-MULTIMEC3A.pdf#page=2) and [3F](https://www.apem.com/storage/datasheets/files/MEC_switches_serie_MULTIMEC3F/media/MEC-switches-serie-MULTIMEC3F.pdf#page=3) | Each of the five Navimec buttons has its own pair 1–2 and pair 3–4. The letters identify independent buttons. No row or column is shared. |
| [NKK A11JV1](https://www.nkkswitches.com/products/toggle-switches/a-series/a11jv1) | This is an OFF–ON switch. The historic key contains SPDT. The two electrical terminals remain 3 and 1. No connection is inferred for footprint pad 4. |
| [NUP4201DR2](https://www.onsemi.com/download/data-sheet/pdf/nup4201dr2-d.pdf#page=1) | REF1 connects pads 2 and 3. REF2 connects 5 and 8. Signal pads 1, 4, 6 and 7 remain independent. |
| [PESD3V3L5UY](https://assets.nexperia.com/documents/data-sheet/PESDXL5UF_V_Y.pdf#page=1) and [PESD1LVDS](https://assets.nexperia.com/documents/data-sheet/PESD1LVDS.pdf#page=2) | Select the same package for all five single-diode units to share anode 2. The LVDS array joins grounds 3 and 8 and leaves 6, 7, 9 and 10 unconnected. |
| [ASVTX-11](https://abracon.com/Oscillators/ASTX11_ASVTX11.pdf#page=2) and [SG-3030](https://download.epsondevice.com/td/pdf/brief/SG-3030CM_en.pdf#page=1) | The ASVTX lookup key still says 1VCC. **Pin 1 is voltage control.** The supply enters on 6. Epson VIO on pin 1 supplies the output stage. |
| [AOCJY](https://abracon.com/Support/AppsManuals/Oscillators/AOCJY%20Vref%20App%20Note.pdf#page=1) | Pin 2 supplies a regulated reference. Drive VC on pin 1. |
| [AK2A](https://abracon.com/datasheets/AK2A.pdf), [AK7](https://abracon.com/datasheets/AK7.pdf) and [ASG-D](https://abracon.com/Precisiontiming/ASG-D.pdf#page=1) | Disable places both outputs in high impedance. The AK option 1 and ASG-D XO use OE on pad 1 with pad 2 unused. The [ASG-D VCXO](https://abracon.com/Precisiontiming/ASG-D.pdf#page=4) uses VC on pad 1 and OE on pad 2. |

The ALPS EC11B encoder keeps A, B, C and push contacts D and E together in unit A. Its two empty drawing units were removed. The Schneider head and fixing collars have no electrical terminals. Place the [ZB6E2A contact block](https://www.se.com/uk/en/product/ZB6E2A/single-contact-block-for-head-%C3%B816-1nc-pins-for-pcb/) separately. The E88CC remains an illustration. Its CERN footprint lacks numbered pads, so the drawing is excluded from simulation, board transfer and the BOM.

[Contact and clock tests](../apps/tiara-desktop/src-tauri/src/desktop/parts/tests/cern_contacts.rs) exercise 16 alternative switch drawings and 19 alternative oscillator drawings. The [package tests](../apps/tiara-desktop/src-tauri/src/desktop/parts/tests/packages/switches_and_semiconductors.rs) place two five-diode packages, reload the design and check that each common anode stays local to its package.

### CERN selectors, rectifiers and differential clocks

**Check existing boards and wires before updating these symbols.**

* The [Nidec CS-4-12XA](https://www.nidec-components.com/e/catalog/switch/cs-4.pdf#page=4) common is the single land opposite the pair. On CERN footprint `SW_NIDEC_CS-4-12XA` the common moves from 2 to **3**, and the second throw moves from 3 to **2**. The first throw stays on 1. The old lookup key still contains `1 OFF`. The [switching table](https://www.nidec-components.com/e/catalog/switch/cs-4.pdf#page=2) shows two positions. Only the CS-4-22YB of this pair has a center-off detent.
* On the four-pole CK1052 selector, reconnect throws 9–12 at the outer ends of the left leads. Their schematic endpoints move from x = 0 to −5.08 mm. Pad numbers and vertical positions stay fixed. The two rotary code switches retain their complete first unit. The former second and third units had no terminals.
* On [Infineon DDB6U145N16L](https://sy-dep-epc-lpc.web.cern.ch/components/datasheets/epc-lpc%20%28converters%29/DDB6U145N16L_Diode-Rectifier-Bridge_INFINEON.pdf#page=3), the old GND and VDD labels were reversed relative to the rectifier polarity. **Pad 4 is DC positive. Pads 5 and 6 are DC negative and connected internally.** The three AC phases enter on pads 1, 2 and 3. Check the mounting side before layout. CERN's ISOPACK footprint lists 1, 2 and 3 from right to left, the reverse of the datasheet terminal view.
* `Bridge Rectifier Tri` is a pinless illustration. The two assigned CERN footprints `VISHAY_D-63` and `SEMIKRON_G11B` each contain only one numbered pad. The illustration is excluded from simulation, board transfer and the BOM. Do not use it to wire the 26MT160 or SKD25/08.

The alternate single-phase bridges use the IEC 60617 rectifier diamond with a diode pointing toward the positive terminal. The three-phase DDB6U145N16L view shows all six rectifiers. A dot marks a junction. Wires that cross without a dot remain separate.

| Part | Wiring and role checks |
| --- | --- |
| [APA4401040001](https://www.coherent.com/media/resources/datasheet/networking/850nm-14gbps-dual-top-contact-multimode-vcsel-array.pdf#page=3) | Drive P1–P4 individually. N1–N4 share the cathode. M1–M4 are mechanical. DIEPAD is separate. |
| [BAV99S](https://assets.nexperia.com/documents/data-sheet/BAV99S.pdf#page=1) and [BZA462A](https://assets.nexperia.com/documents/data-sheet/BZA462A.pdf#page=3) | The two BAV99S series junctions are 6 and 3. The BZA462A has common anodes on 2 and 5. |
| [CDNBS08-SRDA](https://bourns.com/docs/product-datasheets/cdnbs08_srdaxx_4.pdf#page=1) | Reference pads 2 and 3 share one rail. Pads 5 and 8 share the other. The four protected signals stay separate. |
| [CDDFN10-0506N](https://www.bourns.com/docs/product-datasheets/cddfn10-0506n.pdf#page=4) | Ground both 9 and center pad 11 on the board. Leave 3 and 8 unconnected. The diagram on page 1 shows the series diode at supply pin 2. |
| [CDSOT23-SLVU2.8](https://bourns.com/docs/product-datasheets/cdsot23-slvu2.8.pdf#page=1) | Pad 3 is the common node. The original diode directions match the device drawing. |
| [CCLD-033](https://www.crystek.com/Specification/CCLD-033#page=3) | Leave pin 2 open. Driving enable low puts true output 4 and complementary output 5 in high impedance. The [SG-8002](https://download.epsondevice.com/td/pdf/brief/SG-8002CA_en.pdf#page=2) OE option also has a three-state output. |

[Regression tests](../apps/tiara-desktop/src-tauri/src/desktop/parts/tests/cern_selectors.rs) cover both styles of the 16 switches and 15 oscillators, the three single-phase bridges, the three-phase rectifier and the VCSEL array, plus selected protection arrays. Each placement is wired, saved and reopened.

### CERN push-buttons, diode pairs and programmable clocks

The 18 push-button symbols retain their contact positions and add an IEC 60617 drawing with a plunger. The 21 switch units have 80 passive terminals in both styles. A normally closed contact remains available for wiring. Mechanical links do not connect nets.

* The [MJTP2205](https://www.mouser.com/catalog/specsheets/appms00297-1.pdf#page=4) and [TL2243](https://www.e-switch.com/product/tl2243-series-dual-through-hole-right-angle-tactile-switch/) have two independent normally open contacts. Pad 5 remains separate. The [SPUJ193700](https://tech.alpsalpine.com/e/products/detail/SPUJ193700/) latches four changeover poles together.
* `PB SPST 12NO-34NO` has pads 1 and 2 at one endpoint and 3 and 4 at the other. The [Würth 435451019820](https://www.we-online.com/components/products/datasheet/435451019820.pdf#page=1) has 1 and 4 together, opposite 2 and 3. The old label repeated 2 and omitted 4. In both drawings, each stack now has a common pin name and its actual pad numbers. Keep the case lead separate.
* The two knob accessories have no electrical terminals. A drawing on a cap does not place a switch.

For the 16 dual diodes with shared leads, place the second unit in the **same package** to share the common anode, cathode or series junction. Starting a new package keeps the two devices independent. The four-pad Schottky pair stacks its cathodes on 2 and 4. The dual unidirectional TVS has one common pin 3. The [BZV49](https://assets.nexperia.com/documents/data-sheet/BZV49_SERIES.pdf#page=3) has a common anode on 1 and 3, with cathode 2. The [SP720](https://www.littelfuse.com/~/media/electronics/datasheets/tvs_diode_arrays/littelfuse_tvs_diode_array_sp720_datasheet.pdf.pdf) protects 14 independent signal lines.

Check the specific package before connecting repeated lead names on the generic three- and four-pad rectifiers. For example, the [ADR5040](https://www.analog.com/media/en/technical-documentation/data-sheets/ADR5040_5041_5043_5044_5045.pdf#page=1) recommends routing its test pin 3 to V+ on 1. TIARA leaves that board connection to the designer.

The alternative [LTC6902](https://www.analog.com/media/en/technical-documentation/data-sheets/6902f.pdf), [LTC6908](https://www.analog.com/media/en/technical-documentation/data-sheets/LTC6908-1-6908-2.pdf) and [LTC6992](https://www.analog.com/media/en/technical-documentation/data-sheets/LTC6992-1-6992-2-6992-3-6992-4.pdf) drawings use a pulse waveform. On the six-lead LTC6908, pin 1 supplies power and pin 4 controls modulation. On the six-lead LTC6992, pin 4 is the divider input.

**Check the full [Si549 ordering code](https://www.skyworksinc.com/-/media/SkyWorks/SL/documents/public/data-sheets/si549-datasheet.pdf#page=2) before reusing a symbol.** The CERN `Si549-AB` entry represents the single CMOS part 549CBAC000112ABG. Its clock is on 4. Leave 2 and 5 open. For differential parts use a matching pinout with both clock outputs. The two CD entries use OE on 2 and NC on 1. The G option has FS0 on 1 and OE on 2. Disabled outputs enter high impedance.

The [placement tests](../apps/tiara-desktop/src-tauri/src/desktop/parts/tests/packages/switches_and_semiconductors.rs) wire the terminals and reopen the saved circuits. The switch and clock alternatives preserve the original wire endpoints.

### CERN switch contacts, protection arrays and timing parts

**Review the board before replacing `ESD3V3U4ULC [alt]`.** [Infineon’s package diagram](https://www.infineon.com/assets/row/public/documents/non-assigned/49/infineon-esd3v3u4ulc-ds-en.pdf#page=4) places ground on the central land 3. The old alternative assigned ground to 9, I/O3 to 3, I/O4 to 4 and NC to 5. Their replacements are 3, 4, 5 and 9 respectively. Both entries now use pads 1, 2, 4 and 5 for channels and 6 through 9 for unused leads.

Both [PUSB3AB4](https://assets.nexperia.com/documents/data-sheet/PUSB3AB4.pdf#page=2) drawings keep their pin numbers. The channel names follow the four individual protection paths. Ground is on 3 and 8. The package views identify the terminals directly. Use the manufacturer diagrams for the internal protection circuit. The generic A2C3 diode descriptions refer to CERN pad numbers. For example, [BAL74](https://assets.nexperia.com/documents/data-sheet/BAL74.pdf#page=3) has its anode on 2 and cathode on 3. The C1A2 variants use two pads.

The 22 DIP switch entries offer alternate drawings based on IEC 60617 make, break and changeover contacts (07-02-01, 07-02-03 and 07-02-04). A broken line links the operation of two poles. The contact terminals remain separate and passive. NC means normally closed on a changeover switch. The [CTS 204 series](https://www.ctscorp.com/Files/DataSheets/Switches/DIP-Switches/CTS-Switches-DIP-204-Series-Datasheet.pdf#page=3) and [206-125](https://www.ctscorp.com/Files/DataSheets/Switches/DIP-Switches/CTS-Switches-DIP-206-Series-Datasheet.pdf#page=5) retain four pads per paired position. The 206-125 has five positions and 20 pads in both the single and split drawings.

On the Epson [EG-2102CA](https://download.epsondevice.com/td/pdf/brief/EG-2102CA_en.pdf), [EG-2121CA](https://download.epsondevice.com/td/pdf/brief/EG-2121CA_en.pdf), [SG5032VAN](https://download.epsondevice.com/td/pdf/td_spxo_spso_mhz/SG5032VAN_X1G0042610020_en.pdf#page=3) and [SG7050VEN](https://download.epsondevice.com/td/pdf/td_spxo_spso_mhz/SG7050VEN_X1G0053311002_en.pdf#page=14), driving OE low places both clock outputs in high impedance. The two SG parts use LVDS. Leave pad 2 open. The [SG7050VEN pin table](https://download.epsondevice.com/td/pdf/td_spxo_spso_mhz/SG7050VEN_X1G0053311002_en.pdf#page=2) also permits VCC on pad 2, so the symbol uses a passive terminal there.

Two historical quartz library names remain available for catalogue lookup. The alternate drawing for `Quartz Crystal 1X 2GND 3X` shows the two internal load capacitors of the [Murata CSTNE_G](https://www.murata.com/en-us/products/timingdevice/ceralock/overview/lineup/cstneg) ceramic resonator. Connect their common pad 2 to ground. The [RV-8803-C7](https://www.microcrystal.com/fileadmin/Media/Products/RTC/Demoboard/RV-8803-C7_Demo-Board.pdf#page=3) is an I²C real-time clock. New placements use reference U, with a three-state clock on 2 and an open-drain interrupt on 6. The interrupt needs a pull-up.

### CERN oscillators

**Review existing PCB assignments before updating these three symbols.** The new pad numbers keep all wire endpoints in place. The two silicon clocks offer a square-wave drawing alongside the original crystal graphic.

- The [LTC6909 pin table and phase selection](https://www.analog.com/media/en/technical-documentation/data-sheets/6909fa.pdf#page=6) put OUT1 through OUT8 on pads 5 through 12. Use 1 and 13 for analog and digital power, 2 for ground, 3/4/15 for PH0/PH1/PH2, 14 for MOD and 16 for SET. With all phase selects low, all eight outputs enter high impedance. The CERN and KiCad Timer symbols both use three-state outputs.
- The [MAX7375](https://www.analog.com/media/en/technical-documentation/data-sheets/max7375.pdf#page=4) uses 1 for supply, 2 for the clock and 3 for ground. The old symbol used 3 for both clock and ground.
- The [AOCJY4A](https://abracon.com/parametric/oscillators/AOCJY4A-10.000MHZ-F-SW) uses the [AOCJY4 package](https://abracon.com/Support/PackageDrawing/Oscillators/AOCJY4.PDF). RF output is pad 4. Check whether pad 2 provides a reference or must stay open for the fitted variant. CERN revision `8c717fcf` already uses 4 and rearranges the terminals. TIARA keeps the wire positions from its pinned revision.

### CERN power supplies and isolators

The [UltraVolt D ordering table](https://www.advancedenergy.com/getmedia/93f29d3c-3e85-4dde-a57b-a90405cc0a97/ENG-HV-DSeries-235-01-10-20-23.pdf#page=4) specifies 4 kV for 4D and 6 kV for 6D. The 4D-24-N1 has a negative output. The new description corrects CERN’s 6 kV reference. The MEAN WELL IRM-30, IRM-60 and IRM-90 descriptions identify their respective series ratings. The [RAC04](https://recom-power.com/pdf/Powerline_AC-DC/RAC04-C_277.pdf) and [RAC10-K](https://recom-power.com/pdf/Powerline_AC-DC/RAC10-K_277.pdf) families no longer carry the 20 W description.

**Check existing boards before updating these parts.** The TMM 40 footprint at CERN revisions `41959205` and `8c717fcf` repeats pad 3. This assigns the AC line and positive DC output the same number. Do not route with that footprint. In `PWS_TRACO_TMM40`, change only the pad at (−40.65, 27.94) mm to 2. Keep the pad at (40.65, −27.94) mm as 3. Verify isolation on the board after refreshing the footprint. The [TRACO TMM 40 pinout](https://www.tracopower.com/sites/default/files/products/datasheets/tmm40_datasheet.pdf#page=5) gives 1 neutral, 2 line, 3 positive, 5 negative and 7 NC. TIARA supplies the symbol. The footprint correction is tracked separately in `TIARA-s10v.212.176`.

For IRM-03, verify the board’s AC wiring after updating the symbol. The [MEAN WELL through-hole drawing](https://www.meanwell.com/Upload/PDF/IRM-03/IRM-03-SPEC.PDF#page=4) places line on CERN pad 2, neutral on 1 and NC on 3. The old symbol used 1, 3 and 13 respectively. Output pads 16 (+) and 14 (−) stay in place.

The 72 supply drawings include two pinless annotations. On electrical modules a generated rail is a power output. A single-output return and the common of a split supply are passive. Both driven rails of a split supply are outputs. Each of the four Matsusada TS case contacts can be wired separately. No case contact automatically connects to earth.

- On the [COSEL TUNS300F](https://en.cosel.co.jp/tool/tag/pdf/TU300_500_700_manual.pdf#page=3) and [TDK-Lambda PFE300SA](https://product.tdk.com/system/files/dam/doc/product/power/switching-power/ac-dc-converter/catalog/pfe-sa_j.pdf#page=3), CERN lands 3, 4 and 5 carry R, +BC and −BC. Pin 6 is IOG on the COSEL and [open-drain ENA](https://product.tdk.com/system/files/dam/doc/product/power/switching-power/ac-dc-converter/instruction_manual/pfe300sa_500sa_ins.pdf) on the TDK. The [PFE500F](https://product.tdk.com/system/files/dam/doc/product/power/switching-power/ac-dc-converter/instruction_manual/pfe500f_apl.pdf#page=5) uses 17, 16 and 15 for R, +BC and −BC.
- A fitted NC lead is a no-connect pin, including [RAC04](https://recom-power.com/pdf/Powerline_AC-DC/RAC04-C_277.pdf#page=6) pin 7. Shared footprints may also have holes with no fitted lead. The [PMA15](https://mtm-power.com/wp-content/uploads/datenblaetter/pma-pcma15.pdf#page=6) dual omits 2 and 4. The [TMP 30 single and TMP 15 symmetric dual](https://www.tracopower.com/sites/default/files/products/datasheets/tmp_tmpm_datasheet.pdf#page=5) omit 4 and 6, and 3 and 7 respectively.

The [MID400](https://www.onsemi.com/pdf/datasheet/mid400-d.pdf#page=6) has antiparallel LEDs across 1 and 3. Pins 2 and 4 are unused and 7 is AUX. The corrected drawing keeps both LEDs clear of the NC pins. On the [TLP3910](https://toshiba.semicon-storage.com/info/TLP3910_datasheet_en_20220111.pdf?did=70690&prodName=TLP3910#page=2), leave the series LED midpoint at 2 open. TIARA joins the output cathodes on 4 and 5 internally. Both the [HCPL-7720](https://docs.broadcom.com/doc/AV02-0876EN#page=2) and the [RV1S9060A](https://www.renesas.com/en/document/dst/rv1s9060a-data-sheet-0?r=1505181#page=1) have driven logic outputs. Leave HCPL-7720 pins 3 and 7 open.
### CERN resistor networks and sensors

When placing a section of a divider or bussed array, select its existing package to share taps. Starting another package keeps its connections separate, even when both labels match. A wire to any section reaches the other occurrences of the same shared pad. An unplaced section adds no contacts.

The optional `TIARA_SharedPads` field lists passive pad numbers separated by commas. Each number is its own connection across units. For example, `2,5` on the dual Vishay divider keeps the two taps separate. A KiCad unit-zero bus also works. Only visible passive pads without selectable functions qualify. A stack requires all of its members to be shared. Drafts using shared pads require TSM version 42.

* The [Caddock HVD5](https://www.caddock.com/online-catalog/mrktg-lit/TypeHVD.pdf) connects 1–3 at the input and 4–5 at the tap. The [USVD2](https://www.caddock.com/online-catalog/mrktg-lit/TypeUSVD.pdf) needs an external trace between 3 and 4. TIARA leaves all four USVD2 pads separate.
* The [Bourns 4816P-2](https://www.bourns.com/docs/product-datasheets/4800p.pdf#page=2) uses pad 16 as its common contact. The [Panasonic EXBE](https://na.industrial.panasonic.com/products/resistors/smd-chip-resistors/series/57489) drawings use the two common lands numbered 1 and 6 in the CERN footprint. **Check existing boards for the old fictitious pad 16 on the split EXBE symbol.**
* On the [LT5400](https://www.analog.com/media/en/technical-documentation/data-sheets/5400fc.pdf#page=6), pin 9 is a separate substrate connection. Wire it explicitly. Replacing an old drawing removes the implicit EP supply. Confirm the new connection before using the sheet.
* The [Bourns PTL60](https://www.bourns.com/docs/product-datasheets/ptl4ee04f2c90e165f58a72ff000066632f.pdf#page=4) has a dummy terminal L. Pad 4 represents CERN’s additional copper area under the slider and has no implicit ground connection.
* The three thermistors and the varistor retain their original body and offer an IEC 60617 alternative with a temperature or voltage qualifier. The [TMP61](https://www.ti.com/lit/ds/symlink/tmp61.pdf#page=3) uses pin 2 for positive bias.

**Check catalogue assignments before selecting a high-voltage divider.** In CERN’s catalogue, the two 10 MΩ Metallux entries for 1:300 and 1:1000 and the 100 MΩ EBG entry for 1333:1 point to equal-resistance pairs. Those pairs cannot provide the listed ratios. Keep the four-terminal VHP4Z on the Current Sense Resistor drawing. The version with a case terminal has an extra contact that its footprint lacks.

### CERN fasteners, schematic graphics and bonding chips

**Before replacing an embedded symbol**, back up the sheet and check nearby wires. Both 48-way connector alternatives extend ten rows below their previous outline. Pads 1–28 retain their original positions. Pads 29–48 continue with odd numbers on the left and even numbers on the right. Open circles identify sockets and solid circles identify male contacts. The 19-way variants keep their single column. All ten connectable alternatives use passive leads. The original pinless connector illustrations stay available.

The 38 graphics with blank references and `*` values are annotations. Their placeholder fields are hidden and they stay out of simulation, the board and the bill of materials. Five- and six-conductor cable drawings now match their names. The triangular signal has its own description.

The CPCI-S Guide has two separate plated pads on EDA-04126-V1-0. Its second lead now reaches the other leg. Both Cable Clamp Type3 drawings keep their existing schematic contacts. The HELLERMANNTYTON_151-02246 footprint has two unnumbered mechanical holes, so neither hole provides a copper connection.

`Bush1`, `ETTINGER_05.60.422_h` and `Threaded Shank` each expose one pad at two locations. A wire at either location reaches the same pad. Wires attached at both locations share one net. TIARA accepts this only on a single passive pad with matching contact names and shapes, separate visible locations and no selectable functions, hidden supplies or internal bond groups. Drafts that use this feature require TSM version 40.

The full FBCM2023 drawing puts AMUX on 23 and keeps VDDA on 22. This matches the separate footprint pads and the reduced drawing’s AMUX location. **Verify pad 51 with the designer before using either variant.** The full drawing labels it VSSD and the reduced one labels it VDDD. TIARA preserves those labels pending confirmation.

The two MALTA symbols use [CERN’s published pad map](https://indico.cern.ch/event/1191719/contributions/5368092/attachments/2634938/4558298/AIDA_Valencia_v3.pdf#page=20) for D490–D575. Even pads are LVDD and odd pads are LVSS. Each is a separate power input. No hidden rail joins are implied. Eight explicit NC contacts across the aCCURATE and TC956 drawings retain their numbers and use the no-connect type. Unnamed pads stay distinct from NC.

Use the matched ACCURATE3_1 symbol and footprint from CERN `41959205`. They agree on all 114 identifiers. The newer `8c717fcf` pair disagrees on four identifiers, so do not mix the two revisions.

### CERN batteries, fuse holders and capacitors

Back up existing sheets before replacing embedded symbols. Check polarity and run the electrical rules check again. Newly connected pads on one electrode can expose a short between wires that were previously separate.

* The cell and holder contacts are passive. Odd numbers mark positive contacts and even numbers mark negative contacts. The dual holder keeps its separate `HOLE` contact. The [four-cell holder](https://products.memoryprotectiondevices.com/?page_id=773) exposes eight contacts, so the designer chooses the cell connections. Five holder drawings offer an IEC alternative.
* `Fuse Holder 2x3` retains all six numbered pads. The two existing stacks form leads A (1–3) and B (4–6). TIARA leaves the leads separate. Check a prospective footprint against these groups because CERN’s catalogue does not assign a package to this drawing.
* The five-pin capacitor shares pads 2–5. The [AVX W2L](https://www.kyocera-avx.com/docs/techinfo/CeramicCapacitors/decoupling-principle-and-low-inductance-mlcc.pdf#page=5), [Murata LLA](https://media.digikey.com/pdf/Data%20Sheets/Murata%20PDFs/CeramicChipMonolithicpdf.pdf#page=45) and [TDK CLL](https://media.digikey.com/pdf/Data%20Sheets/TDK%20PDFs/CLL%20Series_Commercial_Rev2014.pdf#page=3) families use alternating terminals. TIARA groups odd pads on one electrode and even pads on the other using `TIARA_Bonds`. The A and B marks on the alternative drawings identify electrodes without assigning polarity. The four capacitors in the DIL8 network remain independent.
* [Murata LXRW19V600-055](https://www.murata.com/products/productdata/8807789101086/M19X-LXRW-055.pdf?1633442419000=#page=3) has four usable terminals and a hidden, unconnected fifth pad. The LCL filters have three separate passive terminals. The remaining capacitor alternatives cover two adjustable parts and the pinless polarized graphic.

All 41 standard unit drawings in this review retain their original KiCad appearance. The 11 alternatives keep the same external wire positions. The catalogue pin counts and SCHURTER centre holes are separate package questions documented in the metadata report.

### CERN mounting hardware and contact pads

The [TC2050-IDC](https://www.tag-connect.com/product/tc2050-idc-tag-connect-2050-idc) alternate has ten contacts. The first six retain their original connection points. Pads 7 and 9 continue the left column, with 8 and 10 on the right. On existing drafts check wires near the two added rows before replacing the embedded symbol. Both [TC2030-MCP](https://www.tag-connect.com/product/tc2030-mcp-6-pin-cable-with-rj12-modular-plug-for-microchip-icd) drawings keep six contacts.

The four units of the 4×11 screening box have 44 contacts in total. The heat sink and single SMD pad explicitly labelled for exclusion now stay out of the bill of materials. The single bonding pad still uses both `1` and `L`.

The two OHL notices follow [CERN’s updated wording and exclusions](https://gitlab.com/ohwr/cern-kicad-libs/-/blob/8c717fcfea2830385060778c606b5f5e9fb3099b/SchLib/Pads.kicad_sym). The templates use individual text lines so their fields remain readable in KiCad SVGs and in TIARA. TIARA expands symbol properties once at import, after applying inherited overrides. Names match without regard to case. Unknown references such as `${YEAR}` and ambiguous matches stay literal. Check the project URL and date before using the notices.

### Mechanical contacts, auxiliary items and graphics

The three KiCad libraries contain 70 symbols. Six mechanical parts expose nine wiring points. `Housing_Pad`, `MountingHole_Pad` and `MountingHole_Pad_MP` use passive contacts, like the three heatsink variants. Pad numbers remain unchanged, including `MP`. Wiring a contact leaves the choice of net to the designer. TIARA makes no automatic earth connection or internal link between mounting pads.

The other 64 drawings have no electrical pins. This includes the auxiliary battery and fuse, the protective earth **graphic** and the warning marks. Use an electrical symbol when a circuit needs terminals. Both sizes of the hot-surface warning stay out of the bill of materials. KiCad exported identical artwork for all 70 entries before and after the metadata edits, apart from the export time. No separate IEC drawing was added for these items.

### Simulation symbols

TIARA made the four assignments explicit on `ESOURCE` and `GSOURCE`. KiCad 10.0.9 exports the same output and control terminals with or without these entries.

TIARA added `4=<S>` to `Sim.Pins` for `NPN_Substrate` and `PNP_Substrate` in [Simulation_SPICE](kicad/Simulation_SPICE.kicad_sym). KiCad 10.0.9 already exports all four pads in the same order. The explicit mapping lets TIARA verify every pad. Re-place existing copies to pick up the assignment.

### Operational amplifiers

#### Transconductance amplifiers and programmable bias

- **CA3080 and CA3080A** use input 5 for amplifier bias current. The [Intersil sheet archived by OEMstron](https://media.oemstron.com/oemstron/datasheetfiles/ca3080e.pdf#page=1) distinguishes the two grades’ transconductance spread.
- **AS13704** has four independent pairs of bias inputs. IABC controls transconductance and I_D biases the linearizing diodes. The [ALFA pin table archived by Cabintech](https://cabintechglobal.com/pdf/ALFA_RPAR_AS13704.pdf#page=1) assigns pins 6 and 19 to V− and V+ and leaves 7 and 18 unused.
- **LM13600 and LM13700** keep the amplifier outputs on 5 and 12 separate from the buffer inputs on 7 and 10. Compare the [National Semiconductor diagram archived by VAKits](https://vakits.com/sites/default/files/LM13600_0.pdf#page=1) and the [TI pin table](https://www.ti.com/lit/ds/symlink/lm13700.pdf#page=3). The packages share pad numbers but differ in how the buffers are biased.
- **LM4250** sets operating current with a resistor between 8 and V−. Pins 1 and 5 are offset adjustments. See the [National Semiconductor diagrams archived by Stanford](https://web.stanford.edu/class/archive/engr/engr40m.1178/labs/lm4250.pdf#page=2).

#### LT and LTC amplifiers

- **LT6230xS6** runs with [ENABLE low](https://www.analog.com/media/en/technical-documentation/data-sheets/623012fc.pdf#page=18). **LTC1152** shuts down with [pin 1 low](https://www.analog.com/media/en/technical-documentation/data-sheets/lt1152.pdf#page=7). Its compensation capacitor goes between 5 and 6. Pin 8 is the charge pump output.
- **LTC6081xDD** uses the [DD-10 land pattern](https://www.analog.com/media/en/technical-documentation/data-sheets/60812fd.pdf#page=15) with a 1.65 × 2.38 mm exposed pad on V−. The previous default specified 1.55 × 2.48 mm. Review the land and paste geometry when updating existing boards.
- **LTC6228xS8** connects FB on 1 to OUT on 6. Their shared output becomes high impedance in shutdown. The [LTC6228 and LTC6229 controls](https://www.analog.com/media/en/technical-documentation/data-sheets/LTC6228-6229.pdf#page=16) also select bias cancellation near V+. **LTC6269xDD** shares the dual pin map. Its [shutdown threshold](https://www.analog.com/media/en/technical-documentation/data-sheets/62689f.pdf#page=11) is referenced to V−.
- **LTC6362** uses [OUT+ on 4 and OUT− on 5](https://www.analog.com/media/en/technical-documentation/data-sheets/6362fa.pdf#page=9). The MS8 variant is MSOP-8. Only the DFN variant has exposed pad 9 on V−.

#### Optical amplifiers and logarithmic converters

- **AD8015** uses pin 6 for OUT− and pin 7 for OUT+. Fit a [bypass capacitor](https://www.analog.com/media/en/technical-documentation/data-sheets/AD8015.pdf#page=3) on pin 4. The photodiode connects to pin 2.
- **AD8021AR and AD8021ARM** share a [pin map](https://www.analog.com/media/en/technical-documentation/data-sheets/AD8021.pdf#page=8). Pin 8 disables the output when low relative to pin 1. Leaving both open enables the amplifier. Connect the compensation capacitor from pin 5 to V−.
- **ADL5303ACP** powers down when [pin 16 is high](https://www.analog.com/media/en/technical-documentation/data-sheets/adl5303.pdf#page=11). Wire exposed pad 17 to the [VSUM guard on 2 and 4](https://www.analog.com/media/en/technical-documentation/data-sheets/adl5303.pdf#page=18) on the board. TIARA keeps that connection explicit. Pin 1 may float, though the manufacturer recommends grounding it.
- **HMC799LP3E** uses [RFIN on 3 and RFOUT on 10](https://www.analog.com/media/en/technical-documentation/data-sheets/hmc799.pdf#page=6). Keep the overload filter on 2 and the reference filter on 4 separate. Ground the paddle. The [package drawing](https://www.analog.com/media/en/technical-documentation/data-sheets/hmc799.pdf#page=5) gives a nominal 1.65 mm square paddle. Check the footprint’s 1.75 mm copper land against assembly requirements.

#### Guard buffers and shutdown controls

- **ADA4530-1** drives both guard pins through [one buffer](https://www.analog.com/media/en/technical-documentation/data-sheets/ADA4530-1.pdf#page=28). Pins 2 and 7 share a net and remain individually accessible. Pin 3 can float or connect to V−.
- **ADA4622-4xCP** requires the exposed pad on V+. The [16-lead LFCSP pin table](https://www.analog.com/media/en/technical-documentation/data-sheets/ada4622-1-ada4622-2-ada4622-4.pdf#page=13) identifies 13 and 16 as internally unconnected. Both retain KiCad’s free pin type. They accept copper without adding schematic wires.
- **ADA4691** uses [active-low shutdown inputs](https://www.analog.com/media/en/technical-documentation/data-sheets/ADA4691-2_4691-4_4692-2_4692-4.pdf#page=7). B2 controls both WLCSP channels. LFCSP-10 pads 4 and 5 control A and B independently. LFCSP-16 pads 6 and 7 control pairs A/B and C/D respectively. Connect the quad's exposed pad to V−.

#### Analog Devices feedback and thermal pads

- **ADA4817** has a separate feedback connection for each amplifier. The [single](https://www.analog.com/media/en/technical-documentation/data-sheets/ADA4817-1_4817-2.pdf#page=8) uses pins 7 and 2 in LFCSP or 6 and 1 in SOIC. The [dual](https://www.analog.com/media/en/technical-documentation/data-sheets/ADA4817-1_4817-2.pdf#page=9) uses 13 and 16 for A and 5 and 8 for B. TIARA joins each pair internally. Drive unused PD inputs high.
- **Select the RD-8-4 footprint manually** for ADA4817-1ARD and ADA4898-1YRDZ. The [package drawing](https://www.analog.com/media/en/package-pcb-resources/package/pkg_pdf/soic_edrd/rd-8-4.pdf) gives a nominal 2.29 mm square exposed pad. The previous default uses a 2.29 × 3.00 mm copper land. Confirm land and paste geometry with your assembly process. On the [ADA4898-1](https://www.analog.com/media/en/technical-documentation/data-sheets/ada4898-1_4898-2.pdf#page=7), leave pins 1 and 5 open.
- **ADA4870ARRZ** uses the [20-lead RR-20-1 pinout](https://www.analog.com/media/jp/technical-documentation/data-sheets/ada4870_jp.pdf#page=7). Use 8 for the feedback resistor and 14–17 for the load. Earlier symbols combined those contacts. Review existing circuits before replacing the part. TIARA keeps both leads on [one internal output](https://www.analog.com/media/jp/technical-documentation/data-sheets/ada4870_jp.pdf#page=1) and includes all five pads even when only FB is wired. The [48-lead package](https://www.analog.com/media/en/technical-documentation/data-sheets/ADA4870.pdf#page=7) has a different pin map.
- **ADA4807-2ACP** uses the [10-lead LFCSP](https://www.analog.com/media/en/technical-documentation/data-sheets/ADA4807-1_4807-2_4807-4.pdf#page=11) with separate disable inputs on 5 and 6. The exposed pad may float. The [ADA4841-1YRJ](https://www.analog.com/media/en/technical-documentation/data-sheets/ADA4841-1_4841-2.pdf#page=1) has one power-down input on 5 of its six-pin SOT-23.

#### Texas Instruments amplifiers with control and thermal pads

The 16 imported symbols and the new TLV9064SxRTE offer Standard and IEC 60617 views. The [desktop tests](../apps/tiara-desktop/src-tauri/src/desktop/parts/tests/amplifier/texas.rs) exercise 36 units in each style. Both views keep the same wire endpoints and package connections.

- **Check the S suffix before replacing a TLV9064xRTE.** The [plain RTE](https://www.ti.com/lit/ds/symlink/tlv9064.pdf#page=8) leaves pins 6 and 7 unconnected. Earlier drawings exposed shutdown controls there. Use [TLV9064SxRTE](https://www.ti.com/lit/ds/symlink/tlv9064.pdf#page=9) for shutdown of channels 1–2 and 3–4. Drive both inputs to valid logic levels relative to V−. The [shutdown section](https://www.ti.com/lit/ds/symlink/tlv9064.pdf#page=23) confirms paired control and high-impedance outputs when disabled. Saved circuits retain their embedded symbols.
- **OPA2695xRGT** now includes thermal pad 17 and aligns the hidden positive rail pin 11 with pin 10. [TI's layout](https://www.ti.com/lit/ds/symlink/opa2695.pdf#page=44) requires soldering the pad. The symbol leaves its net explicit because the drawing gives no electrical assignment.
- **OPA569DWP** exposes one PAD terminal for 1, 10, 11, 20 and 21. Connect it to the most negative supply per [TI's assembly instructions](https://www.ti.com/lit/ds/symlink/opa569.pdf#page=18). Pads 2 and 9 are separate current-sharing connections. Use pad 3 to set the current limit.
- **OPA855, OPA858 and OPA859** keep FB (1) and OUT (6) at separate wiring points on one internal output. See the [OPA855](https://www.ti.com/lit/ds/symlink/opa855.pdf#page=17), [OPA858](https://www.ti.com/lit/ds/symlink/opa858.pdf#page=17) and [OPA859](https://www.ti.com/lit/ds/symlink/opa859.pdf#page=17) feedback diagrams. Pad 2 stays open. For **OPA818xDRG**, pins 2 and 7 remain separate nets. TI specifies a [0.8–1.7 Ω internal feedback trace](https://www.ti.com/lit/ds/symlink/opa818.pdf#page=5) with the device off. The symbol does not insert a resistor into a simulation model.
- **OPA818xDRG** retains active-low power down. [TI's thresholds](https://www.ti.com/lit/ds/symlink/opa818.pdf#page=6) and [enable circuit](https://www.ti.com/lit/ds/symlink/opa818.pdf#page=24) contradict the polarity text in the pin table. Keep its thermal pad separate. On the related [DSG packages](https://www.ti.com/lit/ds/symlink/opa858.pdf#page=3), pad 9 shares V−.

#### Earlier amplifier reviews

On 2026-12-23 TIARA modified `cern/SchLib/Operational Amplifiers.kicad_sym` and `kicad/Amplifier_Operational.kicad_sym`. The first two reviews covered 53 CERN designs, 30 KiCad base designs and 183 KiCad derivatives. The upstream drawing is the default. TIARA added a rectangular alternative with a vector gain qualifier based on [IEC 60617 S01782](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=1504). No IEC artwork is included.

In TIARA, select the unit in **Parts library**, then choose **Body style** before placing it. The KiCad 10 library names the second style **IEC 60617**. The CERN library keeps its older two-style format, so TIARA calls the second style **Alternate**. CERN designs marked `[alt]` remain separate parts with their own pin assignments.

The next batch added alternatives for 12 CERN designs, 51 KiCad base designs and 75 KiCad derivatives. In total 404 symbols offer both drawings. Pin numbers, polarity, connection coordinates, unit membership and field values are unchanged. Some shared field positions moved to clear both drawings. The alternate style adjusts auxiliary lead lengths and label sizes for trim, compensation, exposed pads and shutdown inputs. KiCad 10.0.9 exported both styles of 954 affected units. The visible supply, signal and auxiliary leads meet the rectangular outlines, including the separate supply units.

On 2026-12-23 TIARA changed the [AD8655](https://www.analog.com/media/en/technical-documentation/data-sheets/AD8655_8656.pdf#page=1) and [OPA134](https://www.ti.com/lit/ds/symlink/opa134.pdf#page=3) to inherit the OPA1641 drawing and pinout. Both manufacturers identify pads 1, 5 and 8 as no-connects. Earlier library versions exposed two of these pads as offset adjustments from LM741 or OP07. Both styles now show five terminals at the original positions and retain all eight package pads in the library. Existing TSM drafts keep their embedded symbols. Review the wiring on older instances before replacing them. The LM741 and OP07 still expose their trim inputs.

On 2026-12-25 TIARA added an S01782 alternative to MCP601-xP and OPA333xxD. Their 31 descendants include OPA189xD through OPA196xD. Both styles use the five active leads at their original positions. Pads 1, 5 and 8 stay hidden as no-connects. Enabling hidden pins in KiCad overlays their labels on the drawing. The reference and value moved to the right of the outline on both styles. Existing placements may retain their previous field positions.

The alternative represents the op amp function. It also applies to the current-feedback [AD8001AN and AD8001AR](https://www.analog.com/media/en/technical-documentation/data-sheets/ad8001.pdf#page=1) and [LMH6702MA](https://www.ti.com/lit/ds/symlink/lmh6702.pdf#page=3). KiCad 10.0.9 exported 66 drawings. The [desktop regression](../apps/tiara-desktop/src-tauri/src/desktop/parts/tests/amplifier.rs) checks connectivity after saving and reopening both styles.

TIARA also added S01782 alternatives to both input orders of the CERN [TLV271IDBV](https://www.ti.com/lit/ds/symlink/tlv271.pdf) and [TLV2761xDBV](https://www.ti.com/lit/ds/symlink/tlv2761.pdf#page=3). Each original triangle remains the default. The plus sign follows pad 3 in each layout. The five pads are shared by both drawings. The TLV2761 description now identifies the 500 kHz part with a five-pin DBV package. The shutdown pin belongs to the six-pin TLV2760.

Check any existing OP37 wiring labelled DIS before refreshing the symbol.
The [OP37EP pin diagram](https://www.analog.com/media/en/technical-documentation/data-sheets/op37.pdf#page=1)
shows two offset trims on pins 1 and 8. The amplifier has no shutdown input.
Both layouts now label those pins OFFSET. The `[alt]` layout gains the
missing pin 1. Pin 5 has no internal connection and stays omitted, as in
the CERN Type3 symbol. The minimum stable closed-loop gain is five.

The [TLV2760 DBV pinout](https://www.ti.com/lit/ds/symlink/tlv2760.pdf#page=3)
has an active-low shutdown input on pin 5. The six-pin part has a
500 kHz bandwidth and draws 20 µA typically. The previous description
gave 3 MHz and 500 µA.

All four entries retain the triangle as the default. The optional IEC
drawing shares its pins with the triangle. Existing wire endpoints stay
in place when switching styles.

On the [OPA836 DBV](https://www.ti.com/lit/ds/symlink/opa836.pdf#page=7),
pad 5 is active-low PD. Drive it high for normal operation or low for
standby. The previous pin name SHDN disagreed with the label on the
triangle. Both input orders now use PD throughout.

The [MAX4238 and MAX4239](https://www.analog.com/media/en/technical-documentation/data-sheets/MAX4238-MAX4239.pdf#page=8)
share a pinout within each package. On the AUT six-lead SOT-23, pad 5
is active-low SHDN. On the ASA SO-8, SHDN moves to pad 1 and pads 5 and 8
have no internal connection. The MAX4238 is unity-gain stable with a
1 MHz gain-bandwidth product. The decompensated MAX4239 is stable at a
gain of 10 and has a 6.5 MHz gain-bandwidth product.

All ten entries keep the original triangle as the default. The optional
IEC view shares the same contacts, including the control lead.

The [LT1806CS8](https://www.analog.com/media/en/technical-documentation/data-sheets/18067fc.pdf#page=2) now names its
supply pins V+ and V− in the electrical data as well as on the drawing.
The earlier GND label on pad 4 could be misleading on a split supply.
The [LTC6268IS8](https://www.analog.com/media/en/technical-documentation/data-sheets/62689f.pdf#page=2)
uses V− on pad 5 and shutdown on pad 8. Its positive supply now uses
V+ consistently. The [LT6200 family](https://www.analog.com/media/en/technical-documentation/data-sheets/62001ff.pdf#page=1)
description no longer assigns one bandwidth to every gain variant.

Both input layouts of these three devices and the LTC6226, LTC6255,
MAX4475 and ADA4841-1 retain the original triangle. The IEC drawing
uses the same six electrical contacts. The control bar denotes active-low
shutdown or power down.

On 2026-12-25 TIARA added S01782 alternatives for both input orders of four CERN amplifiers with exposed pads. The default drawings, pad numbers and coordinates are preserved. The reference and value moved right for clearance.

| Part | Thermal connection in both drawings |
| --- | --- |
| [THS4631DGN](https://www.ti.com/lit/ds/symlink/ths4631.pdf#page=3) | Pad 9 is electrically isolated. TIARA changed it from a power input to a passive pad so it can connect to a heat-spreading plane. |
| [OPA659IDRB](https://www.ti.com/lit/ds/symlink/opa659.pdf#page=22) | Wire pad 9 to the most negative supply on the board. It remains a separate power input. |
| [OPA544](https://www.ti.com/lit/ds/symlink/opa544.pdf#page=1) | The tab is internally connected to V−. CERN numbers it 6. TIARA records the connection to pad 3 with `TIARA_Bonds` and shows it with a dashed line. |
| Operational Amplifier Type1 + Exposed Pad | The generic pad remains separate. Check the actual package before wiring. |

On 2026-12-25 TIARA added S01782 alternatives for eight CERN amplifier entries with control, feedback or trim terminals. All terminals keep their original numbers and positions. The shared fields moved right. On the original OPA858 and OPA859 triangles, TIARA adjusted the feedback, power-down and pad text to clear the pins.

| Device | Pin evidence and changes |
| --- | --- |
| [ADA4897-1](https://www.analog.com/media/en/technical-documentation/data-sheets/ada4896-2_4897-1_4897-2.pdf#page=9) | These entries use the six-lead SOT-23 pinout. The active-low bar covers the entire DIS label on pad 5. |
| [LT1012S8](https://www.analog.com/media/en/technical-documentation/data-sheets/LT1012.pdf#page=2) | Pads 1 and 8 both trim the offset. Pad 5 controls overcompensation and uses the drawing's OVC label. |
| [OPA858](https://www.ti.com/lit/ds/symlink/opa858.pdf#page=17) and [OPA859](https://www.ti.com/lit/ds/symlink/opa859.pdf#page=17) | Table 5-1 identifies FB as an input on pad 1 and PD as active low on pad 8. Section 8.3.2 ties FB to OUT internally. Keep pad 2 floating and wire pad 9 to VS− externally. The OPA859 description follows the CMOS input classification in the [device comparison](https://www.ti.com/lit/ds/symlink/opa859.pdf#page=2). |

### Instrumentation, isolation, power and RF amplifiers

On 2026-12-25 TIARA added a rectangular alternative to fourteen CERN entries. Switching body style within one entry leaves every terminal in place. Selecting a different library entry such as `[alt]` can reverse the order of the inputs or outputs. Check pin numbers when replacing an embedded symbol, especially on AD8230_2, AMC1311 and PA97.

| Family | Electrical interpretation and evidence |
| --- | --- |
| [AD8230](https://www.analog.com/media/en/technical-documentation/data-sheets/ad8230.pdf#page=1) | Five entries follow the SOIC-8 package. Both AD8230_2 drawings previously reused pad 1. Check both supply rails and the inverting input when replacing them. The correct order is −Vs 1, +Vs 2, VREF1 3, +IN 4, −IN 5, VREF2 6, RG 7 and OUT 8. TIARA treats the [gain feedback node](https://www.analog.com/media/en/technical-documentation/data-sheets/ad8230.pdf#page=11) and both references as inputs. The [layout guidance](https://www.analog.com/media/en/technical-documentation/data-sheets/ad8230.pdf#page=14) calls for an external star connection of the references. No internal bond is implied. |
| [AMC1311](https://www.ti.com/lit/ds/symlink/amc1311.pdf#page=5) | Pad 2 takes a single-ended voltage. Pad 3 controls shutdown. The previous alternate layout treated 3 as a second analog input. Each layout keeps its output order, with OUTN on 6 and OUTP on 7. A dashed barrier separates VDD1/GND1 from VDD2/GND2. |
| [ISL28617](https://www.renesas.com/en/document/dst/isl28617-datasheet#page=2) | VCMO (17) sets the output common mode. Pin 1 remains visible as NC. Pins 2, 3 and 22 are reserved for internal use and have no schematic endpoints. Wire each sense lead separately to its resistor terminal. The VCC/VEE and VCO/VEO supplies remain distinct, as do GND and VEO. The empty ISL28617_a [alt] entry now reverses the order of the two left-hand input groups relative to ISL28617_a, keeping each sense lead with its resistor terminal. |
| [PA97](https://www.apexanalog.com/resources/products/pa97u.pdf#page=3) | Both APEX_PA97PC_H and APEX_PA97PC_V have leads 1, 2, 4, 6, 8, 10 and 12. Pad 8 is OUT. Recheck any prior [alt] wiring to ILIM or pad 7. The compensation capacitor connects between 4 and 6. |
| [PMA2-63LN+](https://www.minicircuits.com/pdfs/PMA2-63LN%2B.pdf#page=3) | Iadj on 1 controls the bias. Keep the combined RF output and DC feed on 6. The test board grounds unused pads 2, 5, 7 and 8. TIARA makes them passive so they can be grounded without a false power requirement. Connect pad 4 and the exposed paddle to ground externally. |
| [AMF-4D-00500800-18-13P-HS](https://www.nardamiteq.com/docs/MITEQ_Amplifier-AMF_c23.pdf#page=28) | The manufacturer lists the base model at 0.5–8 GHz, consistent with the CERN catalogue for the heat-sink version. The [CERN footprint](https://gitlab.com/ohwr/cern-kicad-libs/-/blob/0bcf489667d72265334feedf9aa901860fdad101/PcbLib/ICs%20And%20Semiconductors%20THD.pretty/AMF-4D-00500800-18-13P-HS.kicad_mod) has four mounting contacts. Both drawings expose only those four passive CASE pads. The off-board connectors illustrated in the default drawing have no PCB pad numbers. |

### High-speed comparators and amplifiers

On 2026-12-25 TIARA added rectangular alternatives to ten CERN entries. In both styles each pad connects at the same point. The VCA824 auxiliary leads change length to meet the rectangular outline. X denotes the noninverting input and Y the inverting input on the comparators. Each output carries its own comparison, including in the reversed layouts.

**Check existing VCA824ID [alt] placements before replacement.** The previous drawing used the ten-pad VCA824IDGS map. Saved TSMs retain the old embedded drawing. Verify the footprint and rewire by function when replacing it with the corrected SOIC-14 symbol.

| Device | Pin checks and evidence |
| --- | --- |
| [LMH7322](https://www.ti.com/lit/ds/symlink/lmh7322.pdf#page=14) | LE (2, 17) and inverted LE (3, 16) form differential latch inputs. Q uses 23 and 20, its complement 24 and 19. Keep VCCI and VCCO distinct. The [exposed pad](https://www.ti.com/lit/ds/symlink/lmh7322.pdf#page=16) connects to both VEE rails internally. Follow TI's layout instructions and wire all three externally. The [hysteresis references](https://www.ti.com/lit/ds/symlink/lmh7322.pdf#page=23) are passive taps on VEE. Connect the programming resistor between RHYS and RHREF or leave the pair open. Each unit retains its own connections to pad 25, with 4 and 9 on A or 15 and 10 on B. |
| [LTC6754](https://www.analog.com/media/en/technical-documentation/data-sheets/6754f.pdf#page=2) | The UD package diagram and the [DC2767A schematic](https://www.analog.com/media/en/technical-documentation/eval-board-schematic/710-DC2767A_REV03_PCA_SCHEMATIC.pdf#page=1) put IN− on 6. The [pin description](https://www.analog.com/media/en/technical-documentation/data-sheets/6754f.pdf#page=10) says 5. Both UD layouts retain 6 and restore NC pads 5 and 11. Solder pad 13 to VEE. Shutdown (7) and latch enable (8) are active low. The bar on 8 covers LE only. Q and its complement use 12 and 10 on UD, 1 and 6 on SC6. |
| [VCA824](https://www.ti.com/lit/ds/symlink/vca824.pdf#page=3) | Both SOIC layouts expose +Vs on 1 and 14, −Vs on 7 and 8, REF on 9, Vout on 10, GND on 11, FB on 12 and NC on 13. The ten-pad part uses an [internal reference](https://www.ti.com/lit/ds/symlink/vca824.pdf#page=28). Both packages use gain-setting inputs. The VGA marking indicates variable gain. |
| [THS3217](https://www.ti.com/lit/ds/symlink/ths3217.pdf#page=3) | Restored the missing names −IN (3), −VCC2 (5), −VCC1 (8) and VIN− (12). VMID_IN (1) is a signal input. PATHSEL (4) selects the internal differential converter when low and VIN+ when high. A high DISABLE (10) turns off the output stage only. Ground pad 17 externally. The [protection diodes](https://www.ti.com/lit/ds/symlink/ths3217.pdf#page=29) between supply domains do not short them together. |

### Generic amplifiers, the Type2 comparator and OPA121

On 2026-12-25 TIARA added rectangular drawings to 19 CERN entries and the KiCad OPA121KU, KM and KP. Both styles use the same terminals and connection coordinates. The generic drawings describe a pin pattern. Check the specific package before assigning a device, especially for pins a generic symbol omits.

| Entry | Interpretation and evidence |
| --- | --- |
| Type1 | Pad 7 is V+. Hidden pads 1 and 8 retain their original no-connect roles in the primary layout. The template omits 5. The existing `[alt]` shows the same five active terminals. |
| Type1 + Disable and Type11 | Low disables the amplifier. The control is an input on pad 8 or 5 respectively. [AD8027](https://www.analog.com/media/en/technical-documentation/data-sheets/AD8027_8028.pdf#page=24) also uses that pin to select the crossover point. Check the [AD8029 control table](https://www.analog.com/media/en/technical-documentation/data-sheets/AD8029_8030_8040.pdf#page=18) for its own thresholds. |
| Type1 + Enable | The [MAX4213](https://www.analog.com/media/en/technical-documentation/data-sheets/MAX4212-MAX4220.pdf#page=9) and [MAX4215](https://www.analog.com/media/en/technical-documentation/data-sheets/max4214-max4222.pdf#page=8) call pin 8 EN. Driving EN low disables the part. Both drawings now agree with the pin name. |
| Type2 | The [LM311](https://www.ti.com/lit/ds/symlink/lm311.pdf#page=3) and [LT1011](https://www.analog.com/media/en/technical-documentation/data-sheets/lt1011.pdf#page=11) expose both ends of the output transistor. Pad 7 is the collector and 1 is the emitter. The rectangular drawing uses UCOMP and the L and H open-output marks (12-09-05 and 12-09-04). The comparison applies to the collector with a pull-up. The emitter sense is reversed. Pad 1 is independent of the negative supply on 4. Check any ground connection when updating an old instance. BAL and BAL/STB are balance and balance/strobe. |
| Type3, Type4 and Type6 | Trim pairs are 1/8, 1/5 and 1/5 respectively. Type6 also exposes the case on pad 8. See the [AD549 connection drawing](https://www.analog.com/media/en/technical-documentation/data-sheets/AD549.pdf#page=1). |
| Type5 with or without EP | NC on 1, 5 and 8 is checked when wired. The exposed pad variant retains independent passive pad 9. See [THS3001](https://www.ti.com/lit/ds/symlink/ths3001.pdf#page=3) and [THS3091](https://www.ti.com/lit/ds/symlink/ths3091.pdf#page=4). Use the actual package instructions for the pad connection. |
| OPA121KU, KP and KM | Use the dedicated KiCad entry for each package. The [Burr-Brown connection diagrams](https://radio-hobby.org/uploads/datasheet/35/opa1/opa121.pdf#page=3) show passive offset trim terminals 1 and 5 and substrate 8. The metal TO-99 package also ties the case to 8. All three expose those pins in both styles. |

**Catalogue warning.** The upstream CERN database assigns OPA121KU to Type5. Wiring the three NC pins according to that template would lose trim and substrate connections. The dedicated KiCad drawings model them. TIARA omits the CERN database plugin. Additional catalogue corrections are tracked separately in TIARA-s10v.212.4.

### Voltage comparators and dual amplifiers

On 2026-12-25 TIARA added rectangular alternatives for nine CERN entries across 17 units. The comparator drawings use the voltage comparator examples in DIN EN 60617-13 (13-15-01 and 13-15-02). X is the noninverting input and Y is the inverting input. The output condition follows the pin when its position changes. The TLV9002S uses the S01782 op amp symbol. Both drawing styles share the same pins.

**Check wiring before replacing an existing LM139, LMV761MF or TLV9002SIRUG `[alt]` instance.** The previous layouts had incompatible package maps. Saved circuits keep their embedded symbols. Place the replacement separately and check the supplies and every channel against the package drawing.

| CERN part | Package and wiring checks |
| --- | --- |
| [LM139](https://www.ti.com/lit/ds/symlink/lm139.pdf#page=4) | CERN uses LM139AD in SOIC-14. Both layouts have four comparators sharing VCC 3 and GND 12. The input pairs (+, −) 7/6, 5/4, 9/8 and 11/10 drive 1, 2, 14 and 13 respectively. The [open-collector outputs](https://www.ti.com/lit/ds/symlink/lm139.pdf#page=19) use the underlined diamond and require an external pull-up for a logic high. |
| [LMH7220](https://www.ti.com/lit/ds/symlink/lmh7220.pdf#page=2) | The LVDS outputs swap positions in the second layout. Pad 4 remains Q and pad 3 remains its complement. Both pad maps and the original inversion bubbles are correct. |
| [LMV761MF](https://www.ti.com/lit/ds/symlink/lmv761.pdf#page=3) | On SOT-23-6, input 1 is positive and 3 is negative. Active-low shutdown 5 is an input. The positive supply is 6. The prior five-pin alternate incorrectly used 5 for the supply. |
| [TLV3501AIDBV](https://www.ti.com/lit/ds/symlink/tlv3501.pdf#page=3) | The six-pin device is a 4.5 ns comparator with active-high shutdown on 6. Its default drawing keeps the internal triangle. The IEC drawing uses the same enclosure and external lead positions. |
| [TLV9002SIRUG](https://www.ti.com/lit/ds/symlink/tlv9002.pdf#page=9) | The 1 MHz dual op amp uses the X2QFN-10 column in table 6-4. Shared supplies are 7 and 1. Active-low shutdown pads 2 and 3 control channels 1 and 2, with outputs 8 and 6. The previous alternate described one six-pin channel. |

### Amplifier packages with shutdown, feedback or flag pins

On 2026-12-25 TIARA added rectangular alternatives to the two CERN layouts of each package below. The LT1210 uses the general amplifier symbol (13-08-01) without an infinite-gain qualifier. The others use S01782. Switching drawing style leaves all terminals in place.

**Check existing schematics before replacing a symbol.** The previous `[alt]` layouts of LMH6629SDE, LT1210CR, LT1210CT7, LTC2057IS8, LTC2057xS10 and OPA453 had incompatible pin assignments. Each repaired layout follows its own package and reverses the vertical order of the inputs relative to the primary layout. Saved instances keep their embedded symbols. TIARA cannot infer the intended connections from the old pin numbers.

| Device | Package evidence and connections |
| --- | --- |
| [LMH6629SDE](https://www.ti.com/lit/ds/symlink/lmh6629.pdf#page=19) | The WSON pin table and figures 48–49 show two independent paths. Bidirectional feedback pad 2 connects to OUT 7. The exposed pad 9 connects to V− 5. TIARA records both groups in `TIARA_Bonds`. Pad 1 is active-low PD and pad 6 is COMP. |
| [LT1210CR and LT1210CT7](https://www.analog.com/media/en/technical-documentation/data-sheets/lt1210.pdf?isDownload=true#page=2) | These 1.1 A, 35 MHz current-feedback amplifiers have SHDN on 3, compensation on 5 and OUT on 7. The tab connects to V+ on 4. CERN numbers the DDPAK tab 8, so the CR has a bond between 4 and 8. The TO-220-7 footprint has only seven pads. |
| [LTC2057IS8 and LTC2057xS10](https://www.analog.com/media/en/technical-documentation/data-sheets/2057f.pdf?isDownload=true#page=16) | On the SO-8 zero-drift amplifier, active-low SD is 1, SDCOM is 8 and NC is 5. On the MSOP-10 these are 10, 9 and 7 respectively. The primary MSOP-10 layout gains pad 7. The `[alt]` layout corrects pad 7 from V+ to NC. Both hide it. Pads 1 and 4 are guards. |
| [MAX44260AXT](https://www.analog.com/media/en/technical-documentation/data-sheets/MAX44259-MAX44263.pdf#page=9) | The SC70-6 contains a 15 MHz rail-to-rail input/output op amp. Pad 5 controls active-low shutdown. The drawing uses VDD and VSS. |
| [OPA453](https://www.ti.com/lit/ds/symlink/opa453.pdf#page=1) | On the 80 V, 50 mA TO-220-7 device, pad 3 is NC and pad 7 is the thermal shutdown flag output. The tab connects to V− and has no separate CERN footprint pad. |

### Matched RF amplifiers

On 2026-12-25 TIARA corrected four CERN entries. In the [upstream SchLib](https://gitlab.com/ohwr/cern-kicad-libs/-/blob/0bcf489667d72265334feedf9aa901860fdad101/SchLib/Operational%20Amplifiers.kicad_sym), both RF `[alt]` bodies and pin lists match MAX912 [alt] after substituting the name. The primary layouts retain the two separate channels and a third unit for the remaining pads. Both `[alt]` entries now show the complete package in one unit. Each layout offers a rectangular alternative with the general amplifier qualifier (IEC 60617 form 13-08-01). There is no infinite-gain mark on these RF stages.

**Check existing designs before replacing these symbols.** Saved TSM placements keep their embedded pin mapping. Replacing a comparator drawing or renumbering a ground can change the circuit. Place the new part separately and check the nets against the manufacturer's package diagram. The RF outputs also take DC bias.

| Package | Wiring and evidence |
| --- | --- |
| [MERA-7456](https://www.minicircuits.com/pdfs/MERA-7456.pdf#page=1) | RF paths 1 to 8 and 4 to 5. Ground 2, 3, 6, 7 and the exposed paddle. The [CERN DL1020 footprint](https://gitlab.com/ohwr/cern-kicad-libs/-/blob/0bcf489667d72265334feedf9aa901860fdad101/PcbLib/ICs%20And%20Semiconductors%20SMD.pretty/MINI-CIRCUITS_DL1020.kicad_mod) numbers the paddle 9. TIARA replaced the erroneous 24 with 7 and added 9. |
| [MPGA-152+](https://www.minicircuits.com/pdfs/MPGA-152%2B.pdf#page=2) | CERN uses MPGA-152. The published + package pinout matches the two RF paths 1 to 18 and 6 to 13 and the [CERN QFN footprint](https://gitlab.com/ohwr/cern-kicad-libs/-/blob/0bcf489667d72265334feedf9aa901860fdad101/PcbLib/ICs%20And%20Semiconductors%20SMD.pretty/QFN50P400X400X100-25N-S265.kicad_mod). Isolate 9 and 22. Wire the other unused perimeter pads marked GND EXT to ground externally. The exposed ground pad is 25 on both split channels. |

### Multi-unit operational amplifiers

On 2026-12-25 TIARA added alternatives to ten more KiCad op amps. KiCad 10.0.9 exported 48 drawings across 24 units. The [desktop wiring test](../apps/tiara-desktop/src-tauri/src/desktop/parts/tests/amplifier.rs) checks which pads each wire reaches after save and reload.

- The [L272](https://www.st.com/resource/en/datasheet/l272.pdf#page=1) has nine ground pads. The L272D has one. Their channel pinouts differ.
- The [TSV524](https://www.st.com/resource/en/datasheet/tsv521.pdf#page=2) and [LM324Q](https://www.st.com/resource/en/datasheet/lm224a.pdf#page=2) keep pad 17 separate because it can float. The alternative shortens its lead to the supply box.
- The [ADA4099](https://www.analog.com/media/en/technical-documentation/data-sheets/ada4099-1_ada4099-2.pdf#page=11) shutdown inputs remain on their respective channels. The dual device shares the negative supply connection with the exposed pad.
- The [OPA551 and OPA552](https://www.ti.com/lit/ds/symlink/opa551.pdf#page=3) keep the thermal flag at pin 8. The SOIC connects pads 1, 4 and 5 to the negative supply. The DIP uses only pad 4.

### Non-inverting buffers

On 2026-12-23 TIARA added rectangular alternatives to NL17SV16, 741G34, 741T34 and both units of 742G34 in `cern/SchLib/Standard Logic.kicad_sym` based on [IEC 60617 S01575](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=1271). Both styles share the same terminals and retain the original signal endpoints. The triangles remain the defaults. The reference and value moved outside both outlines. Examples of the logic functions are [SN74LVC1G34](https://www.ti.com/lit/ds/symlink/sn74lvc1g34.pdf), [SN74LV1T34](https://www.ti.com/lit/ds/symlink/sn74lv1t34-q1.pdf#page=9) and [74LVC2G34](https://assets.nexperia.com/documents/data-sheet/74LVC2G34.pdf#page=2).

[Onsemi’s NL17SV16 pin table](https://www.onsemi.com/pdf/datasheet/nl17sv16-d.pdf#page=2) identifies pad 1 as NC on the five-pin SOT-553 device. TIARA changed that hidden pad from passive to no-connect. Pads 2 and 4 carry the input and output. Pads 3 and 5 retain their hidden GND and VCC connections. The footprint field remains empty.

### Standard Logic gates

On 2026-12-23 TIARA added rectangular alternatives to another 49 CERN symbols in `cern/SchLib/Standard Logic.kicad_sym`. The library now has 53 symbols with two styles across 131 units. Original outlines remain the defaults. Both styles use the same terminals, including the inversion bubbles. References and values moved clear of the drawings.

| Logic function | IEC 60617 reference | Units added |
| --- | --- | ---: |
| AND and NAND | [S01567](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=1263), [S01579](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=1275) | 24 and 23 |
| OR and NOR | [S01566](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=1262), [S01580](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=1276) | 23 and 21 |
| Two-input XOR and XNOR | [S01574](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=1270), with output negation for XNOR | 11 and 4 |
| Inverter and buffer | [S01576](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=1272), [S01575](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=1271) | 18 and 2 |

The [onsemi NC7WV16 datasheet](https://www.onsemi.com/pdf/datasheet/nc7wv16-d.pdf#page=1) specifies outputs that source and sink current. TIARA changed pins 6 and 4 from `open_collector` to `output` in both styles.

### CERN switches, buffers and peripheral drivers

On 2026-12-25 TIARA reviewed 33 Standard Logic entries and added two device-specific variants. The 35 entries contain 160 independently placeable units. Each has the standard drawing and an IEC alternative. The [desktop tests](../apps/tiara-desktop/src-tauri/src/desktop/parts/tests/logic.rs) check channel membership and polarity for each unit in both styles and compare connections after saving and reopening a circuit.

**Package selection matters.** The [CERN catalogue](https://gitlab.com/ohwr/cern-kicad-libs/-/blob/0bcf489667d72265334feedf9aa901860fdad101/CERN.sqlite) groups different devices under one symbol. TIARA provides the following choices in the standalone library. These additions are outside the 8,377 imported CERN entries.

| Select | Reason |
| --- | --- |
| SN74HCS05D | This [HCS inverter](https://www.ti.com/lit/ds/symlink/sn74hcs05.pdf) has Schmitt inputs and open drains. The generic 7405 has no hysteresis indicator because the [HC](https://www.ti.com/lit/ds/symlink/sn74hc05.pdf) and [LS](https://www.ti.com/lit/ds/symlink/sn74ls05.pdf) parts do not specify that function. |
| SN74LVC07ARGY | This [VQFN version](https://www.ti.com/lit/ds/symlink/sn74lvc07a.pdf#page=4) adds exposed pad 15 on unit A to match the [CERN RGY footprint](https://gitlab.com/ohwr/cern-kicad-libs/-/blob/0bcf489667d72265334feedf9aa901860fdad101/PcbLib/ICs%20And%20Semiconductors%20SMD.pretty/TEXAS_RGY%20%28S-PVQFN-N14%29.kicad_mod). Choose 7407 for the 14-pad footprints. |

A hidden passive pad with no visible terminal prevents placement in TIARA. A hidden power input named EP would instead create an implicit supply. The split layouts 7404BQ, 7414ABQ, 7486ABQ and 74125RGY_a now expose a passive pad 15 on unit A. The combined 74125RGY already exposes it. Review pad 15 when replacing existing placements. [74HC04BQ](https://assets.nexperia.com/documents/data-sheet/74HC_HCT04.pdf#page=3), [74LVC14ABQ](https://assets.nexperia.com/documents/data-sheet/74LVC14A.pdf#page=3) and [74LVC86ABQ](https://assets.nexperia.com/documents/data-sheet/74LVC86A.pdf#page=2) permit an isolated or grounded land. Follow the specific manufacturer’s assembly guidance for the TI RGY packages. TIARA makes no automatic connection to ground.

| Function | Pin and drawing checks |
| --- | --- |
| Schmitt buffers and inverters | [40106](https://assets.nexperia.com/documents/data-sheet/HEF40106B.pdf), [4584](https://www.onsemi.com/download/data-sheet/pdf/mc14584b-d.pdf), [7414](https://www.ti.com/lit/ds/symlink/sn74hc14.pdf) and 7414ABQ invert. [749151 and 749152](https://toshiba.semicon-storage.com/info/74VHC9151FT_datasheet_en_20180618.pdf?did=15612&prodName=74VHC9151FT#page=2) use inputs 1 through 9 and outputs 19 through 11 in descending order. Only 749152 inverts. |
| True and complementary outputs | [4041](https://docs.rs-online.com/6d82/0900766b800b1752.pdf#page=2) takes inputs on 3, 6, 10 and 13. The second output of each unit is complemented. The drawing follows the Philips pin diagram. |
| Level conversion | The [4050](https://assets.nexperia.com/documents/data-sheet/HEF4050B.pdf#page=2) and [HC4050](https://assets.nexperia.com/documents/data-sheet/74HC4050.pdf#page=2) restore hidden no-connect pads 13 and 16. The sixth path takes input 14 to output 15. |
| Bilateral switches | [4016](https://www.ti.com/lit/ds/symlink/cd4016b.pdf#page=1), [4066](https://assets.nexperia.com/documents/data-sheet/74HC_HCT4066.pdf#page=2) and [4066_a](https://www.ti.com/lit/ds/symlink/cd4066b.pdf) have active-high controls on 13, 5, 6 and 12. TIARA models the switch contacts as passive for electrical rules checks. The two sides remain separate nets. |
| Open outputs | [7406](https://www.ti.com/lit/ds/symlink/sn7406.pdf), [LVC06A](https://www.ti.com/lit/ds/symlink/sn74lvc06a.pdf) and [741005](https://www.ti.com/lit/ds/symlink/sn74als1005.pdf) invert. [7407](https://www.ti.com/lit/ds/symlink/sn7407.pdf), [LVC07A](https://assets.nexperia.com/documents/data-sheet/74LVC07A.pdf) and [741035](https://www.ti.com/lit/ds/symlink/sn74als1035.pdf) preserve polarity. Both open collectors and open drains use KiCad’s open_collector type. |
| AND and NAND | [7409](https://www.ti.com/lit/ds/symlink/sn74ls09.pdf#page=1) and [7438](https://www.ti.com/lit/ds/symlink/sn74ls38.pdf#page=1) have open collectors. Inputs A and B on units C and D now follow pads 9 and 10, then 12 and 13. [4093](https://assets.nexperia.com/documents/data-sheet/HEF4093B.pdf) and [74132](https://www.ti.com/lit/ds/symlink/sn74hc132.pdf) use Schmitt inputs with driven NAND outputs. |
| Bus buffers | [74125](https://www.ti.com/lit/ds/symlink/sn74hc125.pdf) and [LVTH125](https://www.ti.com/lit/ds/symlink/sn74lvth125.pdf) enable each channel independently when its control is low. The combined and split drawings share the same four output pads, 3, 6, 8 and 11. |
| Line drivers and XOR | [74128](https://www.ti.com/lit/ds/symlink/sn74128.pdf#page=1) is NOR. [743037](https://www.mouser.com/datasheet/2/302/74F3037_2-40180.pdf#page=2) is NAND with two supply pins and two ground pins. 7486ABQ uses XOR with a plain Y output. The original drawing’s curve now reaches the output lead. |
| Peripheral drivers | [75451 and 75471](https://www.ti.com/lit/ds/symlink/sn75471.pdf#page=1) implement AND, 75452 and 75472 implement NAND, and [75453](https://www.ti.com/lit/ds/symlink/sn75451b.pdf#page=1) implements OR. Pads 3 and 5 are open collectors. |

IEC 60617-12 qualifiers include 12-09-02 for hysteresis, 12-09-05 for sinking open outputs, 12-09-08 for three-state outputs and 12-29-10 for switches. The underlined diamond identifies a sinking output. The downward triangle identifies a three-state output.

### CERN translators, switches and multiple gates

On 2026-12-25 TIARA added IEC alternatives to 24 entries covering 43 units. KiCad 10.0.9 exported 86 drawings. The [desktop regression](../apps/tiara-desktop/src-tauri/src/desktop/parts/tests/logic.rs) checks the selected unit’s pad numbers and preserves wire locations across both styles and a TSM save and reload. The original drawing remains the default.

| CERN symbol | Evidence from the assigned device |
| --- | --- |
| 741T125, 741T34_a | The [LV1T125](https://www.ti.com/lit/ds/symlink/sn74lv1t125.pdf) enables low and floats when disabled. The [AUP1T34](https://www.ti.com/lit/ds/symlink/sn74aup1t34.pdf#page=4) is unidirectional. Pad 2 receives A from the VCCA domain and pad 4 drives B in the VCCB domain. |
| 741T45 | On the [AVC](https://www.ti.com/lit/ds/symlink/sn74avc1t45.pdf#page=4), [LVC](https://www.ti.com/lit/ds/symlink/sn74lvc1t45.pdf#page=2) and [AXCH](https://www.ti.com/lit/ds/symlink/sn74axch1t45.pdf#page=3) parts, DIR on 5 selects A to B when high and B to A when low. VCCA is on 1, VCCB on 6. Only the AXCH variant specifies bus hold. |
| 741T87 | The [AUP1T87](https://www.ti.com/lit/ds/symlink/sn74aup1t87.pdf#page=2) has two Schmitt inputs and an XNOR output. The rectangle shows an equality-to-one test with an output bubble. |
| 742G04, 742G07, 742G17, NL27WZ17 | [LVC2G04](https://www.ti.com/lit/ds/symlink/sn74lvc2g04.pdf) and [HC2G04](https://assets.nexperia.com/documents/data-sheet/74HC_HCT2G04.pdf) invert and source or sink current. [LVC2G07](https://www.ti.com/lit/ds/symlink/sn74lvc2g07.pdf) has open drains. [LVC2G17](https://www.ti.com/lit/ds/symlink/sn74lvc2g17.pdf), [HC2G17](https://assets.nexperia.com/documents/data-sheet/74HC_HCT2G17.pdf), [Nexperia LVC2G17](https://assets.nexperia.com/documents/data-sheet/74LVC2G17.pdf) and [NL27WZ17](https://www.onsemi.com/pdf/datasheet/nl27wz17-d.pdf#page=2) buffer with hysteresis. Pad 1 drives 6 and 3 drives 4. |
| 742G126, 742G241, NL27WZ125 | The first path is 2 to 6, enabled by 1. The second is 5 to 3, enabled by 7. Both enables are high on [126](https://www.ti.com/lit/ds/symlink/sn74lvc2g126.pdf) and low on [125](https://www.onsemi.com/pdf/datasheet/nl27wz125-d.pdf#page=2). On [241](https://www.ti.com/lit/ds/symlink/sn74lvc2g241.pdf), 1 enables low and 7 enables high. |
| 742G157 | With strobe 7 low, selector 6 chooses A on 1 when low or B on 2 when high. A high strobe forces 5 low and 3 high. The [function table](https://www.ti.com/lit/ds/symlink/sn74lvc2g157.pdf#page=9) shows complementary outputs in every state. |
| 742G38, 742G80 | The [38](https://www.ti.com/lit/ds/symlink/sn74lvc2g38.pdf) has open-drain NAND outputs on 7 and 3. The [LVC](https://www.ti.com/lit/ds/symlink/sn74lvc2g80.pdf#page=2) and [AUP](https://www.ti.com/lit/ds/symlink/sn74aup2g80.pdf#page=2) versions of 80 sample D on a rising edge and supply the complement on 7 and 3. Neither has preset or clear inputs. |
| 743G14, 743G17 | The [LVC3G14](https://www.ti.com/lit/ds/symlink/sn74lvc3g14.pdf) and [AUP3G14](https://www.ti.com/lit/gpn/sn74aup3g14) invert. The [LVC3G17](https://www.ti.com/lit/ds/symlink/sn74lvc3g17.pdf) preserves polarity. All three have Schmitt inputs and push-pull outputs. The paths are 1 to 7, 3 to 5 and 6 to 2. |
| 746G17, 746G17_a | Both layouts represent the same [LV6T17PW](https://www.ti.com/lit/gpn/sn74lv6t17#page=3). Each input drives one output. The combined layout now agrees with the six separate units on paths 1 to 2, 3 to 4, 5 to 6, 9 to 8, 11 to 10 and 13 to 12. |
| BU4S584G2, TC7S04F | [ROHM](https://docs.rs-online.com/1d89/0900766b8161c7ec.pdf#page=1) and [Toshiba](https://toshiba.semicon-storage.com/info/TC7S04F_datasheet_en_20170801.pdf?did=20188&prodName=TC7S04F#page=2) both identify pad 1 as NC and pad 4 as a driven inverter output. Only the ROHM part has a Schmitt input. The original hidden supply names remain unchanged. |
| 74CB3T1G125, TC4S66F, V1G66, V2G66 | The [TI translating switch](https://www.ti.com/lit/ds/symlink/sn74cb3t1g125.pdf) connects 2 to 4 when 1 is low. The [Toshiba](https://toshiba.semicon-storage.com/info/TC4S66F_datasheet_en_20250826.pdf?did=20150&prodName=TC4S66F#page=2) and [Nexperia single switches](https://assets.nexperia.com/documents/data-sheet/74LVC1G66.pdf#page=3) connect 1 to 2 when 4 is high. On [74LVCV2G66](https://assets.nexperia.com/documents/data-sheet/74LVCV2G66.pdf#page=3), pad 7 enables the 2 to 1 path and 3 enables the 6 to 5 path, both high. Of the two switch contacts in each path, only Z on 1 and 5 has overvoltage tolerance. Both drawings label Y and Z. |

The drawings use IEC 60617-12 examples 12-29-08 for directional bus drivers, 12-29-10 for switches, 12-37-01 for selection and 12-42-07 for edge-triggered storage. TIARA uses passive roles at switch contacts for electrical rules checks. The symbol does not permanently join the two nets.

### CERN single-gate logic

On 2026-12-25 TIARA added an IEC alternative to 26 more entries in Standard Logic. The original drawing remains the default. The [desktop tests](../apps/tiara-desktop/src-tauri/src/desktop/parts/tests/logic.rs) check both styles against package order, pin roles, polarity, clock edges and saved wire endpoints. The [CERN catalogue](https://gitlab.com/ohwr/cern-kicad-libs/-/blob/0bcf489667d72265334feedf9aa901860fdad101/CERN.sqlite) supplies the part and footprint assignments.

| CERN symbol | Package and function checks |
| --- | --- |
| 741G04, 05, 06, 07 | [04](https://www.ti.com/lit/ds/symlink/sn74lvc1g04.pdf) drives both levels. [05](https://www.onsemi.com/pdf/datasheet/mc74vhc1g05-d.pdf#page=2) and [06](https://www.ti.com/lit/ds/symlink/sn74lvc1g06.pdf) invert with an open drain. [07](https://www.ti.com/lit/ds/symlink/sn74lvc1g07.pdf) preserves polarity with an open drain. All four restore hidden NC pad 1. |
| 741G14, 17, 17_a | The [14](https://www.ti.com/lit/ds/symlink/sn74lvc1g14.pdf) inverts. Both [17](https://www.ti.com/lit/ds/symlink/sn74lvc1g17.pdf) variants buffer with push-pull drive. All three have Schmitt inputs and restore NC 1. The [DRY package](https://www.ti.com/lit/ds/symlink/sn74aup1g17.pdf#page=3) also restores NC 5 and retains VCC on 6. |
| 741G125, 126, 240 | Pad 1 enables [125](https://www.ti.com/lit/ds/symlink/sn74lvc1g125.pdf) and [240](https://www.ti.com/lit/ds/symlink/sn74lvc1g240.pdf) when low. The [126](https://www.onsemi.com/download/application-notes/pdf/and8096-d.pdf#page=2) enables when high. Only 240 inverts the data. All three float when disabled. |
| 741G132, 38 | Two NAND gates with different qualifiers. [132](https://www.ti.com/lit/ds/symlink/sn74lvc1g132.pdf) has Schmitt inputs. [38](https://www.ti.com/lit/ds/symlink/sn74lvc1g38.pdf) has an open drain on pad 4. |
| 741G18, 19, 139 | On [18](https://assets.nexperia.com/documents/data-sheet/74LVC1G18.pdf#page=3), S selects 6 when low or 4 when high. The other output floats. [19](https://www.ti.com/lit/ds/symlink/sn74lvc1g19.pdf#page=3) drives the selected output low when enabled. [139](https://www.ti.com/lit/ds/symlink/sn74lvc1g139.pdf#page=3) selects pads 7, 6, 5 and 3 in ascending address order. Pad 1 is the low bit. |
| 741G57, 97, 98, 99 | With selector C low or high respectively, [57](https://assets.nexperia.com/documents/data-sheet/74LVC1G57.pdf#page=3) selects inverted A or B. [97](https://www.ti.com/lit/ds/symlink/sn74lvc1g97.pdf#page=10) selects B or A, including the [AUP variant](https://www.ti.com/lit/ds/symlink/sn74aup1g97.pdf#page=2). [98](https://www.ti.com/lit/ds/symlink/sn74lvc1g98.pdf#page=10) complements that result. [99](https://www.ti.com/lit/ds/symlink/sn74lvc1g99.pdf#page=2) selects A or B, XORs the result with D and floats when OE is high. |
| 741G66 | The [TI switch](https://www.ti.com/lit/ds/symlink/sn74lvc1g66.pdf) and [ST switch](https://www.st.com/resource/en/datasheet/74v1g66.pdf#page=2) connect pads 1 and 2 when 4 is high. TIARA models the switch contacts as passive for electrical rules checks. |
| 741G74, 74_a, 80, 175, 373 | [74](https://assets.nexperia.com/documents/data-sheet/74LVC1G74.pdf) and [74_a](https://www.ti.com/lit/ds/symlink/sn74aup1g74.pdf) have active-low set and reset. [80](https://www.ti.com/lit/ds/symlink/sn74aup1g80.pdf) has only the complemented output. [175](https://www.ti.com/lit/ds/symlink/sn74lvc1g175.pdf) has clear only. All four sample on a rising edge. The [373 latch](https://www.ti.com/lit/ds/symlink/sn74lvc1g373.pdf) tracks D while LE is high and floats while OE is high. |
| 741G123 | The [retriggerable one-shot](https://www.ti.com/lit/ds/symlink/sn74lvc1g123.pdf#page=3) triggers on a falling A with B high, a rising B with A low, or release of clear with A low and B high. Clear overrides the other inputs. Pads 6 and 7 connect the timing components. |

IEC 60617-12 examples include 12-37-04 for address selection, 12-42-07 for edge-triggered storage and 12-45-01 for the retriggerable one-shot. Selection numbers identify the address that activates a path. A triangle pointing down marks a three-state output and an underlined diamond marks an open-drain output.

### TinyLogic parts in the CERN catalogue

On 2026-12-25 TIARA added IEC alternatives to thirteen entries covering sixteen units. Match the symbol to the manufacturer part number in the [CERN Standard Logic table](https://gitlab.com/ohwr/cern-kicad-libs/-/blob/0bcf489667d72265334feedf9aa901860fdad101/CERN.sqlite). Some CERN names omit a family letter. TIARA retains those library identifiers for compatibility.

| CERN symbol | Catalogue device and pin checks |
| --- | --- |
| NC7S04, NC7S05 | [NC7SZ04M5X](https://www.onsemi.com/pdf/datasheet/nc7sz04-d.pdf#page=4) is a UHS inverter with push-pull drive. Only [NC7SZ05M5X](https://www.onsemi.com/pdf/datasheet/nc7sz05-d.pdf#page=2) has an open-drain output. Both invert. |
| NC7S14, NC7S17, NC7S34 | [NC7S14M5X](https://www.onsemi.com/download/data-sheet/pdf/nc7s14-d.pdf#page=2) inverts. [NC7SV17P5X](https://www.onsemi.com/pdf/datasheet/nc7sv17-d.pdf#page=1) and [NC7SV34P5X](https://www.onsemi.com/pdf/datasheet/nc7sv34-d.pdf#page=1) are noninverting buffers that source and sink current. Only the first two devices in this row have hysteresis. These three and the two inverters above restore NC pad 1 as a hidden no-connect. |
| NC7W07, NC7W14 | [NC7WZ07P6X](https://www.onsemi.com/pdf/datasheet/nc7wz07-d.pdf#page=2) has two open-drain buffers. [NC7WZ14P6X](https://www.onsemi.com/pdf/datasheet/nc7wz14-d.pdf#page=4) has two push-pull Schmitt inverters. Pad 1 drives 6 and 3 drives 4. |
| NC7SZ125, NC7WZ125 | Both [NC7SZ125M5X](https://www.onsemi.com/pdf/datasheet/nc7sz125-d.pdf#page=2) and [NC7WZ125K8X](https://www.onsemi.com/pdf/datasheet/nc7wz125-d.pdf#page=2) have active-low enables. On the US8 package, pad 1 enables the 2 to 6 path and pad 7 enables the 5 to 3 path. Pad 7 now uses the same overbar notation as pad 1. |
| NC7S74, NC7SZ175 | [NC7SZ74K8X](https://www.onsemi.com/download/data-sheet/pdf/nc7sz74-d.pdf#page=2) has asynchronous preset and clear, Q on 5 and its complement on 3. [NC7SZ175P6X](https://www.onsemi.com/pdf/datasheet/nc7sz175-d.pdf#page=2) has clear only. Both sample on a rising edge. IEC drawings use C1 and 1D, with bubbles on active-low terminals. |
| NC7SZ157 | On [NC7SZ157P6X](https://www.onsemi.com/pdf/datasheet/nc7sz157-d.pdf#page=2), low S selects I0 on 3 and high S selects I1 on 1. The output is 4. |
| NC7SZ66P5X | The [Fairchild switch table](https://www.mouser.com/datasheet/2/149/NC7SZ66-1011527.pdf#page=3) connects A and B only when pad 4 is high. Both contacts pass signals in either direction. TIARA uses passive roles to avoid a spurious driver warning. There is no permanent connection between the contacts. |

IEC 60617-12 references include 12-09-02 for hysteresis, 12-09-05 for sinking open outputs, 12-09-08 for three-state outputs, 12-29-10 for a transmission gate, 12-36-01 for a multiplexer and 12-42-07 for an edge-triggered D element. The [desktop tests](../apps/tiara-desktop/src-tauri/src/desktop/parts/tests/logic.rs) compare wiring after saving and reopening both styles. They also check that the rules engine accepts a driver at the switch and flags two push-pull outputs on one net.

### KiCad switch contacts and DIP banks

Choose **IEC 60617** for the alternative contact drawing on 25 entries in
`Switch`. Standard retains the imported drawing. The two styles use the same
wire locations and physical pad numbers. A drawn blade indicates a switch
position. It does not create a permanent connection in the netlist.

- **DIP switches** have one independent contact per row. On an eight-position
  bank the top pair is 1 and 16, followed by 2 and 15, down to 8 and 9.
  The KiCad footprint filters target SPST banks of the same size at 1.27 or
  2.54 mm pitch. Check extra copper pads before selecting a 1 mm Copal CVS
  footprint. The generic bank has no pad for its additional number.
- **SW_DPST** shows mechanically linked contacts on 1–2 and 3–4. Use
  `SW_DPST_x2` for separate sections. The two poles remain electrically
  independent.
- **Changeover switches** can use different common pads. Use 0 on
  `SW_SPDT_201`, 1 on `SW_SPDT_312` and 2 on `SW_SPDT` or `SW_SPDT_321`.
  Check the [Nidec CAS-120A1](https://www.nidec-components.com/e/catalog/switch/cas.pdf#page=3)
  on common 2 and the [Würth 450301014042](https://www.we-online.com/components/products/datasheet/450301014042.pdf#page=1)
  on common 1. The IEC view of `SW_SPDT_MSM` shows the centre-off position.
  Its middle position has no terminal.
- **Three throws** use common 3 on `SW_SP3T` and commons 3 and 7 on
  `SW_DP3T`. Check the manufacturer's terminal arrangement before choosing
  a footprint. The pole and throw counts alone cannot establish the pinout.

The contact drawings use 07-02-01, 07-02-04, 07-02-05 and 07-11-05.
The [switch tests](../apps/tiara-desktop/src-tauri/src/desktop/parts/tests/switches.rs)
check the saved wiring of every section in both styles.

### KiCad valves with a common cathode

When placing a second section, select the existing **Package** to connect
its cathode to the matching valve. Choose **New package** for a separate
valve. The heater has independent terminals 4 and 5. The Standard and
IEC 60617 drawings have identical wire locations.

| Device | Connection check |
| --- | --- |
| [Philips EM84](https://www.r-type.org/pdfs/em84.pdf#page=2) | The display and triode share cathode 3. The indicator grid is tied to it. Target 6, deflector 7, grid 1 and anode 9 are separate. Contacts 2 and 8 are internal and have no wire sites. |
| [Philips ECH81](https://www.r-type.org/pdfs/ech81.pdf#page=1) | The triode and heptode share cathode 3 with grid 5 and the shield. Pin 1 joins grids 2 and 4. Grids 1 and 3 use pins 2 and 7. |
| [RFT EABC80, 6AK8, PABC80, 9AK8 and UABC80](https://frank.pocnet.net/sheets/082/e/EABC80.pdf#page=1) | The first diode section uses anode 2 and cathode 3. The two anodes on pins 6 and 1 share cathode 7 with the triode. Grid 8 and triode anode 9 remain independent. |

The IEC alternatives use the electrode forms in 05-07-04, 05-07-06 and
05-07-11 through 05-07-13. The EM84 display follows the tuning indicator
example in 05-11-05. Each valve keeps its existing separate sections, so the
heater and control section can sit elsewhere on the sheet.

When updating an existing design, check the old EM84 cathode connection
before replacing the symbol. Older drawings labelled it as pin 2. Saved
drawings retain their embedded terminal definitions.

### KiCad valve contacts and 2N7000 ratings

The [2N7000](https://www.vishay.com/docs/70226/70226.pdf#page=1) has a 60 V
drain-to-source rating and a 200 mA continuous drain current rating. A gate
threshold alone cannot establish a fully enhanced operating point. The
library no longer advertises 2.6 V logic drive.

| Valve | Connection check |
| --- | --- |
| [EF80](https://www.r-type.org/pdfs/ef80.pdf#page=2) and [EF85](https://www.r-type.org/pdfs/ef85.pdf#page=1) | Cathode pins 1 and 3 share the original pin 3 connection. Pins 4 and 5 belong to the separate heater unit. |
| [EL34](https://www.r-type.org/pdfs/el34.pdf#page=5) | Pin 8 is the cathode. Pins 2 and 7 are the heater. Suppressor grid pin 1 stays independent. |
| [ECC81](https://www.r-type.org/pdfs/ecc81.pdf#page=1) and [ECC83](https://www.r-type.org/pdfs/ecc83.pdf#page=2) | Heater ends 4 and 5 are marked F1 and F2. The centre tap on pin 9 is marked CT. All three are independently wireable. |

These corrections retain the existing terminal positions and default artwork.
The 320S14-U reference and affected valve fields move clear of pin text.
Closely spaced heater and grid pins use smaller lettering.

### KiCad microphones, distance and humidity sensors

All 28 entries in `Sensor_Audio`, `Sensor_Distance` and `Sensor_Humidity` offer **Standard** and **IEC 60617** drawings. Both styles use the same terminals.

**Check existing Si7020-A20 and Si7021-A20 schematics before refreshing.** The old symbols exposed a passive lead on pad 7. Silicon Labs recommends a floating solder land for the internally grounded thermal paddle. The new symbols mark it as a hidden no-connect. Check for wires left at the old lead position.

| Part | Board connection |
| --- | --- |
| [Si7020-A20](https://datasheet.lcsc.com/datasheet/pdf/8ca44c9bb874b54a90a5f36ba40c8ded.pdf?productCode=C3664346#page=28) and [Si7021-A20](https://engs28book.thayer.dartmouth.edu/external/datasheets/si7021.pdf#page=28) | Use pin 2 for ground. Leave 3 and 4 open in these symbols. The manufacturer also allows VDD on 3 and 4 and explicitly excludes ground. |
| [HDC1080](https://www.ti.com/lit/ds/symlink/hdc1080.pdf#page=3) and [HDC2080](https://www.ti.com/lit/ds/symlink/hdc2080.pdf#page=34) | Leave pad 7 floating. HDC2080 pin 4 is a push-pull data-ready or interrupt output. |
| [SHTC1](https://sensirion.com/media/documents/21BF77EA/63A5A411/Datasheet_SHTC1.pdf#page=6) and [SHTC3](https://sensirion.com/media/documents/643F9C8E/63A5A436/Datasheet_SHTC3.pdf#page=6) | The symbols group center pad 5 with VSS on pin 4. The manufacturer permits a grounded or floating land. |
| [GXHTC3](https://resource.heltec.cn/download/sensor/GXHTC3_EN_V2.4.pdf#page=6) | Ground pins 6 and 7. Pad 7 has its own visible terminal. |
| [SHT3x-DIS](https://sensirion.com/media/documents/213E6A3B/6B29480F/Sensirion_Datasheet_SHT3x-DIS_EN.pdf#page=8) and SHT3xA-DIS | Wire R on 7 to VSS on 8. Pad 9 shares VSS. Drive ADDR high or low. |

The VL53L0X now selects `OptoDevice:ST_VL53L0X`. The VL53L1X retains `Sensor_Distance:ST_VL53L1x`. Check the package and optical openings if replacing a previously assigned model. Both have active-low shutdown on 5 and a floating pad on 8.

The [TMF882x](https://look.ams-osram.com/m/52236c476132a095/original/TMF882X-DS000693.pdf#page=9) drawing groups supplies 1, 7 and 12 and grounds 2, 8 and 11. GPIO0 and GPIO1 are bidirectional. On digital microphones, the downward triangle in the IEC drawing marks a three-state data output. Select opposite channels when sharing one data line.

### KiCad transistor arrays, power switches and IGBTs

The 45 entries in `Transistor_Array`, `Transistor_FET_Other` and `Transistor_IGBT` offer **Standard** and **IEC 60617** drawings. Both styles retain the existing wire positions.

**Review BSP76 boards when updating.** BSP76 used to inherit the BSP75N source connection for hidden pin 4. Infineon shows a drain tab on BSP76. The revised BSP76 uses the four-pad `Package_TO_SOT_SMD:SOT-223` footprint with an explicit tab pad. If your board has the previous `SOT-223-3_TabPin2` footprint, the pad numbered 2 already includes the tab. Verify the drain net and pad mapping when changing footprints.

| Part | Pin 1 | Pin 2 | Pin 3 | Tab, pad 4 |
| --- | --- | --- | --- | --- |
| [BSP75N](https://www.infineon.com/dgdl/Infineon-BSP75N-DS-v01_04-en.pdf?fileId=db3a30431ed1d7b2011f471f5a0256d1#page=2) | Input | Drain | Source | Source |
| [BSP76](https://www.infineon.com/dgdl/Infineon-BSP76-DS-v01_03-en.pdf?fileId=db3a3043271faefd01274d00e2695d45#page=1) | Input | Drain | Source | Drain |
| [NCV8402xST](https://www.onsemi.com/pub/Collateral/NCV8402-D.PDF#page=1) | Gate | Drain | Source | Drain |
| [BTS4140N](https://www.infineon.com/dgdl/Infineon-BTS4140N-DS-v01_01-EN.pdf?fileId=5546d46259d9a4bf015a852aac8b7785#page=2) | Active-low input | VBB | Output | VBB |

- [SP010N70T8](https://www.siliup.com/upload/pdf/202205/SP010N70T8.pdf#page=1) now has its own enhancement-mode drawing. The broken channel distinguishes it from the normally conducting DN2540. Check the lead order on DN2540 when switching between TO-92 and TO-220 or SOT-89.
- The IEC driver drawings mark sourcing outputs with a bar above the diamond and sinking outputs with a bar below it. An input bubble marks active-low controls on [TBD62785A](https://toshiba.semicon-storage.com/info/TBD62785APG_datasheet_en_20170530.pdf?did=58399&prodName=TBD62785APG#page=1). TBD62783A uses active-high inputs.
- The [TPL7407LA](https://www.ti.com/lit/gpn/tpl7407la#page=3) needs power at COM on pin 9. On seven-channel Darlington arrays, pin 9 connects to the common cathodes of the flyback diodes.

### KiCad current references, analog isolators and video amplifiers

All 33 parts in `Reference_Current`, `Isolator_Analog` and `Amplifier_Video` have **Standard** and **IEC 60617** drawings. Both styles retain the existing connection points. Review these differences when updating a schematic.

- **ACPL-C870, ACPL-C87A and ACPL-C87B** use pin 3 for [active-high shutdown](https://docs.broadcom.com/doc/AV02-3563EN#page=2). The ACPL-C79 series uses pin 3 for the negative analog input.
- The [ISO224](https://www.ti.com/lit/gpn/ISO224#page=8) converts ±12 V to ±4 V differential at a gain of 1/3 V/V. The AMC1350 and AMC1351 have a gain of 0.4 V/V.
- [IL300](https://www.vishay.com/docs/83622/il300.pdf#page=1) has two photodiodes. [LOC112](https://media.digikey.com/PDF/Data%20Sheets/Clare%20PDFs/LOC112.pdf#page=1) has two phototransistors. Pin 1 is the LED cathode on both parts.
- [LM334M and LM334SM](https://www.ti.com/lit/ds/symlink/lm134.pdf#page=1) use the same SOIC-8 footprint with different connections. LM334M ties pins 2, 3, 6 and 7 to V−. LM334SM uses pin 1 for V− and leaves pins 4 through 8 open.
- [REF200AU](https://www.ti.com/lit/ds/symlink/ref200.pdf#page=3) has two floating sources and a current mirror. Pin 6 is the substrate shared by all three units. The mirror common terminal is pin 3.
- Each [AD813](https://www.analog.com/media/en/technical-documentation/data-sheets/AD813.pdf#page=17) channel has an active-low disable. Driving it low puts that channel’s output in a high-impedance state.

### KiCad buffers, difference and instrumentation amplifiers

These 72 entries have **Standard** and **IEC 60617** drawings. Both styles use the same terminals. The rectangular amplifiers show a gain qualifier, with a 1 for unity-gain stages. Differential signs indicate analog polarity. Bubbles mark active-low controls.

**Check LM6321N boards before refreshing the library.** The previous plastic DIP symbol used the metal-can pad numbers. The [National Semiconductor package drawings](https://docs.rs-online.com/31d0/0900766b80024d09.pdf#page=1) show the following connections. The input, output and rail contacts keep their positions on the page.

| Package | IN | OUT | V+ | V- | NC |
| --- | --- | --- | --- | --- | --- |
| LM6321N, DIP-8 | 2 | 7 | 6 | 1, 4, 5, 8 | 3 |
| LM6321H, metal can | 8 | 4 | 2 | 6 | 1, 3, 5, 7 |
| LM6321M, SOIC-14 | 5 | 12 | 11 | 3 and heat-sink pins 1, 2, 6, 7, 8, 9, 13, 14 | 4, 10 |

- Connect the [BUF634A](https://www.ti.com/lit/ds/symlink/buf634a.pdf#page=3) exposed pad to V- on the DDA and DRB packages. The [BUF802](https://www.ti.com/lit/ds/symlink/buf802.pdf#page=3) exposed pad is electrically isolated.
- The [AD8475](https://www.analog.com/media/en/technical-documentation/data-sheets/AD8475.pdf#page=6) LFCSP uses a nominal 1.5 mm square paddle. Recheck the land pattern when replacing the previous 1.6 mm default.
- On ADA4938-1, ADA4940 and THS4551 RGT, the feedback outputs and load outputs have separate terminals. Connect the common-mode input to the desired output bias.
- On [INA327](https://www.ti.com/lit/ds/symlink/ina326.pdf#page=2), the positive supply on 9 also feeds 5. The gain network connects to 1, 7 and 10. On AD8231, place all three units for the instrumentation amplifier, auxiliary op amp and shared controls.

### KiCad dual-port RAM, FIFOs and SDRAM

All 102 entries in `Memory_RAM` now offer **Standard** and **IEC 60617** drawings. Both styles use the same connection points. Before refreshing an existing schematic, check these package and pin changes.

| Family | What to check before wiring |
| --- | --- |
| IDT7006PF, IDT7027_TQ100, IDT7132 | BUSY is an output on a master and an input on a slave for the 7006 and 7027. The 7132 has open-drain BUSY outputs. The 7027 uses active-high CE1 and active-low CE0 on both ports. |
| IDT71V65903S | The 512k × 18 part has 16 data lines and two parity lines. Select a verified 13 × 15 mm BGA-165 land pattern separately. |
| IDT7201 through IDT7208 | Choose the DIP width from the ordering code. IDT7207 and IDT7208 require 15.24 mm between rows. The earlier parts also support 7.62 mm. Each drawing shows its own FIFO depth. |
| H5AN8G8NAFR-UHC | Leave F2, G2, G8 and N7 unconnected. Refreshing this part removes those four terminals. |
| IS43LQ32256A and AL | Place both 256M × 16 channels for the complete 8 Gbit device. Unit B carries the shared reset and calibration pins. LPDDR4X ignores ODT_CA. |

### KiCad line drivers, HDMI and telecom interfaces

These 21 entries offer **Standard** and **IEC 60617** drawings. Both use the same terminals, including the shared enables on the four-channel parts. Check existing board assignments when refreshing a schematic from the library.

| Family | What to check before wiring |
| --- | --- |
| [MC3486N](https://www.ti.com/lit/ds/symlink/mc3486.pdf#page=3) and [MC3487](https://www.ti.com/lit/ds/symlink/mc3487.pdf#page=3) | Use a 16-pin PDIP for the MC3486N. Enable 4 controls channels 1 and 2, enable 12 controls 3 and 4. MC3487 Y and Z have opposite polarity. |
| [DS7820](https://radio-hobby.org/uploads/datasheet/39/ds78/ds7820.pdf) and [DS7830/8830](https://media.digikey.com/pdf/Data%20Sheets/National%20Semiconductor%20PDFs/DS7830%2C%20DS8830.pdf) | The receiver has outputs on 6 and 8. On the drivers, 5 and 9 are AND outputs, 6 and 8 are their complements. |
| [ADV7611](https://www.analog.com/media/en/technical-documentation/data-sheets/adv7611.pdf#page=8) | Connect the exposed pad to ground. Analog Devices calls it pin 0 and the KiCad footprint numbers it 65. Pin 1 drives hot plug or interrupt 2. |
| [TPD12S520DBT](https://www.ti.com/lit/ds/symlink/tpd12s520.pdf#page=3) | Each TMDS signal has two stacked pads. Route each pair together inline on the board. Leave 38 unconnected. |
| [FX614](https://www.cmlmicro.com/wp-content/uploads/2017/06/FX614_ds.pdf#page=4) and [HT9170D](https://www.electrokit.com/upload/product/41015/41015186/HT9170D.pdf#page=2) | Pull up the FX614 open-drain ready output on 15. On the decoder, a high level on 10 enables the four data outputs. |
| [Si3210](https://media.digikey.com/pdf/Data%20Sheets/Silicon%20Laboratories%20PDFs/Si3210_Si3211_Rev1.61_DS.pdf#page=126) | Pads 8 and 9 sense converter current. Pads 25, 26, 28 and 29 drive external transistors. Pull up the interrupt output on pad 2. |

### KiCad optical and USB HID interfaces

All 43 optical and five USB HID symbols have **Standard** and **IEC 60617** drawings. Both keep the same wire endpoints. Arrows pointing into a detector indicate incident light. An overbar marks an active-low signal.

| Family | What to check before wiring |
| --- | --- |
| [Vishay remote receivers](https://www.vishay.com/docs/82490/tsop321.pdf#page=2) | TSOP32 has supply on pad 2 and ground on 3. TSOP34 reverses those two pads. The [TSOP31 family](https://www.vishay.com/docs/82492/tsop312.pdf#page=2) puts the output on pad 3. |
| [TSMP58138](https://cdn.sparkfun.com/assets/c/a/1/5/7/TSMP58138_Datasheet.pdf#page=3) | The carrier output reproduces individual pulses. Use a demodulating receiver for the envelope. |
| [Sharp IS485 and IS486](https://media.digikey.com/pdf/Data%20Sheets/Sharp%20PDFs/is485,486_e.pdf) | Light drives the IS485 low and the IS486 high. [IS471F](https://media.digikey.com/pdf/Data%20Sheets/Sharp%20PDFs/IS471F.pdf) drives an external emitter on pad 4 and reports detection on pad 2. |
| [onsemi QSE159](https://www.onsemi.com/pub/Collateral/QSE159-D.pdf) | The Schmitt output sinks current in light. Provide a pull-up on pad 2. |
| [SFP](https://www.gigalight.com/downloads/standards/INF-8074i.pdf#page=22) and [SFP+](https://members.snia.org/document/dl/25891#page=23) | Signal directions refer to the module. Pad 9 changes from receiver ground to RS1. The cage has its own contact. |
| [JoyWarrior](https://codemercs.com/downloads/joywarrior/JW_Datasheet.pdf#page=6) | The A8L uses a MAX1113 and the A10L a MAX1249. Pads 21–24 can drive matrix columns or read individual buttons. |
| [SpinWarrior](https://www.codemercs.com/downloads/spinwarrior/SW_Datasheet.pdf#page=3) | The A3 counts quadrature transitions and reports absolute positions. R4 and R6 report relative movement. Pad 17 sinks current to enable the encoders. |

### KiCad serial flash, EEPROM and legacy RAM

The 60 entries in this review have **Standard** and **IEC 60617** drawings. Both keep every existing visible wire endpoint. For a family name with a variable density, *n* depends on the full ordering code. The capacity of an SD NAND part is nominal. Formatting and reserved blocks can reduce user space.

| Device | What to check before wiring |
| --- | --- |
| [93AA46, 93LC46 and 93C46](https://ww1.microchip.com/downloads/en/DeviceDoc/20001749K.pdf#page=2) | A uses eight-bit words, B uses sixteen and C selects the word size with ORG. The DIP and SOIC drawings here require NC on pin 7. Check the [86 series](https://ww1.microchip.com/downloads/en/devicedoc/21797d.pdf#page=11) for a program-enable input on 7 before substituting a larger device. |
| [25LC512](https://ww1.microchip.com/downloads/en/DeviceDoc/25LC512-512-Kbit-SPI-Bus-Serial-EEPROM-20002065D.pdf#page=24) and [25CSM04](https://ww1.microchip.com/downloads/aemDocuments/documents/MPD/ProductDocuments/DataSheets/25CSM04-4-Mbit-SPI-Serial-EEPROM-With-128-Bit-Serial-Number-and-Enhanced-Write-Protection-20005817C.pdf#page=43) | Both MF packages are 6 × 5 mm. The first uses a 2.40 × 4.10 mm center land. The second has a 3.40 × 4.00 mm nominal exposed pad. Check pad 9 separately from VSS. |
| [AT45DB161](https://media.digikey.com/pdf/Data%20Sheets/Atmel%20PDFs/AT45DB161.pdf#page=1) and [AT45DB161B](https://ww1.microchip.com/downloads/en/devicedoc/doc2224.pdf#page=31) | Leave PLCC pins 16 and 17 disconnected. The RC package needs a 28-lead SOIC with an 8.59 to 8.79 mm body. These three RC entries have no default footprint. The 161D can use 512 or 528 bytes per page. |
| [EPCQ-A](https://community.altera.com/t5/s/jgyke29768/attachments/jgyke29768/boards-and-dev-kits/4230/2/EPCQ-A.pdf#page=7) | The eight-pin quad interface uses pins 3 and 7 for DATA2 and DATA3. In single-bit mode the manufacturer shows both connected to VCC. |
| [TMS4C1050N](https://bitsavers.org/components/ti/_dataBooks/1989_TI_MOS_Memory_Data_Book.pdf#page=249) | This field memory is a 256k × 4 FIFO. W and R are active high. SWCK and SRCK advance the write and read pointers independently. |
| [MK4116 and MK4164](https://bitsavers.org/components/mostek/_dataBooks/1980_Mostek_Memory_Data_Book_and_Designers_Guide.pdf#page=24) | Pin 1 supplies VBB on the MK4116 and controls refresh on the MK4164. Check pins 8 and 9 before changing devices. |
| [NEC µPD42832C](https://bitsavers.org/components/nec/_dataBooks/1986_NEC_Memory_Data_Book.pdf#page=242) and [Toshiba TC51832P](https://bitsavers.org/components/toshiba/_dataBook/1990_Toshiba_Static_RAM.pdf#page=28) | Both use pseudo-static memory with refresh on pin 22. NEC numbers its data lanes 0 through 7 and Toshiba numbers them 1 through 8. |

### KiCad EEPROM, parallel flash and asynchronous SRAM

This review covers 35 EEPROM, 12 parallel flash and 44 SRAM symbols. **Standard** remains the default. The **IEC 60617** alternative shows the address count and word width following IEC 60617-12 section 50. The flash and RAM drawings use examples 12-51-04A and 12-51-05 as references. Arrows mark data lines that both receive and drive signals. Both drawings keep the existing wire endpoints.

| Part | Wiring or package check |
| --- | --- |
| [24LC00](https://ww1.microchip.com/downloads/en/DeviceDoc/21178G.pdf#page=1) and [24LC16B](https://ww1.microchip.com/downloads/en/DeviceDoc/21703d.pdf#page=1) | Pins 1–3 have no internal connection. Pin 7 controls write protection on the 16B and has no connection on the 00. |
| [24LC1025](https://ww1.microchip.com/downloads/en/DeviceDoc/21941B.pdf#page=5) | Tie pin 3 to VCC. Only A0 and A1 select the device. Match the 208 mil SOIC or 300 mil DIP package. |
| [CY62256-70PC](https://media.digikey.com/pdf/Data%20Sheets/Cypress%20PDFs/CY62256%20%28Jul05%29.pdf#page=2) and [KM62256CLP](https://www.alldatasheet.jp/html-pdf/37297/SAMSUNG/KM62256C/499/2/KM62256C.html) | On the Cypress DIP, pad 1 is A5 and pad 21 is A0. The Samsung DIP puts A14 and A10 on those pads. A footprint match alone cannot establish compatibility. |
| [AS6C1616](https://www.alliancememory.com/wp-content/uploads/pdf/AS6C1616-TSOPI.pdf#page=2) | Pin 45 is DQ15. It drives data during reads and receives it during writes. Pins 14 and 15 select the upper and lower bytes. |
| [28F400BX](https://www.radiomag.com.de/datasheets/datasheet-intel.pdf#page=7) | Leave pin 2 disconnected. Pin 44 is active-low reset and power down. The 44-lead body measures 0.525 by 1.110 inches, about 13.3 by 28.2 mm. |
| [Am29PDL128G](https://www1.futureelectronics.com/doc/SPANSION/AM29PDL128G70PEF.pdf#page=9) | The LAB080 package reserves balls A5, F4, F5, J4, K4 and K5. Supply VIO at D2, D8, G1 and G7. Select a verified 15 × 10 mm, 1 mm pitch footprint separately. |

ST’s [ordering table and voltage limits](https://www.st.com/resource/en/datasheet/m24c01-w.pdf#page=34) list the F voltage option for the M24C02. The imported names `M24C01-FDW` and `M24C01-FMN` are retained for compatibility. Confirm those ordering codes with ST before procurement.

### KiCad serial memory

The 35 EEPROM, 30 flash and 12 RAM entries in this review retain their existing wire endpoints. **Standard** is the default. **IEC 60617** adds the memory function, bus and data direction. An overbar on a shared data pin applies only to the named control function.

Read the organization as address count × bits per word. Here k means 1,024 and M means 1,048,576. The [MX25L3233F](https://www.macronix.com/Lists/Datasheet/Attachments/8933/MX25L3233F%2C%25203V%2C%252032Mb%2C%2520v1.7.pdf#page=6) stores 4M × 8 even when four lines transfer data. For AT24CS devices the label counts user bytes only. The factory serial number is separate. A [DS2401](https://www.analog.com/media/en/technical-documentation/data-sheets/DS2401.pdf) returns a single fixed 64-bit identifier.

| Package or interface | What to check before wiring |
| --- | --- |
| [AT24CS01/02](https://ww1.microchip.com/downloads/en/DeviceDoc/Atmel-8815-SEEPROM-AT24CS01-02-Datasheet.pdf#page=2) and [AT24CS16](https://ww1.microchip.com/downloads/en/DeviceDoc/Atmel-8859-SEEPROM-AT24CS16-Datasheet.pdf#page=2) | On SOT-23-5, pin 4 supplies VCC and pin 5 enables write protection. On eight-lead devices, the 04, 08 and 16 omit one, two and three address inputs respectively. |
| [MX25L3233FM](https://www.macronix.com/Lists/Datasheet/Attachments/8933/MX25L3233F%2C%203V%2C%2032Mb%2C%20v1.7.pdf#page=7) and [MX25R3235F](https://www.macronix.com/Lists/Datasheet/Attachments/8755/MX25R3235F%2C%20Wide%20Range%2C%2032Mb%2C%20v1.8.pdf#page=8) | Leave 3–6 and 11–14 disconnected on the 16-lead version. On the eight-lead MX25R, ordering code 0 selects RESET on pin 7 and 1 selects HOLD. Both share the pin with SIO3. |
| [SST26VF064B](https://ww1.microchip.com/downloads/en/DeviceDoc/SST26VF064B-SST26VF064BA-2.5V-3.0V-64-Mbit-Serial-Quad-IO-Flash-Memory-Data-Sheet-DS20005119J.pdf#page=4) | The MF package has an exposed pad. TIARA exposes pad 9 separately from VSS on pin 4. |
| [AT25SL321](https://www.renesas.com/en/document/dst/at25sl321-datasheet) and [AT25DF041B](https://www.renesas.com/en/document/dst/at25df041b-datasheet?r=1608456) | The two wafer-scale packages have different ball maps. Chip select is A2 on the SL and A3 on the DF. WP and HOLD on the DF are inputs even during dual output reads. |
| [ESP-PSRAM32](https://download.kamami.pl/p567709-esp-psram32_datasheet_en.pdf#page=6) | TIARA treats SCLK on pin 6 as an input. The pin table says output, but the power-up sequence requires clock pulses from the host. [Espressif’s driver](https://github.com/espressif/esp-idf/blob/v4.4/components/esp_hw_support/port/esp32/spiram_psram.c#L819-L841) routes the host clock output to the RAM. |

### KiCad serial identifiers, current loops and real-time clocks

When updating a board, check the package drawing before routing the tab or exposed pad. **The DS2401Z uses a different lead numbering scheme from KiCad's SOT-223 footprint.** From left to right with the tab at the top, both put data on the left, ground in the middle and NC on the right. The tab also connects to ground.

| Devices | Connection checks |
| --- | --- |
| [DS2401Z and DS2401P](https://www.analog.com/media/en/technical-documentation/data-sheets/DS2401.pdf#page=1) | KiCad SOT-223 pad 1 is DQ, 2 and 4 are GND. On the TSOC-6 version, pin 1 is GND and pin 2 is DQ. |
| [XTR115 and XTR116](https://www.ti.com/lit/ds/symlink/xtr115.pdf#page=4) | Connect the loop supply to pin 7. Pin 4 carries the loop output. The reference on 1 is 2.5 V or 4.096 V respectively. |
| [M41T62Q](https://www.st.com/resource/en/datasheet/m41t62.pdf#page=3) | Connect both ground leads, 3 and 5, and the substrate pad to VSS. |
| [PCF8523TK](https://www.nxp.com/docs/en/data-sheet/PCF8523.pdf#page=5), [PCF85063ATL](https://www.nxp.com/docs/en/data-sheet/PCF85063A.pdf#page=5) and [PCA2131](https://www.nxp.com/docs/en/data-sheet/PCA2131.pdf#page=5) | Keep the exposed pads electrically isolated. Check existing boards for a ground connection on PCF8523TK pad 9. |
| [DS3231M](https://www.analog.com/media/en/technical-documentation/data-sheets/DS3231M.pdf#page=7) and [DS3232M](https://www.analog.com/media/en/technical-documentation/data-sheets/DS3232M.pdf#page=8) | The DS3231M 32 kHz output needs a pull-up when used. DS3232M drives it push-pull. Ground pins 5 through 12 on the 16-pin DS3231M. |

### KiCad EPROM and nonvolatile memory

Select **IEC 60617** to change the drawing without moving the wiring. EPROM data pins show their three-state read function. Check the programming table before connecting a programmer.

The [XC18V01](https://docs.amd.com/api/khub/documents/6MAHUFe3JhpT1bdCspA7mQ/content#page=5) and [XCF08P](https://docs.amd.com/api/khub/documents/HQb82B8SnhXQKyaXRf2qMQ/content#page=3) show the same storage in serial and parallel modes. For example, 1M × 1 and 128k × 8 both describe the XC18V01. On the CY14U256LA and CY14V256LA packages, VCC supplies the core and VCCQ supplies the I/O. Both drawings give each rail its own label.

| Devices | Connection checks |
| --- | --- |
| [27C010](https://ww1.microchip.com/downloads/en/DeviceDoc/doc0321.pdf#page=2) and [27C080](https://ww1.microchip.com/downloads/en/devicedoc/doc0360.pdf#page=2) | The 27C010 uses pin 1 for VPP and leaves 30 unconnected. The 27C080 uses pin 1 for A19 and shares pin 24 between output enable and programming voltage. |
| [XCF08P](https://docs.amd.com/api/khub/documents/HQb82B8SnhXQKyaXRf2qMQ/content#page=29) | Leave all eleven DNC balls open. H4 selects external revision control when low. |
| [XC18V01SO20](https://docs.amd.com/api/khub/documents/6MAHUFe3JhpT1bdCspA7mQ/content#page=3) | Check the device ID before routing pad 20. It is VCCINT on 0502x093h and NC on 0503x093h. Pad 7 defaults to D4 and can carry the active-low CF pulse in serial mode. |
| [47L04 family](https://ww1.microchip.com/downloads/en/DeviceDoc/20005371C.pdf#page=25) and [MR20H40](https://www.everspin.com/file/217/download#page=26) | VCAP on the 47L04 family connects to the storage capacitor. The MR20H40 exposed pad may float or connect to VSS. |

### KiCad programmable logic, PLLs and bus interfaces

The programming view of `PAL16RP8A` applies **only to product terms 32 through 63**. The [MMI programming diagram, page 13](https://archive.org/download/bitsavers_mmidataShe_759302/PAL20AP_Data_Sheet.pdf#page=13) swaps the positions of CLOCK and OD for the other half of the array and reassigns pins 12 through 19. Use the regular symbol in normal operation.

| Devices | Connection checks |
| --- | --- |
| [PAL20RS10](https://archive.org/download/bitsavers_amddataBooataBook_62313305/1988_AMD_PAL_Device_Data_Book.pdf#page=575) | Pins 14 through 23 are registered outputs. Pin 13 enables all ten when low. The programmed logic determines output polarity. |
| [ADF4350](https://www.analog.com/media/en/technical-documentation/data-sheets/ADF4350.pdf#page=7) and [ADF4351](https://www.analog.com/media/en/technical-documentation/data-sheets/ADF4351.pdf#page=7) | The charge pump drives pin 7, temperature compensation drives 19 and lock detect drives 25. Pulling pin 26 low mutes the RF outputs. Connect exposed pad 33 to ground. |
| [Si5342, Si5344 and Si5345 Rev D](https://www.skyworksinc.com/-/media/Skyworks/SL/documents/public/data-sheets/Si5345-44-42-D-DataSheet.pdf#page=46) | Si5342 uses 29 and 34 for VDDS. Si5344 uses them for output supplies 2 and 3. Connect X1 and X2 to the crystal shield in crystal mode, keeping that shield isolated from the board ground plane. |
| [NLSV2T244](https://www.mouser.com/datasheet/2/308/NLSV2T244-D-1387965.pdf#page=2) and [NCN4555](https://www.onsemi.com/pdf/datasheet/ncn4555-d.pdf#page=3) | High OE on NLSV2T244 places B2 and B1 in high impedance. NCN4555 supplies SIM power on pad 7. A low on STOP shuts it down. |

### KiCad clock distribution and bus translators

**Check existing boards using LTC6994xDCB-1 or -2.** The DFN footprint has seven pads. The [DCB package drawing](https://media.digikey.com/PDF/Data%20Sheets/Linear%20Technology%20PDFs/LTC6994%28-1%2C-2%29.pdf#page=2) identifies pad 7 as internally grounded and allows its PCB connection to be omitted. Both drawings stack passive pad 7 on ground pad 5. The S6 package has six pads and ground on pad 2.

| Devices | Connection checks |
| --- | --- |
| [LTC6993](https://media.digikey.com/PDF/Data%20Sheets/Linear%20Technology%20PDFs/LTC6993%28-1%2C-2%2C-3%2C-4%29.pdf) | The -1 and -2 trigger on rising edges, the -3 and -4 on falling edges. Only -2 and -4 retrigger. |
| [ICM7209](https://archive.org/download/bitsavers_intersildaDataBook_92107455/1981_Intersil_Data_Book.pdf#page=752) | Intersil page 6-22 shows NC on 7. Driving DISABLE on 3 low holds output 5 high and output 6 low. |
| [MN3101](https://www.experimentalistsanonymous.com/diy/Datasheets/MN3101.pdf) and [MN3102](https://www.experimentalistsanonymous.com/diy/Datasheets/MN3102.pdf) | The negative-supply MN3101 has ground on 1 and VDD on 3. The positive-supply MN3102 reverses those assignments. |
| [CDCV304](https://www.ti.com/lit/ds/symlink/cdcv304.pdf) and [PI6C5946002](https://www.diodes.com/assets/Datasheets/PI6C5946002.pdf#page=2) | Low OE forces all four CDCV304 outputs low. The differential PI6C5946002 has a reference output on 10 and a termination input on 11. |
| [TXB0304 and TXBN0304](https://www.ti.com/lit/ds/symlink/txb0304.pdf) | Pad 12 enables TXB when high and TXBN when low. Both translate in either direction. |
| [TXU0304](https://www.ti.com/lit/ds/symlink/txu0304.pdf) and [TXS02612](https://www.ti.com/lit/ds/symlink/txs02612.pdf) | TXU channels 1 through 3 drive B, channel 4 drives A. The SDIO switch routes data and commands both ways. Its clocks travel from A to B. |

### KiCad timers and level translators

**Check existing boards using Timer:TLC555xPS.** The previous footprint used 0.65 mm pitch. The [TI PS package drawing](https://www.ti.com/lit/ds/symlink/tlc555.pdf#page=39) specifies a 1.27 mm pitch and a nominal 5.3 × 6.2 mm body. The symbol now selects `Package_SO:SOIC-8_5.3x6.2mm_P1.27mm`. Check the land pattern on the PCB separately. Updating a symbol leaves previously placed footprints in place.

| Devices | Connection checks |
| --- | --- |
| [555](https://www.ti.com/lit/ds/symlink/ne555.pdf#page=3), [556](https://www.ti.com/lit/ds/symlink/ne556.pdf#page=2), [TLC555](https://www.ti.com/lit/ds/symlink/tlc555.pdf#page=3) and [LMC555](https://www.ti.com/lit/ds/symlink/lmc555.pdf#page=3) | DISCH sinks current. KiCad represents this with the open-collector pin type for both bipolar and CMOS timers. Use pad 7 on the ordinary eight-lead package, 1 and 13 on a dual timer, 12 on TLC555xPW and ball A1 on LMC555xTP. The center ball B2 is absent. |
| [TPL5010](https://www.ti.com/lit/ds/symlink/tpl5010.pdf#page=4), [TPL5110](https://www.ti.com/lit/ds/symlink/tpl5110.pdf#page=3) and [TPL5111](https://www.ti.com/lit/ds/symlink/tpl5111.pdf#page=3) | The watchdog’s reset on 6 needs a pull-up. On 5, TPL5110 drives the MOSFET gate low to power the load. TPL5111 drives the regulator enable high, despite the name DRVn. |
| [CD4541B](https://www.ti.com/lit/ds/symlink/cd4541b.pdf#page=2) and [MC14541B](https://www.onsemi.com/pdf/datasheet/mc14541b-d.pdf#page=5) | Use 3 for an external clock and leave oscillator outputs 1 and 2 open in that mode. Low on 5 enables automatic reset. High on 6 forces master reset. |
| [CD40109B](https://www.ti.com/lit/ds/symlink/cd40109b.pdf#page=4) and [SN74AVC4T245](https://www.ti.com/lit/ds/symlink/sn74avc4t245.pdf#page=4) | Each CD40109B enable is active high. The transceiver uses separate active-low enables for its two banks on 15 and 14. Preserve the supply connections for both ports. |

The 61 entries in this group keep their original wiring coordinates. The three 4007UB units keep the complementary transistor drawings, with terminal labels added to the IEC alternative.

### KiCad switches and registers

**Check older 74xx_IEEE:74278 designs.** The imported priority register assigned both Y4 and P1 to pad 6. The [TI package diagram](https://www.bitsavers.org/components/ti/_dataBooks/1981_TI_The_TTL_Data_Book_For_Design_Engineers_2ed.pdf#page=660) puts cascade output P1 on 5, Y4 on 6 and NC on 11. Both wire locations stay fixed. Saved designs retain their embedded symbols. After replacing a symbol, check the two nets separately against the PCB.

| Devices | Connection checks |
| --- | --- |
| [4053](https://www.ti.com/lit/ds/symlink/cd4053b.pdf) and [4529](https://tvsat.com.pl/PDF/M/mc14529b_mot.pdf) | On the 4053, C selects between Z0 (5) and Z1 (3) for common Z (4). High on 6 disconnects all three switches. On the 4529, X0–X3 use 2–5 and Y0–Y3 use 14–11. The two strobes are active high. |
| [4528](https://www.onsemi.com/download/data-sheet/pdf/mc14528b-d.pdf), [4538](https://www.onsemi.com/download/data-sheet/pdf/mc14538b-d.pdf) and [74LS629](https://www.ti.com/lit/ds/symlink/sn74ls629.pdf) | Connect 1, 8 and 15 to VSS on the monostables. A triggers on a rising edge and B on a falling edge. On the 629, pads 15 and 8 supply both oscillators. They remain on units A and B respectively. Also connect logic power on unit C. |
| [74LS322](https://bitsavers.trailing-edge.com/components/ti/_dataBooks/1981_TI_1981_Supplement_to_The_TTL_Data_Book_for_Design_Engineers_2ed.pdf#page=49) and [74VHC9164FT](https://toshiba-semicon-storage.com/info/74VHC9164FT_datasheet_en_20160805.pdf?did=15655&prodName=74VHC9164FT) | The 322 uses TI’s 322A package diagram. Pad 12 is the serial output. On the Toshiba shift register, low on pad 2 clears in parallel-output mode and loads in parallel-input mode. |
| [74LS594, 599](https://www.ti.com/lit/ds/symlink/sn74ls594.pdf) and [74LS595, 596](https://www.ti.com/lit/ds/symlink/sn74ls595.pdf) | The parallel outputs are push-pull on 594, three-state on 595 and open collector on 596 and 599. The serial output on 9 is push-pull on all four. Pin 13 clears the storage register on 594 and 599 and enables outputs on 595 and 596. |
| [SN74ALVC164245](https://www.ti.com/lit/ds/symlink/sn74alvc164245.pdf) and [74CB3Q16210](https://www.ti.com/lit/ds/symlink/sn74cb3q16210.pdf) | TI numbers the 164245 channels 1–8 within each byte. The Nexperia symbol uses 0–7. Check VCCA on 31 and 42 and VCCB on 7 and 18. The 16210 switches have passive paths and independent active-low enables on 48 and 47. |

These 43 entries preserve the original wire positions in both styles. The 74HC804, 805, 808 and 832 entries still need manufacturer pin diagrams.

### KiCad gates and arithmetic devices

**Check older 74xx_IEEE:7451 designs.** Both units used pad 2. According to the [SN7451 package diagram](https://www.bitsavers.org/components/ti/_dataBooks/1981_TI_The_TTL_Data_Book_For_Design_Engineers_2ed.pdf#page=89), the top input on unit A is pad 1 and the top input on unit B is pad 2. Both wire locations stay fixed. Saved designs retain their embedded symbols. Check the two nets separately after replacing an old symbol.

| Devices | Connection checks |
| --- | --- |
| [4041](https://www.ti.com/lit/ds/symlink/cd4041ub.pdf), [4048](https://www.ti.com/lit/ds/symlink/cd4048b.pdf) and [4104](https://tvsat.com.pl/PDF/4/4104b_fai.pdf) | The 4041 accepts inputs on 3, 6, 10 and 13. Low on 4048 pad 2 disconnects output J. Low on 4104 pad 15 disconnects all eight outputs. Connect VDDO to 1, VSS to 8 and VDDI to 16. |
| [74LS181](https://www.bitsavers.org/components/ti/_dataBooks/1981_TI_The_TTL_Data_Book_For_Design_Engineers_2ed.pdf#page=529) and [74LS182](https://www.pilianidis.gr/images/sync_products/03-SN74LS182N/SN74LS182N.pdf) | The 181 uses TI’s active-high data convention, with active-low carries and X/Y outputs. Its A=B terminal on 14 is open collector. The 182 uses active-low generate and propagate signals and active-high carries. |
| [74LS385](https://bitsavers.trailing-edge.com/components/ti/_dataBooks/1981_TI_1981_Supplement_to_The_TTL_Data_Book_for_Design_Engineers_2ed.pdf#page=71) | The four sum outputs are 2, 9, 12 and 19. Pads 13–18 are inputs. High on a channel’s SUB selects subtraction. Pad 1 clocks on a rising edge. Low on 11 clears asynchronously. |
| [74LS56 and 74LS57](https://pccomponents.com/datasheets/TEX74LS56.PDF) | Both counters clock on falling edges. Connecting QA (3) to CLKB (1) gives a divide ratio of 50 on the 56 or 60 on the 57 at QC (8). High on 6 clears the counters. |

These 38 entries retain existing wire positions in both styles. 74HC36 is unchanged pending a manufacturer reference.

### KiCad decoders and display drivers

**Check older 74xx_IEEE:74LS49 designs before ordering a board.** The previous drawing used pad 4 twice. [TI’s pinout](https://www.ti.com/lit/ds/symlink/sn74ls47.pdf#page=1) assigns blanking to pad 3 and D to pad 4. Both wire positions are unchanged. Existing documents retain their embedded symbols. When replacing one, check the two nets separately against the schematic and the PCB.

| Devices | Connection checks |
| --- | --- |
| [7446, 7447, 7448 and 74LS49](https://www.ti.com/lit/ds/symlink/sn74ls47.pdf#page=2), [74246 through 74249](https://www.bitsavers.org/components/ti/_dataBooks/1981_TI_The_TTL_Data_Book_For_Design_Engineers_2ed.pdf#page=608) | The 16-pin drivers share bidirectional BI/RBO on 4. The 46 and 47 families sink current for an active segment. The 48 and 49 families have active-high segments. Only the 48 family has internal segment pull-ups. |
| [74147, 74148](https://www.ti.com/lit/ds/symlink/sn74ls148.pdf) and [74LS348](https://www.ti.com/lit/ds/symlink/sn74ls348.pdf) | The 147 encodes zero when no input is asserted. Pad 15 is unused. On the 148 and 348, pad 10 is input zero. Only the 348 places A0–A2 in a high-impedance state. GS and EO remain driven. |
| [4514 and 4515](https://www.ti.com/lit/ds/symlink/cd4514b.pdf), [4555 and 4556](https://www.ti.com/lit/ds/symlink/cd4555b.pdf) | Pin 23 inhibits both 451x decoders when high. The 4514 and 4555 select a high output. The 4515 and 4556 select a low output. |
| [MM74C923](https://www.sigmaelectronica.net/manuals/74C923.pdf#page=8) | X1–X4 are open-drain scan outputs. The five Y inputs read the rows. A is the least significant output bit. OE controls data A–E independently of DA. |

**Check the address wires on 74xx_IEEE:74LS239.** The [Semi Processes SP74SC239 diagram and truth table](https://www.datasheetarchive.com/datasheet/SP74SC239N/Semi-Processes?term=sp74sc239&version=1) explicitly identify a pin-compatible device. Pads 2 and 14 have weight 1. Pads 3 and 13 have weight 2. The old labels reversed these pairs. The compatible device uses CMOS, so its electrical ratings do not apply to the LS part.

The Standard and IEC 60617 drawings preserve wire positions across all 40 entries.

### KiCad latches and registers

**Check older 4099 designs before laying out a board.** The previous symbol omitted Q6 (pad 15). The new symbol places Q6 below Q7 so existing Q7 wires stay on pad 1. Saved designs keep their embedded symbols. Check the net at pad 15 after replacing an older symbol.

| Devices | Connection checks |
| --- | --- |
| [40104](https://semic.cz/%21old/files/pdf_www/40104B_ST.pdf#page=7) and [74LS395](https://www.arcade-museum.com/tech-center/ttl-and-cmos/motorola/395.pdf#page=2) | The 40104 shifts on a rising edge. Low on 1 disconnects its outputs while clocking continues. The 395 shifts on a falling edge. High on 9 releases pads 12–15 while the cascade output on 11 stays connected. |
| [4042](https://www.ti.com/lit/ds/symlink/cd4042b.pdf), [4043 and 4044](https://www.ti.com/lit/ds/symlink/cd4043b.pdf), [4508](https://www.ti.com/lit/ds/symlink/cd4508b.pdf#page=4) | The 4042 follows data while CLK equals POL. The 4043 has active-high S and R, Q1 on 2 and NC on 13. The 4044 has active-low S and R, Q1 on 13 and NC on 2. On the 4508, each bank follows its inputs with strobe high. High on its output disable releases that bank. |
| [4099](https://www.ti.com/lit/ds/symlink/cd4099b.pdf), [74LS256](https://alfter.us/wp-content/uploads/2022/12/74LS256.pdf) and [74LS259](https://www.ti.com/lit/ds/symlink/sn74ls259b.pdf#page=2) | Address bit 0 is the least significant. Low on 4099 pad 4 or LS pad 14 permits a write. The 4099 reset is active high. The LS clear is active low. The 256 selects the same address in two banks. |
| 4174 and 4175 | These imported names have the pinouts of [CD40174B](https://www.ti.com/lit/ds/symlink/cd40174b.pdf) and [CD40175B](https://www.ti.com/lit/ds/symlink/cd40175b.pdf). Keep the original symbol IDs when updating a design. The existing 40174 and 40175 drawings place terminals differently. |
| [74LS75 and 77](https://pccomponents.com/datasheets/MOTSN74LS77.PDF), [74LS375](https://www.ti.com/lit/ds/symlink/sn74ls375.pdf) and [74LS279](https://www.ti.com/lit/ds/symlink/sn74ls279a.pdf) | VCC/GND are 5/12 on the 75, 4/11 on the 77 and 16/8 on the 375. The 77 uses a 14-pad package with NC on 7 and 10. The 279 has two active-low set inputs on units A and C. |
| [74LS170](https://www.arcade-museum.com/tech-center/ttl-and-cmos/motorola/170.pdf) and [74LS670](https://www.ti.com/lit/ds/symlink/sn74ls670.pdf) | The 170 has open collectors and needs pull-ups. The 670 has three-state outputs. Read and write have separate address inputs and active-low enables. |
| [74173](https://www.ti.com/lit/ds/symlink/sn74ls173a.pdf#page=2) and [74LS377 through 379](https://www.ti.com/lit/ds/symlink/sn74ls378.pdf) | All sample on a rising edge. On the 173, both data enables must be low to load. Either output control high releases the bus independently. The 377–379 use pad 1 to enable loading. |
| [74LS298](https://www.ti.com/lit/ds/symlink/sn74ls298.pdf), [74LS398 and 399](https://panda-bg.com/resources/prod_225_525-001398-ttl-74ls398-motorola.pdf#page=2) | The 298 captures the selected word on a falling edge. The 398 and 399 capture on a rising edge. Only the 398 exposes complements. All three drive continuously. |

### KiCad octal line drivers and the 40245

| Devices | Connection checks |
| --- | --- |
| [74LS240, 241 and 244](https://www.ti.com/lit/ds/symlink/sn74ls241.pdf#page=13) | Pin 1 controls the first four channels and enables them when low. Pin 19 enables the other four when low on the 240 and 244, and when high on the 241. Only the 240 inverts. |
| [74HC240](https://www.ti.com/lit/ds/symlink/sn74hc240.pdf#page=9), [74HC244](https://www.ti.com/lit/ds/symlink/sn74hc244.pdf#page=15) and HCT, AHC and AHCT variants | Each bank has an active-low enable. The 240 outputs now show inversion. The 244 preserves polarity. Channel numbers follow the TI diagrams, including the second bank where 2A1 is pad 11 and 2Y1 is pad 9. |
| [HEF40240B](https://media.digikey.com/pdf/Data%20Sheets/NXP%20PDFs/HEF40240B.pdf#page=2) and [HEF40244B](https://assets.nexperia.com/documents/data-sheet/HEF40244B.pdf#page=3) | Both have two active-low enables and three-state outputs. The 40240 inverts and uses channels 0 through 3. The 40244 preserves polarity and uses channels 1 through 4. |
| [HEF40245B](https://www.exc.de/files/pdf/HEF40245B.PDF#page=3) | DR (1) and EO (19) are inputs. High on EO releases both buses. With EO low, high on DR selects A to B and low selects B to A. Both ports are bidirectional. |

The split LS symbols place pin 1 on unit A and pin 19 on unit E. These controls apply to A through D and E through H respectively. Unit I carries the supplies. The two-unit IEEE symbols place one four-channel bank on each unit.

### KiCad bus transceivers

On all 17 transceiver entries in 74xx and 74xx_IEEE, each A or B pin can receive or drive. The KiCad electrical type is bidirectional. The description and IEC drawing identify the output circuit. A diamond with a bar indicates an open-collector driver, which needs a pull-up to produce a high level. A downward triangle indicates a three-state driver. A bubble on the B side means data inverts in either direction.

| Devices | Controls and data paths |
| --- | --- |
| [74LS242](https://www.sm0vpo.com/_pdf/74_TTL/sn74ls242rev5.pdf#page=1) and [74LS243](https://www.ti.com/lit/ds/symlink/sn74ls243.pdf#page=1) | Low on 1 enables A to B. High on 13 enables B to A. Pads 3–6 pair with 11–8. Leave 2 and 12 open. Only the 242 inverts. |
| [74LS620 through 74LS623](https://bitsavers.trailing-edge.com/components/ti/_dataBooks/1981_TI_1981_Supplement_to_The_TTL_Data_Book_for_Design_Engineers_2ed.pdf#page=143) | High on 1 enables A to B. Low on 19 enables B to A. Both directions can operate together. The 620 and 622 invert. The 621 and 622 use open collectors on both ports. |
| [74LS245](https://www.ti.com/lit/ds/symlink/sn74ls245.pdf#page=9), [74HC245](https://www.ti.com/lit/ds/symlink/sn74hc245.pdf#page=9) | Low on 19 enables the device. High on DIR (1) selects A to B and low selects B to A. Both ports use non-inverting three-state drivers. |
| [74LS638 and 74LS639](https://pulsar-cad.com/datasheets/41/04/00000000441.pdf#page=1) | Same direction and gate logic as the 245. The A drivers are open collector and the B drivers are three-state. Only the 638 inverts. |
| [74LS640, 641, 642 and 645](https://www.ti.com/lit/ds/symlink/sn74ls645.pdf#page=1) | Check older designs for inherited 62x labels. These four use DIR and a single active-low gate like the 245. The 640 and 642 invert. The 641 and 642 use open collectors on both ports. |

The octal parts pair pads 2–9 with 18–11. The channel numbers now start at 1. In both styles the package pads and wire endpoints are unchanged.

### KiCad buffers and level translators

The 21 entries in 4xxx_IEEE, 74xx and 74xx_IEEE keep the same external wire positions in both styles. When updating a design, check the supply names, channel numbering and enable groups against the pin numbers below.

| Devices | Connection checks |
| --- | --- |
| [4009](https://www.sycelectronica.com.ar/semiconductores/CD4009.pdf#page=1) and [4010](https://www.ti.com/lit/ds/symlink/cd4010b-q1.pdf#page=1) | VCC on 1, VSS on 8, VDD on 16. Leave 13 open. The 4009 inverts. The 4010 preserves polarity. |
| [4049 and 4050](https://www.ti.com/lit/ds/symlink/cd4049ub.pdf#page=3) | VCC on 1, VSS on 8. Leave both 13 and 16 open. The 4049 inverts. The 4050 preserves polarity. |
| [4502](https://www.ti.com/lit/ds/symlink/cd4502b.pdf#page=1) | A high on DIS (4) disconnects all six outputs. With DIS low, a high on INH (12) drives all outputs low. With both controls low, the six channels invert. |
| [4504](https://www.ti.com/lit/ds/symlink/cd4504b.pdf#page=1) | Pin 13 selects the input threshold. High selects TTL and low selects CMOS. VCC (1) supplies the input side and VDD (16) supplies the outputs. |
| [74LS365 through 74LS368](https://www.ti.com/lit/ds/symlink/sn74ls368a.pdf#page=3) | On 365 and 366, pins 1 and 15 must both be low. On 367 and 368, pin 1 enables the first four channels and pin 15 enables the other two, each active low. The 366 and 368 invert. |
| [74LS540 and 74LS541](https://www.ti.com/lit/ds/symlink/sn74ls540.pdf#page=1) and [541 CMOS variants](https://www.ti.com/lit/ds/symlink/sn74ahc541.pdf#page=3) | Pins 1 and 19 must both be low. Channels 1 through 8 connect inputs 2 through 9 to outputs 18 through 11 in descending order. Only the 540 inverts. |

### KiCad IEEE octal bus drivers

**Review existing 74LS468 wiring before replacing a symbol or generating a board.** The previous 74xx_IEEE entry used incorrect pad numbers in both banks. Saved TSM files keep their embedded symbols. Check the net at each pad against the [TI package drawing](https://www.tedss.com/DataSheets/2028/2028022129.pdf#page=1) and [logic diagrams](https://www.tedss.com/DataSheets/2028/2028022129.pdf#page=2).

| 74LS468 group | Previous pads in drawing order | Correct pads in drawing order |
| --- | --- | --- |
| Unit 1 inputs | 2, 4, 6, 8 | 2, 4, 6, 8 |
| Unit 1 outputs | 18, 16, 14, 12 | 3, 5, 7, 9 |
| Unit 2 inputs | 11, 13, 15, 17 | 12, 14, 16, 18 |
| Unit 2 outputs | 9, 7, 5, 3 | 11, 13, 15, 17 |

On the 74LS467 and 74LS468, pin 1 enables the first four channels and pin 19 enables the other four. On the 74LS465 and 74LS466 both controls must be low to drive any output. These last two entries incorrectly classified all eight A inputs as three-state drivers. Only the Y pins can drive the bus. The 466 and 468 invert their data.

### KiCad multiplexers and select gates

Both drawing styles preserve wire endpoints on 22 entries in 4xxx_IEEE, 74xx and 74xx_IEEE. The IEC select bracket starts with bit 0, the least significant address bit. Input numbers refer to the selected address. A bubble marks inversion and a small downward triangle marks a three-state driver.

| Entries | Wiring and logic checks |
| --- | --- |
| [4019](https://www.ti.com/lit/ds/symlink/cd4019b.pdf#page=1) | Ka on 9 passes A and Kb on 14 passes B. With both high each channel computes A OR B. Both low gives zero. The manufacturer labels the channels 1 through 4. A1 and B1 stay on 6 and 7. |
| [4512](https://www.ti.com/lit/ds/symlink/cd4512b.pdf#page=1) | With DIS low, raising INH on 10 forces output 14 low. Raising DIS on 15 puts 14 in high impedance regardless of INH. The IEC view shows this control as an active-low enable. Select inputs 11, 12 and 13 carry weights 1, 2 and 4. |
| [4539](https://sm0vpo.com/_pdf/CD/CD_4539.pdf#page=2) | The two units share address pins 14 and 2. A high level on 1 or 15 forces the corresponding output on 7 or 9 low. |
| [74151 and 74LS151](https://www.ti.com/lit/ds/symlink/sn74ls151.pdf#page=1), [74251 and 74LS251](https://www.ti.com/lit/ds/symlink/sn74ls251.pdf#page=1) | Address bits run from 11 to 9. Pin 5 follows the selected data and 6 inverts it. High on 7 drives 5 low and 6 high on a 151 and releases both outputs on a 251. The 74151 library entry follows TI's 151A pinout. |
| [74LS152](https://bitsavers.trailing-edge.com/components/fairchild/_dataBooks/1978_Fairchild_TTL_Data_Book.pdf#page=280) | Pin 6 is the only output and inverts the selected input. No enable is present. Fairchild specifies a 14-lead flatpack. No matching footprint was verified, so this entry has no suggested footprint. |
| [74153 and 74LS153](https://www.ti.com/lit/ds/symlink/sn74ls153.pdf#page=1), [74253 and 74LS253](https://www.ti.com/lit/ds/symlink/sn74ls253.pdf#page=1), [74LS352](https://bitsavers.trailing-edge.com/components/fairchild/_dataBooks/1978_Fairchild_TTL_Data_Book.pdf#page=457), [74LS353](https://bitsavers.trailing-edge.com/components/fairchild/_dataBooks/1978_Fairchild_TTL_Data_Book.pdf#page=460) | Pins 14 and 2 select the address. Pins 1 and 15 control outputs 7 and 9 independently. The 153 drives low when disabled and the inverting 352 drives high. The 253 and inverting 353 release their outputs. |
| [74157 and 74158](https://www.ti.com/lit/ds/symlink/sn74ls158.pdf#page=1), [74LS257](https://bitsavers.trailing-edge.com/components/fairchild/_dataBooks/1978_Fairchild_TTL_Data_Book.pdf#page=413), [74LS258](https://bitsavers.trailing-edge.com/components/fairchild/_dataBooks/1978_Fairchild_TTL_Data_Book.pdf#page=417) | Pin 1 low selects the first input in each pair. The 158 and 258 invert. Pin 15 high releases the 257 and 258 outputs. TI calls pads 9 to 11 channel 3 and 12 to 14 channel 4. Fairchild calls those same groups d and c on the 257 and 258. Each group retains its inputs and output. |

### KiCad adders, parity and comparators

Both styles keep the original wire endpoints for 23 entries across 4xxx_IEEE, 74xx and 74xx_IEEE. The IEC drawings number bits from zero by weight. Check the physical pad and manufacturer signal when switching families.

| Entries | Wiring and logic checks |
| --- | --- |
| [4008](https://www.onsemi.com/download/data-sheet/pdf/mc14008b-d.pdf#page=1) | The pin-compatible MC14008B names its inputs A1 to A4 and B1 to B4. The old names were zero-based. The low bit still enters at 7 and 6. Carry enters at 9 and leaves at 14. |
| [7483 and 74LS83](https://bitsavers.trailing-edge.com/components/fairchild/_dataBooks/1978_Fairchild_TTL_Data_Book.pdf#page=181), [74LS283](https://www.ti.com/lit/ds/symlink/sn74ls283.pdf#page=1) | The 83 entries match Fairchild's 83A pinout. Supply and ground occupy 5 and 12, carry enters at 13 and leaves at 14. The 283 instead uses 16 and 8 for power, 7 and 9 for carry. |
| [74LS280](https://www.ti.com/lit/ds/symlink/sn74ls280.pdf#page=1) | For an even count of high inputs, 5 is high. For an odd count, 6 is high. The IEEE entry had an overbar on ODD and omitted unused pad 3. |
| [4585](https://www.ti.com/lit/ds/symlink/cd4585b.pdf#page=1), [7485 and 74LS85](https://www.ti.com/lit/ds/symlink/sn74ls85.pdf#page=1), [74HC85 and 74HCT85](https://www.ti.com/lit/ds/symlink/cd74hc85.pdf#page=3) | Cascade inputs for less, equal and greater occupy 5, 6 and 4 on the 4585 and 2, 3 and 4 on the 74 series. For a single stage drive only the equality input high. The 74xx layout keeps the cascade inputs on the right, above the outputs. |
| [74LS682 through 74LS689](https://sapr.asvcorp.ru/datasheets/55/04/00000000455.pdf#page=1) | Odd suffixes use open collectors and need external pull-ups on their outputs. The internal 20 kΩ pull-ups on the 682 and 683 are on Q inputs. On 686 and 687, pin 2 enables equality and 23 enables greater-than. Pads 7 and 19 are unused. On 688 and 689, pin 1 enables equality on 19. Corrected its direction in the IEEE library. |
| [74HC688 and 74HCT688](https://www.ti.com/lit/ds/symlink/cd54hc688.pdf#page=3) | These entries use TI's E, A, B and Y names independently of the LS parent. E and Y are active low. The IEC view shows the two operands as P and Q. |

### KiCad counter variants and output drivers

On 2026-12-25 TIARA revised 26 entries in 4xxx_IEEE, 74xx_IEEE and 74xx. Existing pad numbers and wire endpoints are unchanged. Recheck electrical rules on buses that use these symbols. The two drawing styles now use the same output types.

| Library entries | What to check |
| --- | --- |
| 4xxx_IEEE [4160 through 4163 and 40160 through 40163](https://www.ti.com/lit/ds/symlink/cd40160b.pdf#page=1) | The short names are KiCad library keys. Their explicit 4016x aliases and pin assignments identify the CD4016xB family used here. The 160 and 162 count to 9, the 161 and 163 to 15. Pin 1 clears directly on the 160 and 161 and on the next rising clock on the 162 and 163. |
| 4xxx_IEEE [40192 and 40193](https://www.ti.com/lit/ds/symlink/cd40193b.pdf#page=1) | The 192 counts in BCD and the 193 in binary. Clock 5 increments and 4 decrements. Preset enable 11, carry 12 and borrow 13 are active low. |
| 74xx_IEEE [74LS160 through 163](https://www.ti.com/lit/ds/symlink/sn74ls161a.pdf#page=1), [190 and 191](https://www.ti.com/lit/ds/symlink/sn74ls191.pdf#page=1), [192 and 193](https://www.ti.com/lit/ds/symlink/sn74ls193.pdf#page=1) | Each drawing identifies the actual modulus. The 160 series also distinguishes direct from synchronous clear. On 190 and 191, low on 5 selects up. On 192 and 193 the same pad clocks up. |
| 74xx_IEEE [74LS168 and 169](https://susta.cz/fel/74/pdf/sn_74168.pdf#page=1), [668 and 669](https://www.ti.com/lit/ds/symlink/sn54ls669.pdf#page=1) | Both enable pins must be low to count. The old drawings repeated the parallel enable on pin 10. Pin 7 is parallel enable and 10 is the separate trickle enable that also qualifies carry. The 168 and 668 count in BCD. |
| 74xx_IEEE [74LS590 and 591](https://www.ti.com/lit/ds/symlink/sn74ls590.pdf#page=1) | Eight registered data outputs are three-state on the 590 and open-collector on the 591. Pin 9 remains a driven carry output. Pin 10 is an asynchronous active-low clear. Only pins 11 and 13 are clocks. |
| 74xx [74469](https://www.zpag.net/Electroniques/Datasheet/Sn74LS469NS.pdf#page=1) | The generic library key is retained. The pin map and narrow DIP filter follow National Semiconductor's DM74LS469, with a 7.62 mm row spacing. Pin 11 low selects up, high selects down. Load, output enable, carry input and carry output are active low. |
| 74xx [74LV8154](https://www.ti.com/lit/ds/symlink/sn74lv8154.pdf#page=3) | CLKA and CLKB advance the two 16-bit counters. RCLK captures their values and four active-low byte selects control the shared three-state bus. Y0 through Y7 occupy 19 through 12. Pin 8 remains driven. |

### KiCad IEEE presettable counters

On 2026-12-25 TIARA updated the `74xx_IEEE` [74176](https://bitsavers.trailing-edge.com/components/fairchild/_dataBooks/1978_Fairchild_TTL_Data_Book.pdf#page=339), [74196](https://bitsavers.trailing-edge.com/components/fairchild/_dataBooks/1978_Fairchild_TTL_Data_Book.pdf#page=382) and [74LS197](https://bitsavers.trailing-edge.com/components/fairchild/_dataBooks/1978_Fairchild_TTL_Data_Book.pdf#page=386). Both styles retain all 14 original connection positions. The falling edge at 8 drives the divide-by-two section. Clock 6 drives a divide-by-five section on the decade parts or a divide-by-eight section on the binary 74LS197. Connect Q0 on 5 to clock 6 to cascade the sections. Parallel load on 1 and master reset on 13 are asynchronous and active low.

The 74LS197 now has its own drawing. The original parent 74LS177 remains unverified. The [Fairchild 74177 diagram](https://bitsavers.trailing-edge.com/components/fairchild/_dataBooks/1978_Fairchild_TTL_Data_Book.pdf#page=343) covers the standard TTL version only.

### KiCad 74xx presettable counters and registered outputs

On 2026-12-25 TIARA revised eighteen entries in `74xx`. The IEC style distinguishes decade counters (CTR DIV10) from four-bit binary counters (CTR4). Both styles preserve every original wire endpoint. Footprint filters cover the listed package families with matching pad numbers. Check the suffix on the orderable part before choosing a footprint.

| Devices | Clock, load and output behavior |
| --- | --- |
| [74LS160 through 74LS163](https://www.ti.com/lit/ds/symlink/sn74ls161a.pdf#page=1) | TI's LS-A family diagrams show a rising clock on 2 and synchronous parallel load on 9. The 160 and 161 have direct clear (R). The 162 and 163 clear on the clock (SR). The 160 and 162 count to nine. |
| [74LS168 and 74LS169](https://susta.cz/fel/74/pdf/sn_74168.pdf#page=1) | High on 1 selects up. Enables 7 and 10 and terminal count 15 are active low. The Motorola diagram covers the decade 168 and binary 169. |
| [74LS190 and 74LS191](https://www.ti.com/lit/ds/symlink/sn74ls191.pdf#page=1) | Low on 5 selects up. Terminal count on 12 and active-low ripple clock on 13 are distinct. The 190 counts in BCD and the 191 in binary. |
| [74LS192 and 74LS193](https://www.ti.com/lit/ds/symlink/sn74ls193.pdf#page=1), [74HC192, 74HC193 and 74HCT193](https://www.ti.com/lit/ds/symlink/cd74hc192.pdf#page=1) | Clock 5 counts up, clock 4 counts down. Hold the other clock high. The HC and HCT 193 entries now inherit the binary LS193 drawing. The HC192 retains the BCD LS192 drawing. |
| [74LS196](https://bitsavers.trailing-edge.com/components/fairchild/_dataBooks/1978_Fairchild_TTL_Data_Book.pdf#page=382) and [74LS197](https://bitsavers.trailing-edge.com/components/fairchild/_dataBooks/1978_Fairchild_TTL_Data_Book.pdf#page=386) | Falling edges on 8 clock the divide-by-two section. Feed Q0 on 5 to clock 6 to cascade the divide-by-five or divide-by-eight section. Both devices use 14 pads. |
| [74HC590](https://assets.nexperia.com/documents/data-sheet/74HC590.pdf#page=4), [74HC590A](https://www.ti.com/lit/ds/symlink/sn74hc590a.pdf#page=1) and [74LS590](https://www.ti.com/lit/ds/symlink/sn74ls590.pdf#page=1) | Rising edges on 11 advance the counter and rising edges on 13 capture its value. Output enable on 14 controls eight three-state outputs. Carry on 9 remains driven. |

### KiCad IEEE CMOS counters

On 2026-12-25 TIARA revised eleven symbols in `4xxx_IEEE`. Both drawings keep the original wire endpoints. The standard view shows signal names with the package numbering used in TI's CD4000B sheets. For binary stages, the IEC view gives the exponent of the bit weight, starting at 0 for Q1. Decoded outputs instead show the actual count.

| Devices | How to read the two styles |
| --- | --- |
| [4017 and 4022](https://www.ti.com/lit/ds/symlink/cd4017b.pdf#page=1) | Input 14 counts on a rising edge with INH low. The old 4022 called it an output. Leave 4022 pads 6 and 9 open. Pad 12 carries out after ten or eight counts respectively. |
| [4018](https://www.ti.com/lit/ds/symlink/cd4018b.pdf#page=1) | The five outputs are complemented. Return the selected output to D for an even divisor. The stage inputs load asynchronously when PE is high. |
| [4020, 4024 and 4040](https://www.ti.com/lit/ds/symlink/cd4020b.pdf#page=1) | Only the 4020 skips Q2 and Q3. The 4040 exposes Q1 through Q12 consecutively. Its old labels followed the 4020, so recheck which stage supplies each frequency. The 4024 has seven stages and unused pads 8, 10 and 13. |
| [4060](https://www.ti.com/lit/ds/symlink/cd4060b.pdf#page=1) | The oscillator drives 9 and its complement on 10. Only 11 is the external clock input. Check existing assignments of 9 and 10 before updating and rerun electrical rules checks. |
| [4029](https://www.ti.com/lit/ds/symlink/cd4029b.pdf#page=1) and [4510](https://www.ti.com/lit/ds/symlink/cd4510b.pdf#page=1) | The carry input and output are active low. Pin 9 selects binary or decimal on the 4029 and resets the BCD-only 4510. |
| [4518 and 4520](https://www.ti.com/lit/ds/symlink/cd4518b.pdf#page=1) | Each section counts on a rising clock with enable high or on a falling enable with clock low. The 4518 counts in BCD and the 4520 in binary. |

### KiCad IEEE ripple counters

On 2026-12-25 TIARA updated six symbols in `74xx_IEEE`. Both styles retain the existing connection positions. The IEC drawing separates the two clocks and gives each divider its own ratio. Use the falling edge for both sections. Connect QA to CKB when cascading the sections for the full count.

**Check existing boards using 74xx_IEEE 74LS290.** The old drawing assigned both ground and QD to pad 8 and used pad 16 for VCC. Connect GND to 7, QD to 8 and VCC to 14. Check the footprint and nets before updating an existing placement.

| Devices | Package and clock checks |
| --- | --- |
| [74293 and 74LS290](https://www.ti.com/lit/ds/symlink/sn74ls293.pdf#page=1) | CKA and CKB use 10 and 11. Both parts have NC pads 2 and 6. Pads 1 and 3 set the 74LS290 to nine when both are high and are unused on the 74293. |
| [7490, 7492 and 7493](https://www.ti.com/lit/ds/symlink/sn74ls90.pdf#page=1) | The TI A-series pin diagrams show clocks on 14 and 1, VCC on 5 and GND on 10. CKB divides by five, six and eight respectively. The 7492 uses 6 and 7 for reset. |
| [74LS390](https://www.ti.com/lit/ds/symlink/sn74ls390.pdf#page=1) | Independent decade counters use clocks 1 and 4 or 15 and 12. Active-high clears are 2 and 14. Both units share supply pins 8 and 16. |

### KiCad IEEE logic gates and AND-OR-invert devices

On 2026-12-25 we checked 46 gate entries in 4xxx_IEEE, 74xx_IEEE and 74xx. KiCad 10.0.9 exported 320 drawings for 160 units. All 1,668 visible pin ends touch their symbol outlines. Each package has exactly one definition for every pad from 1 through 14 in each style. The 89 package filters matched 273 symbol and footprint pairs by pad number. Confirm package dimensions for the selected order code.

**Review wiring before updating existing instances.** The following changes affect physical pad assignments. The drawing keeps the original connection coordinates.

| Library and device | Connections to check |
| --- | --- |
| 4xxx_IEEE [4002](https://www.ti.com/lit/ds/symlink/cd4002b.pdf), [4012](https://www.ti.com/lit/ds/symlink/cd4012b.pdf), [4072](https://www.ti.com/lit/ds/symlink/cd4072b.pdf) | The last input of the first gate is pad 5. Pad 12 was duplicated and belongs only to the second gate. Pads 6 and 8 are NC on all three devices and the [4082](https://www.ti.com/lit/ds/symlink/cd4082b.pdf). |
| 74xx_IEEE [7401](https://www.ti.com/lit/ds/symlink/sn54ls01.pdf), [7439](https://bitsavers.trailing-edge.com/components/fairchild/_dataBooks/1978_Fairchild_TTL_Data_Book.pdf#page=118) | Outputs are 1, 4, 10 and 13. The open-collector [7403](https://www.ti.com/lit/ds/symlink/sn54ls03.pdf) uses outputs 3, 6, 8 and 11. It has a separate definition to preserve that pinout. |
| 74xx [7454](https://www.ti.com/lit/ds/symlink/sn5454.pdf) | Output Y is 8. Pad 6 is NC. The manufacturer marks pads 11 and 12 NU, so leave both unconnected. The [74LS54N](https://www.ti.com/lit/ds/symlink/sn54ls54.pdf) drives 6 and leaves 8 unconnected. |

The IEC alternatives use & for AND, ≥1 for OR and =1 for two-input exclusive OR. An output bubble indicates inversion. An underlined diamond identifies a sinking open-collector output. The [7406 and 7416](https://www.ti.com/lit/ds/symlink/sn7406.pdf) invert. The [7407 and 7417](https://www.ti.com/lit/ds/symlink/sn7407.pdf) preserve polarity. The 06 and 07 have a minimum output breakdown voltage of 30 V, the 16 and 17 of 15 V.

- The [4068](https://www.ti.com/lit/ds/symlink/cd4068b.pdf) and [4078](https://www.ti.com/lit/ds/symlink/cd4078b.pdf) have both polarities. Pad 1 is the true output and 13 its complement. Pads 6 and 8 are NC.
- All six [7404](https://www.ti.com/lit/ds/symlink/sn7404.pdf) inverters drive their even-numbered signal pads. The [7408](https://www.ti.com/lit/ds/symlink/sn74ls08.pdf) drives 3, 6, 8 and 11. The second through fourth outputs were previously inputs.
- The [7412](https://bitsavers.trailing-edge.com/components/fairchild/_dataBooks/1978_Fairchild_TTL_Data_Book.pdf#page=98) and [7422](https://bitsavers.trailing-edge.com/components/fairchild/_dataBooks/1978_Fairchild_TTL_Data_Book.pdf#page=106) use open collectors. The [7420](https://www.ti.com/lit/ds/symlink/sn74ls20.pdf), [7421](https://bitsavers.trailing-edge.com/components/fairchild/_dataBooks/1978_Fairchild_TTL_Data_Book.pdf#page=105) and 7422 leave 3 and 11 unconnected. The [7430](https://www.ti.com/lit/ds/symlink/sn74ls30.pdf) leaves 9, 10 and 13 unconnected.
- The [74LS51](https://www.ti.com/lit/ds/symlink/sn74ls51.pdf) combines two three-input terms on 8 and two two-input terms on 6. The [74LS55](https://unicornelectronics.com/ftp/Data%20Sheets/74ls55.pdf) combines two four-input terms on 8. The desktop tests check which physical pins fall in each AND compartment on the saved IEC drawing.

### KiCad IEEE registers and 74xx storage

On 2026-12-25 we checked 37 entries in 4xxx_IEEE, 74xx_IEEE and 74xx. KiCad 10.0.9 exported 76 drawings for 38 units. All 1,314 visible pin ends touch their symbol outlines. The 97 package filters matched 245 symbol and footprint pairs with identical pad numbers. Verify the case dimensions against the order code before layout.

**Check existing connections to pad 7 of the IEEE 74LS194 and 74LS195.** Both definitions previously declared a power input there. The 194 uses it for left-shift data and the 195 uses it for the fourth parallel input. The pad coordinates are unchanged. Both devices take power on 16 and 8.

| IEEE library entry | Manufacturer evidence and drawing convention |
| --- | --- |
| [4013](https://www.ti.com/lit/ds/symlink/cd4013b.pdf) | The second section drives 12 and 13. Both sections share 7 and 14. Set and reset are active high. |
| [40174](https://www.ti.com/lit/ds/symlink/cd40174b.pdf), [40175](https://www.ti.com/lit/ds/symlink/cd40175b.pdf) | Both use active-low clear on 1 and rising-edge clock on 9. Signal numbers follow TI's one-based channel numbers. The 175 has complementary outputs on 3, 6, 11 and 14. |
| [4021](https://www.ti.com/lit/ds/symlink/cd4021b.pdf) | Parallel load, clock and serial data on 9, 10 and 11 are inputs. High on 9 loads asynchronously. |
| [74164](https://www.ti.com/lit/ds/symlink/sn74ls164.pdf), [7491](https://www.ti.com/lit/ds/symlink/sn54ls91.pdf) | Both AND the serial inputs. The 7491 drawing uses the SN7491A pinout, including no-connects on 1–4 and 6–8. |
| [74165](https://www.ti.com/lit/ds/symlink/sn74ls165a.pdf), [74166](https://www.ti.com/lit/ds/symlink/sn74ls166a.pdf) | The 165 loads immediately and the 166 waits for the rising clock edge. Both drive QH continuously. |
| [7495](https://sm0vpo.com/_pdf/SN/SN_7495a.pdf), [74LS295](https://www.pulsar-cad.com/datasheets/44/03/00000000344.pdf) | The SN7495A uses falling edges on separate shift and load clocks. The LS295B has one falling-edge clock and drives its four outputs when 8 is high. |
| [74LS194](https://www.ti.com/lit/ds/symlink/sn74ls194a.pdf), [74LS195](https://www.ti.com/lit/ds/symlink/sn54ls195a.pdf) | Serial inputs SR and SL on the 194 use 2 and 7. The 195 receives P0–P3 on 4–7 and drives the complement of P3's stored bit on 11. |
| [74LS299](https://www.ti.com/lit/ds/symlink/sn74ls299.pdf), [74LS323](https://www.ti.com/lit/ds/symlink/sn54ls323.pdf) | Ports 4–7 and 13–16 support both directions. The 299 clears immediately on a low level at 9. The 323 samples it at the clock edge, shown with the clock dependency 4R. |

The 74xx library uses zero-based channel numbers. The [LS173](https://www.ti.com/lit/ds/symlink/sn74ls173a.pdf) and [HC/HCT173](https://www.ti.com/lit/ds/symlink/cd74hc173.pdf) separate the output enables from the data enables. The [LS174](https://www.ti.com/lit/ds/symlink/sn74ls174.pdf) and [LS175](https://www.ti.com/lit/ds/symlink/sn74ls175.pdf) clear with 1 low. The [273](https://www.ti.com/lit/ds/symlink/sn74ls273.pdf) has ordinary outputs. The [373](https://www.ti.com/lit/ds/symlink/sn74ls373.pdf) and [573](https://www.futurlec.com/Datasheet/74ls/74LS573.pdf) are transparent while 11 is high. The [374](https://www.ti.com/lit/ds/symlink/sn74ls374.pdf) and [574](https://www.sycelectronica.com.ar/semiconductores/74LS574.pdf) sample on its rising edge. The 573 and 574 place all eight data inputs together on 2–9. The other octal devices interleave inputs and outputs. The Datasheet field on every derivative links to its own family.

### KiCad shift registers and octal storage

On 2026-12-25 we checked 26 entries in 4xxx, 4xxx_IEEE and 74xx. KiCad 10.0.9 exported 54 Standard and IEC drawings across 27 units. All 58 package filters matched installed footprints. All 150 symbol and footprint pairs had identical pad numbers. This comparison checks numbering only. Confirm the package dimensions for the exact order code.

The rectangular alternatives follow the shift register examples in DIN EN 60617-12 section 49. SRG gives the stage count. A number after D identifies the data bit. A number before D identifies a control dependency. Parallel outputs on the dual 4015 use zero-based indices in the drawing and retain the original one-based Q names in the pin list.

| Device | Pin and function checks |
| --- | --- |
| [4006](https://www.ti.com/lit/ds/symlink/cd4006b-mil.pdf) | **Pad 2 was missing.** It supplies the delayed output of the first four stages. Pad 13 is the direct tap. Pads 10 and 11 are the four-stage taps of sections 3 and 2, respectively. Shifting occurs on falling edges. |
| [4014](https://www.ti.com/lit/ds/symlink/cd4014b.pdf), [4021](https://www.ti.com/lit/ds/symlink/cd4021b.pdf), [4015](https://www.ti.com/lit/ds/symlink/cd4015b.pdf) | High on 9 selects synchronous load on the 4014 and asynchronous load on the 4021. The 4015 has separate clocks on 9 and 1 and active-high resets on 6 and 14. |
| [40194](https://www.ti.com/lit/ds/symlink/cd40194b.pdf), [LS194](https://www.ti.com/lit/ds/symlink/sn74ls194a.pdf), [LS299](https://www.ti.com/lit/ds/symlink/sn74ls299.pdf) | Modes 0 through 3 select hold, right shift, left shift and parallel load. The LS299 has bidirectional data on pads 4–7 and 13–16. Serial outputs 8 and 17 remain outputs. |
| [40373](https://www.mouser.com/datasheet/2/302/HEF40373B_CNV_3-188717.pdf), [40374](https://standby-shop.eu/media/products/34f72e55fa8c58962cb263b1c6303d17/attachments/de/40374-philips.PDF) | Pad 1 enables the three-state outputs when low. High on 11 opens the 373 latch. A rising edge on 11 clocks the 374. |
| [LS91](https://www.ti.com/lit/ds/symlink/sn54ls91.pdf), [HC164](https://www.ti.com/lit/ds/symlink/sn74hc164.pdf), [HCT164](https://assets.nexperia.com/documents/data-sheet/74HC_HCT164.pdf) | Both serial inputs must be high to shift in a one. LS91 pins 1–4 and 6–8 are hidden no-connects. |
| [LS165](https://www.ti.com/lit/ds/symlink/sn74ls165a.pdf), [HC165](https://www.ti.com/lit/ds/symlink/sn74hc165.pdf), [LS166](https://www.ti.com/lit/ds/symlink/sn74ls166a.pdf) | Low on 165 pad 1 loads immediately. Low on 166 pad 15 selects load at the next rising clock edge. A high level on the inhibit pin stops shifting. |
| [LS95](https://makerselectronics.com/wp-content/uploads/2018/07/7495.pdf), [LS295](https://www.pulsar-cad.com/datasheets/44/03/00000000344.pdf), [LS195](https://www.ti.com/lit/ds/symlink/sn54ls195a.pdf) | The 95 uses falling edges on 9 for serial shift or 8 for parallel load. The 295 uses one falling-edge clock on 9 and an active-high output enable on 8. The 195 has J and inverted K inputs on 2 and 3. |
| [HEF4094B](https://assets.nexperia.com/documents/data-sheet/HEF4094B.pdf), [HC594](https://www.ti.com/lit/ds/symlink/sn74hc594.pdf) | The 4094B storage latch is transparent while STR is high. Its two cascade outputs switch on opposite clock edges. The 594 has separate clears for the shift and storage registers. |
| [HC595](https://www.ti.com/lit/ds/symlink/sn74hc595.pdf), [HCT595](https://www.ti.com/lit/ds/symlink/sn74hct595.pdf), [AHC595](https://www.ti.com/lit/ds/symlink/sn74ahc595.pdf), [AHCT595](https://www.ti.com/lit/ds/symlink/sn74ahct595.pdf), [LS595 and LS596](https://www.ti.com/lit/ds/symlink/sn74ls595.pdf) | The 595 parts have three-state parallel outputs. The LS596 has open-collector parallel outputs and its own definition. Both TTL parts have a conventional serial output on 9. |

The 74HC596 and 74HCT596 remain unchanged. Their linked 595 datasheet does not establish those part numbers. The joint LS595 and LS596 sheet covers the TTL devices.

### KiCad counters and configurable gates

On 2026-12-25 we checked 26 entries, including eight inherited definitions. KiCad 10.0.9 exported 68 drawings for 34 units. The IEC alternatives follow DIN EN 60617-12 sections 36, 48 and 49. Counter stage numbers on IEC drawings give the binary exponent, starting at zero. For example, CD4020B Q1 is bit 0, Q4 is bit 3 and Q14 is bit 13.

**Check existing wiring before replacing a 74LS293.** It previously inherited the 74LS290 set-to-nine inputs on pads 1 and 3. Both are NC on the 74LS293. Disconnect any wires to these pads. The new definition retains their physical pad numbers and marks them as hidden no-connects. Pads 2 and 6 are NC on both devices.

| Device | Pin and function checks |
| --- | --- |
| [4020 and 4040](https://www.ti.com/lit/ds/symlink/cd4020b.pdf) and [74HC4024](https://assets.nexperia.com/documents/data-sheet/74HC4024.pdf#page=2) | The clock falls to advance the counter. TI labels the first stage Q1 on the CD parts. Nexperia labels the first stage Q0 on the HC part. The 4020 omits the second and third outputs. |
| [4060](https://www.ti.com/lit/ds/symlink/cd4060b.pdf) and [74HC4060](https://www.ti.com/lit/ds/symlink/cd74hc4060.pdf) | Pins 9 and 10 drive the oscillator network. Pin 10 is inverted. Pin 11 accepts the external clock. Pin 12 resets high. |
| [4029](https://www.ti.com/lit/ds/symlink/cd4029b.pdf) and [4510](https://www.ti.com/lit/ds/symlink/cd4510b.pdf) | Both count on rising edges at 15 with active-low carry input 5 and output 7. Pad 9 selects binary or decade mode on the 4029 and resets the 4510. |
| [4518 and 4520](https://www.ti.com/lit/ds/symlink/cd4518b.pdf) | Count on a rising clock with enable high or on a falling enable with clock low. The falling edge on EN is a second way to clock the counter. The 4518 counts decades and the 4520 counts in binary. |
| [74LS90, 92 and 93](https://www.ti.com/lit/ds/symlink/sn74ls90.pdf), [74LS290 and 293](https://www.ti.com/lit/ds/symlink/sn74ls293.pdf) | All use 14 pads. Connect QA to CKB for a full cycle. The second section divides by 5, 6 or 8. CKA and CKB move from 14 and 1 on the 90 series to 10 and 11 on the 290 series. |
| [74LS390 and 393](https://www.ti.com/lit/ds/symlink/sn74ls393.pdf#page=2) | The 390 provides two independent divide-by-2 and divide-by-5 pairs. The 393 provides two 4-bit binary counters. Clock inputs count falling edges. |

The [desktop tests](../apps/tiara-desktop/src-tauri/src/desktop/parts/tests/kicad_logic/counters.rs) read the IEC selector labels and polarity bubbles after a save and reload. The input combinations run in binary order from 000 to 111 on pads 6, 1 and 3. For the 1G99 the tests use pads 5, 3 and 2 with D low, and check the XOR marker, output type and enable polarity separately.

| Configurable gate | Select low | Select high | Output |
| --- | --- | --- | --- |
| [LVC1G57](https://www.ti.com/lit/ds/symlink/sn74lvc1g57.pdf#page=8), [AUP1G57](https://www.ti.com/lit/ds/symlink/sn74aup1g57.pdf#page=10) | Inverted pad 3 | Pad 1 | Push-pull |
| [LVC1G58](https://assets.nexperia.com/documents/data-sheet/74LVC1G58.pdf#page=3), [AUP1G58](https://www.ti.com/lit/ds/symlink/sn74aup1g58.pdf#page=2) | Pad 3 | Inverted pad 1 | Push-pull |
| [LVC1G97](https://www.ti.com/lit/ds/symlink/sn74lvc1g97.pdf#page=10), [AUP1G97](https://www.ti.com/lit/ds/symlink/sn74aup1g97.pdf#page=2) | Pad 1 | Pad 3 | Push-pull |
| [LVC1G98](https://www.ti.com/lit/ds/symlink/sn74lvc1g98.pdf#page=10), [AUP1G98](https://www.ti.com/lit/ds/symlink/sn74aup1g98.pdf#page=2) | Inverted pad 1 | Inverted pad 3 | Push-pull |
| [LVC1G99](https://www.ti.com/lit/ds/symlink/sn74lvc1g99.pdf#page=2), [AUP1G99](https://www.ti.com/lit/ds/symlink/sn74aup1g99.pdf#page=2) | Pad 2 | Pad 3 | XOR with pad 6, high impedance when pad 1 is high |

### KiCad counters, monostables and code converters

The 2026-12-25 review checked 27 entries in 4xxx, 74xx and 74xGxx. KiCad 10.0.9 exported 48 units in both Standard and IEC 60617 styles. Existing pad numbers, positions and directions remain fixed. The [timing](../apps/tiara-desktop/src-tauri/src/desktop/parts/tests/kicad_logic/timing.rs) and [code converter](../apps/tiara-desktop/src-tauri/src/desktop/parts/tests/kicad_logic/decoders.rs) tests check the saved drawings. The pulse and counter marks follow DIN EN 60617-12 sections 44–48. A 1 beside the pulse identifies a non-retriggerable one-shot.

| Family | What to check when replacing a symbol |
| --- | --- |
| [4017 and 4022](https://www.ti.com/lit/ds/symlink/cd4017b.pdf) | Pad 13 high inhibits counting. Standard shows INH and IEC shows an inverted EN. Pad 14 clocks the ten or eight decoded states. |
| [4047](https://www.ti.com/lit/ds/symlink/cd4047b.pdf) | Pads 1–3 connect the timing network. Pad 6 responds to a falling edge. Pads 8 and 12 respond to rising edges. |
| [4098](https://www.ti.com/lit/ds/symlink/cd4098b.pdf), [4528](https://datasheet.octopart.com/CD4528BCN-Fairchild-datasheet-143503.pdf), [4538](https://assets.nexperia.com/documents/data-sheet/HEF4538B.pdf) | Pads 4 and 12 trigger on a rising edge, 5 and 11 on a falling edge. Pads 3 and 13 reset low. Follow the specific timing network in each sheet. Connect both HEF4538B CEXT pins to ground. |
| [MC14528B](https://www.onsemi.com/download/data-sheet/pdf/mc14528b-d.pdf#page=2) and [CD14538B](https://www.ti.com/lit/ds/symlink/cd14538b.pdf) | The MC14528B has a separate definition because pins 1 and 15 are VSS. The CD14538B labels them Cx and connects both internally to VSS on pin 8. Wire 1, 8 and 15 to ground explicitly. TIARA cannot yet infer bonds between separately placed units (TIARA-s10v.219). |
| [74LS122 and 74LS123](https://www.ti.com/lit/ds/symlink/sn74ls123.pdf), [74HC123 and 74HCT123](https://www.ti.com/lit/ds/symlink/cd74hc123.pdf#page=2), [74AHCT123A](https://www.ti.com/lit/ds/symlink/sn74ahct123a.pdf), [74LVC1G123](https://www.ti.com/lit/ds/symlink/sn74lvc1g123.pdf#page=3), [74LS221](https://www.ti.com/lit/ds/symlink/sn74ls221.pdf) | The timing connections are passive. The LS122 adds NC pads 10 and 12. The single-gate version only exposes Q. The LS221 ignores retriggers during the pulse. |
| [74AHC1G4210](https://assets.nexperia.com/documents/data-sheet/74AHC1G4210.pdf) | X1 drives the oscillator inverter. X2 is its output. Leave X2 open when using an external clock. Q divides the input frequency by 1024. |
| [74LVC1G373](https://www.ti.com/lit/ds/symlink/sn74lvc1g373.pdf) and [74LVC1G374](https://www.ti.com/lit/ds/symlink/sn74lvc1g374.pdf) | The latch passes D while LE is high. The flip-flop samples D on a rising edge. Both use a low enable on 6 and a three-state output on 4. |
| [74LS147 and 74LS148](https://www.ti.com/lit/ds/symlink/sn74ls148.pdf), [74LS348](https://www.ti.com/lit/ds/symlink/sn74ls348.pdf) | The LS147 adds NC pad 15 and has an implicit zero. The LS148 encodes eight inputs into three bits. The LS348 has three-state code outputs and an enable output EO. |
| [74LS154](https://www.alldatasheet.com/html-pdf/51038/FAIRCHILD/74LS154/406/1/74LS154.html), [74LS155 and 74LS156](https://www.ti.com/lit/ds/symlink/sn74ls156.pdf) | LS154 strobes and outputs are active low. The LS155 has push-pull outputs. The LS156 has its own open-collector definition. |
| [74LS247 and 74LS248](https://www.ti.com/lit/ds/symlink/sn74ls247.pdf), [74LS249](https://www.cs.williams.edu/~tom/courses/237/labs/Lab6-74LSDataBook.pdf#page=565) | BI/RBO on pad 4 is bidirectional. The LS247 sinks current for a lit segment. The LS248 drives active-high segments with internal pull-ups. The LS249 has its own active-high open-collector definition. |

**Evidence gaps.** The 74LS121 entry is unchanged. The 74LS246 inherits the 74LS247 drawings and pin changes through its existing alias. Neither counts as verified. The available sheets describe 74121 and 74246. Confirm the exact LS variants before proposing changes upstream.

### KiCad decoders and display drivers

On 2026-12-25 TIARA added IEC alternatives to 19 base symbols. Eight derived entries inherit the drawings. KiCad 10.0.9 exported 62 drawings across 31 units. [Desktop regression tests](../apps/tiara-desktop/src-tauri/src/desktop/parts/tests/kicad_logic/decoders.rs) check enable polarity, latch controls, blanking and segment output roles after reload. The code converter and demultiplexer markings follow DIN EN 60617-12 sections 33 and 36. A triangle pointing down marks a three-state output. An underlined diamond identifies a sinking open collector.

| Device | Drawing and pin checks |
| --- | --- |
| [4056](https://www.ti.com/lit/ds/symlink/cd4056b.pdf#page=2) and [4543](https://www.ti.com/lit/ds/symlink/cd4543b.pdf#page=5) | Pad 1 high lets the BCD data through and low retains the previous code. On the 4056, 6 is the display-frequency input and 7 is VEE. On the 4543, 6 controls phase and 7 blanks the display when high. |
| [CD4033B](https://www.ti.com/lit/ds/symlink/cd4033b.pdf) | The decade counter advances on a rising clock with inhibit low. Low RBI suppresses a leading zero. RBO carries the blanking signal to the next digit. |
| [74LVC1G18](https://www.ti.com/lit/ds/symlink/sn74lvc1g18.pdf) and [74LVC1G19](https://www.ti.com/lit/ds/symlink/sn74lvc1g19.pdf) | Pad 6 is Y0 and 4 is Y1. The 18 passes A to the selected output and releases the other. The 19 and [74AUC1G19](https://www.ti.com/lit/ds/symlink/sn74auc1g19.pdf) pull the selected output low when enabled. |
| [74LVC1G29](https://www.ti.com/lit/ds/symlink/sn74lvc1g29.pdf) and [74LVC1G139](https://www.ti.com/lit/ds/symlink/sn74lvc1g139.pdf) | The 29 selects Y0 for either 00 or 01 on A1 and A0. Codes 10 and 11 select Y1 and Y2. Pad 3 is A0. The 139 decodes all four combinations. |
| [137 and 237](https://www.ti.com/lit/ds/symlink/cd74hc137.pdf#page=2) and [74LS137](https://www.ti.com/lit/ds/symlink/sn54ls137.pdf) | Pad 4 low lets the address through. A high level holds the previous address. Pads 5 and 6 enable decoding when low and high respectively. The 137 selects low and the 237 selects high. |
| [138 and 238](https://www.ti.com/lit/ds/symlink/cd74hc138.pdf), [74LS138](https://www.ti.com/lit/ds/symlink/sn74ls138.pdf) and [CD74AC238](https://www.ti.com/lit/ds/symlink/cd74ac238.pdf) | Enable with 4 and 5 low and 6 high. The 138 selects low and the 238 selects high. Each half of the [74LS139](https://www.ti.com/lit/ds/symlink/sn74ls139a.pdf) has one active-low enable. |
| [74LS42](https://www.ti.com/lit/ds/symlink/sn74ls42.pdf) and [74LS145](https://www.ti.com/lit/ds/symlink/sn74ls145.pdf) | Both have ten active-low decimal outputs. The LS42 uses push-pull outputs. The LS145 uses open collectors. |
| [74LS47, 74LS48 and 74LS49](https://www.ti.com/lit/ds/symlink/sn74ls47.pdf#page=2) | The LS47 uses active-low 15 V open collectors. The LS48 has active-high outputs with internal 2 kΩ pull-ups. Both share the blanking input and ripple-blanking output on pad 4. The LS49 instead uses an input on 3 and active-high open-collector segments. |

TIARA verified 25 entries against the listed manufacturer documents and compared the numbered pad sets of 126 footprint matches. Two inherited variants still lack part-specific evidence. The 74AUC1G18 inherits the 74LVC1G18 signal labels and the 74LS46 inherits the 74LS47 blanking pin. These entries remain outside the verified count. The TI table for the 7446A does not establish a rating for a 74LS46.

### KiCad edge-triggered flip-flops

On 2026-12-25 TIARA added IEC alternatives to 26 KiCad flip-flops across 58 units. KiCad 10.0.9 exported 116 drawings. [Desktop regression tests](../apps/tiara-desktop/src-tauri/src/desktop/parts/tests/kicad_logic/flip_flops.rs) check pad assignments, clock edges, negative inputs and outputs, and pin locations after reload. The IEC control marks follow DIN EN 60617-12 examples 12-42-03 and 12-42-07. The clock labelled C1 controls the inputs labelled 1D or 1J and 1K. S and R act independently of the clock. An inversion circle at the clock identifies a falling edge.

| Device | Drawing and pin checks |
| --- | --- |
| [4013](https://www.ti.com/lit/ds/symlink/cd4013b.pdf) and [4027](https://www.ti.com/lit/ds/symlink/cd4027b.pdf) | The D and JK devices have rising-edge clocks and active-high set and reset. The first 4027 drawing corresponds to TI's second channel. Its clock remains on pad 3. |
| [74LS73A](https://www.ti.com/lit/ds/symlink/sn74ls73a.pdf), [74LS76A](https://www.ti.com/lit/ds/symlink/sn5476.pdf) and [74LS107A](https://www.ti.com/lit/ds/symlink/sn74ls107a.pdf) | Use the LS rows in the combined TI sheets. The LS parts use falling-edge clocks. The LS76 has both preset and clear. The LS73 and LS107 have clear only. The first LS73 drawing retains clock 5 and outputs 9 and 8. |
| [74LS112A](https://www.ti.com/lit/ds/symlink/sn74ls112a.pdf), [74LS113A](https://pulsar-cad.com/datasheets/16/01/000000116.pdf) and [74LS114](https://www.renesas.com/en/document/dst/hd74ls114-non-210) | All use falling edges. The LS113 has preset only. Both LS114 channels use clock 13 and clear 1. Unit B refers to those pads by number. Wire both common controls on A. |
| [74LS109A](https://www.ti.com/lit/ds/symlink/sn74ls109a.pdf) | Rising-edge JK device. K is inverted on pads 3 and 13. Tying J and the physical K input to the same signal gives D operation. |
| [74LS74A](https://www.ti.com/lit/ds/symlink/sn74ls74a.pdf), [74HC74 and 74HCT74](https://assets.nexperia.com/documents/data-sheet/74HC_HCT74.pdf) | Rising-edge D devices with independent active-low preset and clear. The HCT inputs accept TTL levels. |
| [74AUC1G74](https://www.ti.com/lit/ds/symlink/sn74auc1g74.pdf), [74AUP1G74](https://www.ti.com/lit/ds/symlink/sn74aup1g74.pdf) and [74LVC2G74](https://www.ti.com/lit/ds/symlink/sn74lvc2g74.pdf) | These eight-pad drawings each represent one flip-flop. Pad 3 carries the complementary output. The [74LVC1G175](https://www.ti.com/lit/ds/symlink/sn74lvc1g175.pdf) has six pads, with clear on 6 and supply on 5. |
| [1G79](https://www.ti.com/lit/ds/symlink/sn74lvc1g79.pdf), [1G80](https://www.ti.com/lit/ds/symlink/sn74lvc1g80.pdf), [2G79](https://www.ti.com/lit/ds/symlink/sn74lvc2g79.pdf) and [2G80](https://www.ti.com/lit/ds/symlink/sn74lvc2g80.pdf) | All capture on a rising edge. The 80 devices invert the stored output. The [AUP1G79](https://www.ti.com/lit/ds/symlink/sn74aup1g79.pdf) and [AUP1G80](https://www.ti.com/lit/ds/symlink/sn74aup1g80.pdf) drawings use the five-pin layout. The six-pad DRY and DSF packages put NC on 5 and VCC on 6 and require separate symbols. |

The footprint filters matched 22 distinct footprints in the local KiCad 10 installation. All 102 symbol and footprint pairings had the same numbered pad sets. Check physical dimensions and the exact manufacturer suffix before assigning a footprint.

### KiCad bus switches, multiplexers and open collectors

On 2026-12-25 TIARA added IEC alternatives to 33 entries covering 59 units. KiCad 10.0.9 exported 136 drawings. The [desktop tests](../apps/tiara-desktop/src-tauri/src/desktop/parts/tests/kicad_logic/switches.rs) exercise electrical roles, pin names and control polarity after placement and reload. The connection points of existing pads stay fixed. A passive pair describes the two sides of a switch. It does not join those nets.

| Device | Drawing and pin checks |
| --- | --- |
| [14529](https://tvsat.com.pl/PDF/M/mc14529b_mot.pdf) | The two banks share address bits A and B. STX and STY independently enable the X to Z and Y to W paths when high. Both ends of each path can carry a signal in either direction. |
| [4028](https://www.ti.com/lit/ds/symlink/cd4028b.pdf) | The active-high decimal outputs use A as the least significant address bit. |
| [74CBT1G125](https://www.ti.com/lit/ds/symlink/sn74cbt1g125.pdf) and [74CBT1G384](https://www.ti.com/lit/ds/symlink/sn74cbt1g384.pdf) | Both have active-low enables. On the 125, pad 1 enables the path between 2 and 4. On the 384, pad 4 enables the path between 1 and 2. |
| [74LVC1G3157](https://www.ti.com/lit/ds/symlink/sn74lvc1g3157.pdf) and [74LVC2G53](https://www.ti.com/lit/ds/symlink/sn74lvc2g53.pdf) | Low selects B1 on pad 3 or Y1 on pad 7. High selects B2 on pad 1 or Y2 on pad 6. The 2G53 also has INH on pad 2 and ground on both 3 and 4. |
| [74LVC1G66](https://www.ti.com/lit/ds/symlink/sn74lvc1g66.pdf) and [74LVC2G66](https://www.ti.com/lit/ds/symlink/sn74lvc2g66.pdf) | Control high closes each bilateral switch. The standard drawings separate control and signal paths. |
| [74CBTLV3257](https://www.ti.com/lit/ds/symlink/sn74cbtlv3257.pdf) and [74CBTLV3861](https://www.ti.com/lit/ds/symlink/sn74cbtlv3861.pdf) | Four two-way selectors share S and OE on the 3257. Its numbered pads follow the leaded package pinout. The UQFN pinout differs. The 3861 has ten independent paths with a common enable. |
| [74HC4051](https://www.ti.com/lit/ds/symlink/cd74hc4051.pdf) and [CD74HC4067](https://www.ti.com/lit/ds/symlink/cd74hc4067.pdf) | Active-low enables on 6 and 15. The 4067M SOIC and 4067SM SSOP references both resolve to KiCad footprints with pads 1 through 24. |
| [74LS157 and 74LS158](https://www.ti.com/lit/ds/symlink/sn74ls158.pdf) and [74LVC2G157](https://www.ti.com/lit/ds/symlink/sn74lvc2g157.pdf) | The LS158 inverts all four outputs. The third channel uses pads 9 through 11 and the fourth uses 12 through 14. The LVC device provides complementary outputs on 3 and 5. |
| [74LVC1G0832](https://www.ti.com/lit/ds/symlink/sn74lvc1g0832.pdf) and [74LVC1G3208](https://www.ti.com/lit/ds/symlink/sn74lvc1g3208.pdf) | Pads 1 and 3 feed the first stage. Pad 6 feeds the second. The 0832 implements (A AND B) OR C and the 3208 implements (A OR B) AND C. |
| [74LS20](https://www.ti.com/lit/ds/symlink/sn74ls20.pdf), [74LS22](https://unicornelectronics.com/ftp/Data%20Sheets/7422.pdf) and [74LS40](https://www.renesas.com/en/document/dst/hd74ls40-datasheet) | The 14-pin packages include NC pads 3 and 11. The LS22 needs independent drawings because outputs 6 and 8 are open collectors. The LS40 buffer retains the LS20 pin types. |
| [74LS15](https://www.renesas.com/en/document/dst/hd74ls11hd74ls15-datasheet) and [74LS33](https://www.ti.com/lit/ds/symlink/sn74ls33.pdf) | The AND and NOR devices retain open-collector outputs. The IEC drawings include the underlined diamond. |

### KiCad selectors, parity and three-state gates

On 2026-12-25 TIARA added IEC alternatives to 26 KiCad symbols and 25 entries that inherit their drawings. The 51 entries cover 119 units. KiCad 10.0.9 exported 251 drawings, including the existing De Morgan styles of 74LS13, 74LS26 and 74LS38. The [desktop tests](../apps/tiara-desktop/src-tauri/src/desktop/parts/tests/kicad_logic/selectors.rs) check channel assignments, output polarity, enable polarity and electrical roles after save and reload. All eleven assigned footprint references resolved in the local KiCad 10 library with matching pad numbers. Check land dimensions against the intended package before fabrication.

| Device | Drawing and pin checks |
| --- | --- |
| [4051, 4052 and 4053](https://www.ti.com/lit/ds/symlink/cd4051b.pdf#page=3) | MDX marks a bidirectional selector. Pad 6 high disconnects every channel. The 4051 selects one of eight channels and the 4052 shares an address across two banks of four. The 4053 uses three independent inputs. A selects X, B selects Y and C selects Z. The passive switch pins remain separate nets. |
| [4504](https://www.ti.com/lit/ds/symlink/cd4504b.pdf#page=1) | Six non-inverting channels translate from the VCC input domain to the VDD output domain. SELECT on pad 13 chooses TTL inputs when high and CMOS inputs when low. |
| [74LVC1G386](https://www.ti.com/lit/ds/symlink/sn74lvc1g386.pdf) and [74LS136](https://www.ti.com/lit/ds/symlink/sn54ls136.pdf) | The three-input XOR uses the odd-parity mark `2k+1`. Its output is high with one or three asserted inputs. The two-input XOR uses `=1` and an underlined diamond for the open collector. |
| [74LVC1G38](https://www.ti.com/lit/ds/symlink/sn74lvc1g38.pdf) and [74LVC2G38](https://www.ti.com/lit/ds/symlink/sn74lvc2g38.pdf) | The 1G38 output on pad 4 now has the open-collector electrical type used for open drains. The two NAND outputs on the dual device are 7 and 3. |
| [74LS26](https://www.ti.com/lit/ds/symlink/sn74ls26.pdf#page=1) and [74LS38](https://www.ti.com/lit/ds/symlink/sn74ls38.pdf) | Both have open-collector NAND outputs. The 15 V rating belongs to the 26. The 38 has its own description and data sheet. |
| [74LS13](https://cdn.semikey.com/upload/pdfs/ca/5e/ca5eeecf6d6e81b26b17f231d6d47250.pdf#page=3) | The TI drawing reproduced in the Rochester sheet marks 3 and 11 as NC. Both pads are now hidden on the supply unit. The NAND and De Morgan drawings also show hysteresis. |
| [74LVC2G14](https://www.ti.com/lit/ds/symlink/sn74lvc2g14.pdf), [TC7PZ14FU](https://toshiba.semicon-storage.com/info/docget.jsp?did=14431&prodName=TC7PZ14FU) and [74LVC2G17](https://www.ti.com/lit/ds/symlink/sn74lvc2g17.pdf) | The split and combined dual inverters keep channels 1 to 6 and 3 to 4. The 17 is non-inverting. The combined standard drawing now aligns its internal inverters with the terminals. |
| [74AHCV17A](https://assets.nexperia.com/documents/data-sheet/74AHCV17A.pdf), [74HC7014](https://assets.nexperia.com/documents/data-sheet/74HC7014.pdf) and [74LV1T08](https://assets.nexperia.com/documents/data-sheet/74LV1T08.pdf#page=3) | Both hex buffers have Schmitt inputs. The translating AND gate retains B on pad 1 and A on pad 2 for both GV and GW. |
| [NC7SZ125](https://www.onsemi.com/pdf/datasheet/nc7sz125-d.pdf), [125](https://www.ti.com/lit/ds/symlink/sn74lvc1g125.pdf), [126](https://www.ti.com/lit/ds/symlink/sn74lvc1g126.pdf), [240](https://www.ti.com/lit/ds/symlink/sn74lvc2g240.pdf) and [241](https://www.ti.com/lit/ds/symlink/sn74lvc2g241.pdf) | Both NC7SZ125 packages now use three-state outputs. The 125 enables low and the 126 enables high. The 240 inverts the data. The 241 enables its first channel low and its second high. The [AUC241](https://www.ti.com/lit/ds/symlink/sn74auc2g241.pdf) shares these polarities. |

The IEC alternatives use the hysteresis, sinking output and three-state marks from IEC 60617-12 section 09, odd parity from 12-27-07 and selector conventions from 12-36-03 and 12-37-06. The package checks cover the numbered pads in the drawings. Ball grids and extra thermal pads require separate mappings.

### KiCad switches, Schmitt triggers and open outputs

On 2026-12-25 TIARA added IEC 60617 drawings to 22 base symbols and 21 derived entries across [4xxx](kicad/4xxx.kicad_sym), [74xx](kicad/74xx.kicad_sym) and [74xGxx](kicad/74xGxx.kicad_sym). The standard drawing remains first. HEF4093B, 74LS01, 74LS03, 74LS09, 74LS12 and 74LS132 retain De Morgan as the second drawing. The IEC drawing follows the existing choices.

KiCad 10.0.9 exported 349 drawings for 160 units. The [desktop regression](../apps/tiara-desktop/src-tauri/src/desktop/parts/tests/kicad_logic.rs) checks the selected gate, supply labels, electrical types, polarity and wire locations across styles after a TSM save and reload. The gate order stays unchanged. For example, unit B of the [triple buffer](https://www.ti.com/lit/ds/symlink/sn74lvc3g17.pdf#page=3) uses physical channel 3, from pad 6 to pad 2.

| Family | Checks and corrections |
| --- | --- |
| [4016](https://www.ti.com/lit/ds/symlink/cd4016b.pdf) and [4066](https://www.ti.com/lit/ds/symlink/cd4066b.pdf) | The four active-high controls are 13, 5, 6 and 12. Both signal terminals are passive. The IEC switch drawing uses X1 and two bilateral contacts. |
| [40106](https://assets.nexperia.com/documents/data-sheet/HEF40106B.pdf), [HEF4093B](https://assets.nexperia.com/documents/data-sheet/HEF4093B.pdf#page=2) and [74LS132](https://www.ti.com/lit/ds/symlink/sn74ls132.pdf) | The inverter and NAND gates carry the hysteresis qualifier. HEF4093B uses VSS and VDD on pads 7 and 14. The NAND drawings now carry a single hysteresis mark in each style. |
| [74LV14](https://assets.nexperia.com/documents/data-sheet/74LV14.pdf#page=3), [74HC14](https://www.ti.com/lit/ds/symlink/sn74hc14.pdf) and [74LS14](https://www.ti.com/lit/ds/symlink/sn74ls14.pdf) | The 74LV14 standard drawing now shows hysteresis. Its positive rail reads VCC. The CMOS and TTL parts share a pin pattern, but their thresholds differ. |
| [74LS01](https://www.ti.com/lit/ds/symlink/sn5401.pdf#page=1), [74LS03](https://www.ti.com/lit/ds/symlink/sn74ls03.pdf), [74LS09](https://www.ti.com/lit/ds/symlink/sn74ls09.pdf) and [74LS12](https://www.renesas.com/en/document/dst/hd74ls12-datasheet#page=3) | All use open collectors. The 74LS09 De Morgan drawing now retains this type on 3, 6, 8 and 11. The first 74LS12 gate uses inputs 1, 2 and 13 with output 12. |
| [74LS05](https://www.ti.com/lit/ds/symlink/sn74ls05.pdf), [74LS06](https://www.ti.com/lit/ds/symlink/sn74ls06.pdf), [74LS07](https://www.ti.com/lit/ds/symlink/sn74ls07.pdf) and [74LCX07](https://www.st.com/resource/en/datasheet/74lcx07.pdf) | The 05 and 06 invert. The 07 preserves polarity. KiCad uses `open_collector` for both TTL open collectors and CMOS open drains. The underlined diamond denotes a sinking output. The SN74LS07N filter now selects DIP packages. |
| [74LVC1G06](https://www.ti.com/lit/ds/symlink/sn74lvc1g06.pdf#page=3) and [74LVC1G07](https://www.ti.com/lit/ds/symlink/sn74lvc1g07.pdf#page=3) | In the five-pin mapping, pad 1 is NC. The 06 lacked this pad and the 07 exposed it as a free terminal. The [AUC](https://www.ti.com/lit/ds/symlink/sn74auc1g07.pdf) and [AUP](https://www.ti.com/lit/ds/symlink/sn74aup1g06.pdf) entries inherit the correction. Review any existing connections to 1 before replacing these symbols. |
| [74AHC1G14](https://www.ti.com/lit/ds/symlink/sn74ahc1g14.pdf) and [74AHCT1G14](https://www.ti.com/lit/ds/symlink/sn74ahct1g14.pdf) | Each entry links to its own data sheet. AHCT has TTL-compatible inputs. |

The miniature logic drawings cover five-pin singles, six-pin duals and eight-pin triples with numbered pads. Check the actual pin map before selecting a package. A different pad count or a ball grid can require another symbol.

### KiCad 74xx and 74xGxx logic

On 2026-12-23 TIARA added **IEC 60617** to 35 base symbols and 57 derivatives in [74xx](kicad/74xx.kicad_sym) and [74xGxx](kicad/74xGxx.kicad_sym). All 92 keep **Standard** as the default. On 18 designs, including 7400, **De Morgan** remains the second choice and **IEC 60617** is third. The other 74 designs offer IEC as the second choice. The separate IEEE library is unchanged.

The same function references above cover 19 AND, 42 NAND, 14 OR, 33 NOR, 20 two-input XOR, 56 inverter and 9 buffer units. All 47 separate supply units share their rectangle and pins across styles. Single-unit devices retain their visible supply pins. The IEC drawing of 74LVC1GU04DRL and NC7SVU04P5X represents the separate output circle with an inverted pin. Lead lengths meet the new borders, and reference and value positions clear the drawings. Pin numbers, electrical types and wire endpoints stay fixed.

KiCad 10.0.9 exported 559 unit and style combinations. The [desktop regression](../apps/tiara-desktop/src-tauri/src/desktop/parts/tests/kicad_logic.rs) places them, saves them to TSM and checks the restored terminals and body style. The review excludes compound functions, Schmitt inputs, three-state and open-collector or open-drain outputs.

### KiCad 4xxx CMOS logic

On 2026-12-23 TIARA added **IEC 60617** to 18 designs in [4xxx](kicad/4xxx.kicad_sym). Eleven retain their De Morgan drawing as style two. The 72 gate units comprise 7 AND, 9 NAND, 9 OR, 9 NOR, 4 XOR, 4 XNOR, 18 inverter and 12 buffer units. On 4077 the output bubble negates the two-input `=1` function. All 18 supply units are shared across styles.

On 4009 and 4010, keep the separate VCC (1), VSS (8) and VDD (16) connections. On 4049 and 4050, the library calls the two supply pins VCC (1) and VSS (8). The gate marks describe the logic function only. Check the device data sheet for supply voltages and level translation. KiCad 10.0.9 exports and TIARA placement checks covered 225 unit and style combinations. The separate IEEE library, Schmitt inputs and compound functions remain unchanged.

### Resistors, capacitors and inductors

On 2026-12-23 TIARA reviewed 128 symbols covering 281 units. The original drawing remains the default on all 29 changed symbols. The other 99 keep their existing drawings, including the split resistor networks, resistor packs, divider banks and coils.

- [KiCad Device](kicad/Device.kicad_sym) has 24 new **IEC 60617** choices. The 23 US-style designs use the corresponding KiCad drawing with the same wire endpoints. Both potentiometer trim variants show a movable wiper and a separate diagonal adjustment mark with a stop. The reference and value on `R_Small_US` move clear of both bodies.
- [CERN Capacitors](cern/SchLib/Capacitors.kicad_sym) has five new **Alternate** drawings with parallel plates. Pad 1 is positive. Each negative pad keeps its own number and wire endpoint, including pads 0 and 5 and the extra terminals on the three- and four-pad parts. KiCad 10 exports this legacy second style with a `_demorgan` filename suffix.

The resistor checks cover the [basic element](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=502), [adjustment arrow](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=503), [wiper](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=507), [preset stop](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=508) and [separate sense terminals](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=510). Other references cover [capacitors](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=513), [polarity](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=514) and [coils](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=521).

TIARA and KiCad 10.0.9 each rendered 310 unit and style combinations. The [desktop regression](../apps/tiara-desktop/src-tauri/src/desktop/parts/tests/passives.rs) checks both styles of every changed part after placement, save and reload.

## General semiconductor diodes

On 2026-12-23 TIARA added an **IEC 60617** alternative to `1N4001` in [Diode.kicad_sym](kicad/Diode.kicad_sym). All 117 direct descendants and eight indirect descendants inherit it. **Standard** remains the default. The alternative uses an equilateral triangle with its tip on the cathode bar, following [IEC 60617 S00641](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=571). Both styles share pin 1 (K) on the left and pin 2 (A) on the right, with the original 7.62 mm spacing.

TIARA and KiCad 10.0.9 each rendered both styles of all 126 parts. The [desktop regression](../apps/tiara-desktop/src-tauri/src/desktop/parts/tests/diodes.rs) checks the drawing, polarity and wire endpoints after saving and reopening each style. This checks the inherited KiCad pin assignments. Verify the pinout of the physical package against its datasheet.

## Unidirectional breakdown diodes

On 2026-12-23 TIARA added an **IEC 60617** alternative to `ZPYxx` in [Diode.kicad_sym](kicad/Diode.kicad_sym). The family includes 111 Zener symbols, six ESD protection diodes and ten transient voltage suppressors. The bent cathode bar and equilateral triangle follow [IEC 60617 S00646](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=575). The symbol describes unidirectional breakdown. The devices have different applications and ratings.

**Standard** preserves the original body. Both drawings share the original pin pair. TIARA and KiCad 10.0.9 rendered all 254 selections. The [desktop regression](../apps/tiara-desktop/src-tauri/src/desktop/parts/tests/diodes.rs) verifies the bent bar and both leads on reload.

Two catalog corrections accompany the review. The [Nexperia BZV55 series datasheet, table 9](https://assets.nexperia.com/documents/data-sheet/BZV55_SER.pdf#page=6) gives a working voltage of 26.5 to 27.5 V at 2 mA for BZV55B27. Its description now says 27 V. BZV55B2V4 remains 2.4 V. The [PESD5V0L1ULD datasheet link](https://assets.nexperia.com/documents/data-sheet/PESD5V0L1ULD.pdf) now opens without a stray leading quote.

## Transient voltage suppression and ESD protection

On 2026-12-23 TIARA added **IEC 60617** as the second drawing for 191 more symbols in [Diode.kicad_sym](kicad/Diode.kicad_sym). Seven parent drawings cover 118 unidirectional devices, 72 bidirectional devices and one two-line protection array. Five variants inherit through an intermediate parent. **Standard** remains the default. Neither drawing changes the pin names, numbers, positions or electrical types.

| Drawing | Parent symbols | Reference |
| --- | --- | --- |
| Single triangle and bent cathode bar | `SM6T6V8A`, `1.5KExxA`, `TSM24A` | [S00646](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=575) |
| Opposing triangles and a bar bent at both ends | `SD05C-01F`, `1.5KExxCA`, `ESD9B5.0ST5G` | [S00647](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=576) |
| Two bidirectional branches with a common junction | `SM712_SOT23` | Two instances of [S00647](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=576) |

The [TSM24A pin table](https://www.ti.com/lit/ds/symlink/tsm24a.pdf#page=3) identifies pins 1 and 2 as ground and pin 3 as the protected signal. The [SM712 diagram](https://www.littelfuse.com/assetdocs/tvs-diode-array-spa-sm712-datasheet?assetguid=8313a28c-8802-4d47-a2a7-e30b5b1f67d8#page=1) shows pins 1 and 2 on separate branches with pin 3 in common. Its 7 V and 12 V ratings are asymmetric. The drawing shows topology only.

KiCad 10.0.9 exported identical standard SVGs before and after the edit, excluding the generated title. The [desktop regression](../apps/tiara-desktop/src-tauri/src/desktop/parts/tests/suppressors.rs) checks both styles of each device after placement and TSM reload. It also checks the physical pad numbers reached by wires on the two three-pin devices.

## Schottky, switching and trigger diodes

On 2026-12-23 TIARA completed the alternative drawings for [Diode.kicad_sym](kicad/Diode.kicad_sym). All 763 parts now offer **Standard** and **IEC 60617**. The final 53 parent symbols cover 277 Schottky and 42 other parts. **Standard** keeps the original graphics. The alternatives use the original electrical endpoints and support multiple units.

| Family | Reference | Example |
| --- | --- | --- |
| Schottky | [S00636](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=566) applied to [S00641](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=571) | BAT54A has a common anode, BAT54C a common cathode and BAT54S a series junction. |
| Switching and recovery | [S00641](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=571) | BAV756S unit 1 has a common cathode. Unit 2 has a common anode. |
| Zener | [S00646](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=575) | 2BZX84Cxx shares the anode between two Zener diodes. |
| Bidirectional trigger | [S00649](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=578) | DB3 has two opposing triangles. |

The [library test](../apps/tiara-desktop/src-tauri/src/desktop/parts/tests/diode_library.rs) places and reopens both styles for all 820 units. It checks all active pins, including the eight wired pads of IDDD04G65C6. KiCad 10.0.9 exported identical standard graphics for all 820 units before and after the full library review. The comparison excluded the generated SVG title, which contains the filename and timestamp. The original KiCad terminal names and package descriptions have the following corrections.

- On BAV99 the input anode is pad 1, the output cathode is pad 2 and the junction is pad 3. On BAV99S the junctions are pad 6 for diodes 1 and 2 and pad 3 for diodes 3 and 4. The hidden names follow the [Nexperia pin table](https://assets.nexperia.com/documents/data-sheet/BAV99_SER.pdf#page=2).
- [BAT54SDW](https://www.diodes.com/part/view/BAT54SDW) contains two series pairs. [BAT54S](https://www.diodes.com/part/view/BAT54S) uses SOT-23. BAT54SW retains its SOT-323 footprint.

## Bridge rectifiers

On 2026-12-23 TIARA added an **IEC 60617** alternative to each of the 20 parent drawings in [Diode_Bridge.kicad_sym](kicad/Diode_Bridge.kicad_sym). Another 194 parts inherit those drawings. **Standard** remains the default. Both styles use the same terminals.

- The 207 single-phase bridges use [S00895](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=744). The diode inside the diamond points toward the positive DC output. The upper and lower pins are the AC inputs.
- The seven three-phase bridges use six [S00641](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=571) diodes. Each AC input connects to its own pair. A dot marks the connection. Other crossings stay separate.

The [bridge regression](../apps/tiara-desktop/src-tauri/src/desktop/parts/tests/bridges.rs) wires every pad, saves each style and reads the nets back from the TSM file. It checks all nine single-phase pin arrangements, including the reversed AC order on some packages. For example, MB2S uses pads 3 and 4 for positive and negative, while MB8S uses 1 and 2. The comparison covers all 428 placements and 1,726 wire endpoints. KiCad 10.0.9 exported identical standard drawings for all 214 parts after excluding generated SVG titles.

## LEDs and laser diodes

On 2026-12-23 TIARA added **IEC 60617** alternatives for all 64 entries in [LED.kicad_sym](kicad/LED.kicad_sym) and five entries in [Diode_Laser.kicad_sym](kicad/Diode_Laser.kicad_sym). The 51 parents and 18 inherited symbols keep their original **Standard** drawings as the default. These are independent interpretations of the following references.

| Feature | Drawing reference | Example |
| --- | --- | --- |
| Light emission | [S01919](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=1603) | Each segment of HDSP-4830 has two outward arrows. HDSP-4830_2 shows all ten segments at once. |
| Coherent emission | [S00128](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=125) | A crossbar connects the two shafts on the PLT5_450B emitter. The source symbol hides [case pin 2](https://look.ams-osram.com/m/711b74151583f43/original/PLT5-450B.pdf#page=9) as a no-connect. |
| Photodiode | [S01920](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=1604) | In the [PLT5_488 package](https://look.ams-osram.com/m/451ee5087173918f/original/PLT5-488.pdf#page=9), the lower arrows point toward the monitor. Pin 2 is the common cathode. Both styles omit the internal protection Zener shown in the datasheet. |

Addressable LEDs keep their controller blocks and individual supply and data terminals. Cree XHP symbols retain the series or parallel die arrangement, the protection branches and pad 3. The [XHP50.3 layout](https://downloads.cree-led.com/files/ds/x/XLamp-XHP50.3.pdf#page=44) shows why the 12 V midpoint differs from the isolated thermal pad on the 3 V and 6 V versions.

The hidden cathode label for pin 6 changed from `KR` to `KG` on [CLS6B-FKW](https://downloads.cree-led.com/files/ds/h/HB-CLS6B-FKW.pdf#page=9), its derivative [QLS6B-FKW](https://downloads.cree-led.com/files/ds/h/HB-QLS6B-FKW.pdf#page=11) and [QLS6A-FKW](https://downloads.cree-led.com/files/ds/h/HB-QLS6A-FKW.pdf#page=11). Pin 4 remains the red cathode. Both styles use the same corrected names and original pin positions.

The [emitter regression](../apps/tiara-desktop/src-tauri/src/desktop/parts/tests/emitters.rs) checks optical direction, channel assignments and pad identity. The [wiring test helper](../apps/tiara-desktop/src-tauri/src/desktop/parts/tests/wiring.rs) probes 900 wire endpoints across 123 units in two styles after TSM reload. KiCad 10.0.9 reproduced all 123 original standard drawings and all 246 drawings after a native library save, excluding generated SVG titles.

### CERN LEDs and light bars

On 2026-12-23 TIARA added **IEC 60617** drawings to 86 entries in [LEDs & Displays](cern/SchLib/LEDs%20%26%20Displays.kicad_sym). Their 174 units include individual emitters, thermal pads, light bars, arrays and multicolour packages. The alternative uses [S01919](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=1603) for light emission. **Standard** remains the default. Tests wire each of the 413 terminals in both styles and verify the resulting nets after saving and reopening the circuit.

The original drawings and pin numbers are unchanged. Both styles use corrected hidden names for these packages.

| Package | Pad assignments |
| --- | --- |
| [Kingbright L-154A4SUREQBFZGC](https://www.kingbright.com/attachments/file/psearch/000/00/00/L-154A4SUREQBFZGC%28Ver.10A%29.pdf#page=1) | Common cathode 2. Red, blue and green anodes on 1, 3 and 4. |
| [Cree CLV1L-FKB](https://downloads.cree-led.com/files/ds/h/HB-CLV1L-FKB.pdf#page=7) and [Dialight 591-3501-833F](https://s3.us-west-2.amazonaws.com/catsy.557/C17620D.pdf) | Cree uses common anode 1 and red cathode 2. Dialight uses common anode 2 and red cathode 1. Both use green cathode 3 and blue cathode 4. |
| [Würth 150080M153000](https://www.we-online.com/components/products/datasheet/150080M153000.pdf#page=1) | Common anode 4. Red, green and blue cathodes on 1, 2 and 3. The description now matches these numbers. Only the alternative shows the two protection diodes. |
| [Kingbright blue/red](https://www.kingbrightusa.com/images/catalog/SPEC/APHBM2012LVBDSEKJ3C.pdf) and [blue/yellow](https://www.kingbrightusa.com/images/catalog/SPEC/APHBM2012LVBDSYKJ3C.pdf) | Blue anode 2 and cathode 1. Red or yellow anode 3 and cathode 4. |
| [Kingbright green/yellow](https://www.kingbright.com/attachments/file/psearch/000/00/00/KPHBM-2012CGKSYKC%28Ver.12B%29.pdf) and [green/red](https://www.kingbrightusa.com/images/catalog/SPEC/APHB1608LCGKSURKC.pdf) | Green anode 1 and cathode 2. Yellow anode 4 and cathode 3. Red anode 3 and cathode 4. |
| [Avago HLMP-2300, HLMP-2400 and HLMP-2500](https://docs.broadcom.com/doc/AV02-4479EN#page=3) | Cathodes 1 and 3 pair with anodes 2 and 4. The hidden name on pad 3 is now `2C`. |

### CERN LED stacks and display previews

TIARA added 28 alternatives and then six more on 2026-12-23. The 120 CERN emitter and controller symbols with both styles now contain 240 units. Each of the 600 terminals keeps its wire through a TSM save and reload in both styles. The six addressable parts keep their existing power, data and clock connections. The three emitters inside each controller describe its light output. They do not model serial timing.

In a two-lead bicolour LED the two dies face opposite directions. The pin names refer to the upper die. In an independent pair each die has its own leads. For the [Lumex red and infrared pair](https://www.lumex.com/datasheet/files/SML-LX2530SRELC-TR.pdf), red runs from pad 4 to pad 1 and infrared from pad 2 to pad 3.

| Original CERN symbol or manufacturer part | Correction and evidence |
| --- | --- |
| [OPTEK OVSRRGBCC3](https://www.ttelectronics.com/TTElectronics/media/ProductFiles/Datasheet/OVSRRGBCC3.pdf#page=1) | The common anode is pad 4. Cathodes 1, 2 and 3 drive red, green and blue. The original drawing already has this polarity. |
| Kingbright KPTR-3216 [green](https://www.kingbright.com/attachments/file/psearch/000/00/00/KPTR-3216CGCK%28Ver.25B%29.pdf), [blue](https://www.kingbright.com/attachments/file/psearch/000/00/00/KPTR-3216QBC-D%28Ver.19B%29.pdf), [red](https://www.kingbright.com/attachments/file/psearch/000/00/00/KPTR-3216SURCK%28Ver.24A%29.pdf) and [yellow](https://www.kingbright.com/attachments/file/psearch/000/00/00/KPTR-3216SYCK%28Ver.18B%29.pdf) | The descriptions now agree with cathode 1 and anode 2. |
| [Dialight 553-3511-600F](https://www.farnell.com/datasheets/3668967.pdf) | Pads 1 and 4 are green anodes. Pads 3 and 6 are red anodes. Pads 2 and 5 are common cathodes. |
| Dialight 553-0744-200F and 564-0740-111F | The paired CERN footprints mark the yellow anode and green cathode respectively on the odd pads. The hidden names now follow the colours beside each upper die. |
| [Dialight 568-0202-222F](https://www.farnell.com/datasheets/171773.pdf) | All four levels are green. Both the description and hidden names now match the green indicators. |
| [Dialight 570-0100-112F](https://media.digikey.com/pdf/Data%20Sheets/Dialight%20PDFs/570-0100-zzz%28F%29_RevN_10-27-11.pdf) | **Odd pads are anodes.** The library identifier `LED x3 G-1C2A-BOT_R-3C4A_R-5C6A-TOP` reverses the letters. The identifier stays unchanged so the CERN database can still find the part. Use the corrected description and the pad assignments in the drawing. |

The 24 pinless entries have 92 preview units. These include light pipes, lenses, display outlines and backlights. Printed labels do not establish electrical connections. TIARA corrected the [Displaytech INT028ATFT](https://www.seacomp.com/sites/default/files/datasheets/INT028ATFT-Displaytech-Spec.pdf#page=5) description and drawing to 240 RGB columns by 320 rows, the [EA LED78X64-W](https://www.displayvisions.us/fileadmin/eng/pdf/grafik/dogxl160-7e.pdf) description to 160 by 104 pixels and the 32-unit light pipe description to match its unit count.

### CERN displays and meters

The nine display corrections keep the original graphics and all 131 terminal positions. The table describes the pin functions to select for a particular configuration. TIARA saves those selections in the circuit. It does not infer a mode from the voltage on another pin.

| Device and source | What to check |
| --- | --- |
| [HDSP-3353, drawing K](https://docs.broadcom.com/doc/AV02-2554EN#page=4) and [HDSP-A103, drawing B](https://docs.broadcom.com/doc/AV02-2554EN#page=2) | Both red displays have common cathodes. Type 1 uses pads 3 and 14. Type 2 uses 1 and 6. |
| [Burroughs B-5440, Table 1](https://www.tube-tester.com/sites/nixie/dat_arch/Burroughs_Bulletin_1104C.pdf#page=3) and [Philips ZM1000, bottom view](https://frank.pocnet.net/sheets/013/z/ZM1000_7b_1979-05.pdf#page=1) | Leave the IC contacts open. The B-5440 uses 6, 8, 11, 15 and 16 internally. The decimal points on 6 and 11 belong to the B-5441. The ZM1000 uses contacts 3 and 6 internally in the CERN numbering. Its primer is on 7. |
| [Lascar SP 200](https://lascarelectronics.com/intl/wp-content/uploads/sp-200.pdf#page=3) | This is a 3½-digit LCD meter. Leave 2 open. Reference input RI is 7 and reference output RO is 8. The meter drives analogue common COM on 10. Keep it separate from GND on 3. |
| [Midas MCCOG42005A6W](https://datasheet.octopart.com/MCCOG42005A6W-BNMLWI-Midas-datasheet-14421358.pdf#page=6) | With VDDREG low, pad 8 is the VDD input. For 5 V I/O with VDDREG high, select `VDD_OUT` on 8 for the regulator's 3 V output. VDDIO remains on 10. SDA on 13 also returns acknowledgements. |
| [EA OLEDL128-6LWA](https://www.displayvisions.us/fileadmin/eng/pdf/grafik/oledl128-6e.pdf#page=10) | Leave 2, 3, 18 and 19 open. For SPI choose SCLK, MOSI and NC on 32–34. For I²C choose SA0, SCL, SDA_IN and SDA_OUT on 31–34. Follow the [application diagrams](https://www.displayvisions.us/fileadmin/eng/pdf/grafik/oledl128-6e.pdf#page=3) for the external SDA connection. |
| [EA DOGXL160-7](https://www.displayvisions.us/fileadmin/eng/pdf/grafik/dogxl160-7e.pdf#page=5) | For SPI keep CS0 on 28 and select SI on 31. For I²C select A2 on 28 and keep bidirectional SDA on 31. |
| [Midas MDOB128064V2V-WI](https://midasdisplays.com/wp-content/uploads/2024/12/MDOB128064V2V-WI.pdf#page=4) | The description now identifies the white OLED. The four leads remain VCC, GND, SCL and SDA. |

### IEC 60617 display alternatives

All 28 wired display and meter symbols have a second drawing. Both styles share all 440 terminals across 34 units. The references below use the numbering in DIN EN 60617 (1999). The drawings are TIARA adaptations to the existing package layouts.

| Example | Application |
| --- | --- |
| 12-52-01, 12-53-02 and 12-53-03 | The three seven-segment displays label each segment and show the decimal point. U+ identifies both common anodes on the [Kingbright SA52-11SRWA](https://www.kingbrightusa.com/images/catalog/SPEC/SA52-11SRWA.pdf#page=1). U− identifies the common cathodes on both HDSP parts. A cross along a common lead indicates a supply connection. A cross at the outer endpoint means the pad must remain unconnected. |
| 05-14-05 | The B-5440 and ZM1000 use a gas-filled envelope, ten numeral cathodes and a common anode. Only the ZM1000 also shows a decimal cathode and primer. |
| 08-02-11 | The SP 200 shows the differential voltage measurement inside the module. Its two measurement leads, reference input and reference output remain separate. |
| 12-52-01 | The four LCD and OLED modules show their technology and resolution. The 20 × 4 character LCD includes its 5 × 8 dot matrix size and LED backlight. |

On the [DOGXL160](https://www.displayvisions.us/fileadmin/eng/pdf/grafik/dogxl160-7e.pdf#page=2), the default A1+ through A3+ and C1− through C3− leads are passive connections for an optional backlight. For the display alone select NC on pads 1–3 and 14–16. Each pad keeps its physical position in both drawings.

### Multidigit seven-segment displays

The eight multidigit alternatives use DIN EN 60617 examples 12-52-01 and 12-53-02. The two multiplexed displays follow 12-53-05. D1 is the leftmost digit. For split symbols the digit number follows the unit. Changing the drawing keeps each of the 165 terminals at its original position.

| Package and drawing | Digit connections |
| --- | --- |
| [HDSP-B04E](https://www.cl.cam.ac.uk/teaching/0506/ECADArch/datasheets/clock_display.pdf#page=5) | Select D1 through D4 on common anodes 12, 9, 8 and 6. The [front view](https://www.cl.cam.ac.uk/teaching/0506/ECADArch/datasheets/clock_display.pdf#page=2) shows the central colon. DP on pad 3 drives its upper dot with D3 and lower dot with D2. |
| [DL-330M, page 4-4](https://bitsavers.trailing-edge.com/components/siemens/1987_Siemens_Optoelectronic_Data_Book.pdf#page=167) | Common cathodes 1, 4 and 7 select D1 through D3. The eleven segment and common leads are passive. Pin 12 is absent. |
| [ACDC04-41](https://www.micro-semiconductor.jp/datasheet/ad-ACDC04-41SRWA-F01.pdf) and [KCDC03-105](https://www.kingbright.com/attachments/file/psearch/000/00/20160808bak/KCDC03-105%28Ver.11A%29.pdf) | D1 uses cathodes 3 and 18, D2 uses 8 and 13. Decimal points use 5 and 10. The combined KCDC03-105 and its split `_a` version share the same pad map. |
| [BC56-13CGKWA](https://www.kingbright.com/attachments/file/psearch/000/00/20131112/BC56-13CGKWA%28Ver.5A%29.pdf) | D1 uses cathode 26, D2 uses both 8 and 21, and D3 uses 15. The decimal points use 4, 9 and 13. |
| [CC56-11CGKWA](https://www.kingbrightusa.com/images/catalog/SPEC/CC56-11CGKWA.pdf) | The four units use cathodes 32, 31, 23 and 22 and decimal points 4, 9, 13 and 18. |
| [LDD-C812RI](https://www.lumex.com/datasheet/files/LDD-C812RI.pdf#page=1) | This through-hole package uses cathodes 14 and 13 and decimal points 4 and 9. TIARA corrected the mounting description. |

### LED arrays and thermal terminals

The IEC drawings of six additional symbols cover 15 units with 32 pads. They follow DIN EN 60617 examples 05-03-02 for the emitting diode and 05-03-06 for the protection diodes. The original drawings remain selectable.

| Package | Wiring and appearance |
| --- | --- |
| [Dialight 570-0100-220F and 330F, C-16625](https://media.digikey.com/pdf/Data%20Sheets/Dialight%20PDFs/570-0100-zzz%28F%29_RevN_10-27-11.pdf) | The bottom position is blank. The IEC drawing keeps pads 1 and 2 as separate passive contacts with no LED. Pads 3 and 5 are anodes for the middle and upper LEDs. Pads 4 and 6 are cathodes. The 220F uses green LEDs and the 330F uses yellow. |
| [Avago ASMT-MYB9, page 2](https://www.farnell.com/datasheets/75573.pdf#page=2) | The metal slug on pad 3 shares the anode on pad 1. Its name is `A_HS`. The two protection diodes face each other across the parallel branch. TIARA connects pads 1 and 3 internally in both styles. Wiring either one reaches both. |
| [Lumileds LUXEON CZ cyan](https://otmm.lumileds.com/adaptivemedia/9c21449c25a32f401ecccf9de6d4fdd6bc8533af#page=5) | Pad 1 is the cathode and pad 3 the anode. Pad 2, `TH`, is an [electrically isolated thermal pad](https://otmm.lumileds.com/adaptivemedia/e852a4f24f50f6aa99d35926e72b80315e37c96c#page=5). It stays passive so the board can provide thermal copper. |

Two entries have no matching manufacturer row in the pinned CERN catalogue. `LED x6 Red` is the original identifier. All six source units say Green. The IEC drawing uses D1 through D6 without assigning a colour. Even pads are anodes and odd pads are cathodes. `LED Green 1C 2A + Hidden Thermal Pad [alt]` exposes only cathode 1 and anode 2. Its companion entry has a separate THPAD terminal. Both drawings of the two-terminal entry keep its original pad count.

### Placing separate units of one package

In the parts library, choose a unit and a **Package**. The default **New package** starts an independent chip. To add a unit to a chip on this sheet, select the package number and check the existing component labels. The Properties panel shows the package number and its shared pads. Each unit can appear once per package. Copying a selection starts a new package for each copied group, even when copying just one unit.

The [CD14538B pin diagram on page 1](https://www.ti.com/lit/ds/symlink/cd14538b.pdf#page=1) connects pins 1, 8 and 15 internally. TIARA's `4xxx:14538` records this as the hidden property `TIARA_PackageBonds` with value `8,1,15`. The two capacitor returns share a net even before placing the supply unit. The VSS pin represents that net in electrical checks once placed. Other 4538 variants keep their own wiring rules.

List the power input first, followed by visible passive pads or power inputs on different units. Each member must be fixed, present in every body style of its unit and absent from all other bond groups. Separate independent groups with a semicolon. Keep both TIARA bond properties out of upstream KiCad patches. Drafts that store package connections require TSM version 38.

### Declaring internal pad connections

The optional hidden KiCad user property `TIARA_Bonds` belongs to TIARA. The ASMT-MYB9 uses `1,3`. Separate independent groups with a semicolon, as in `1,3;4,6`. Use the property only for a documented permanent connection. Other applications may preserve the property without applying its electrical meaning.

Each group needs at least two distinct, visible, fixed pads with separate connection points. Normally all members appear in the same units and styles. A group can contain only passive pads, only power inputs, or one output followed by input or bidirectional taps.

A power input shared by all units and styles (unit 0, style 0) may also lead a group with unit-specific power inputs and passive reference taps. Each local pad must appear once in style 0. For the LMH7322, `25,4,9,15,10` becomes `25,4,9` on unit A and `25,15,10` on B. Separate placements still require external wiring.

For feedback groups, put the output first so electrical checks retain the driver even when only a tap is wired. The OPA858 and OPA859 use `6,1` for OUT and FB. A pad can occur in only one group. TIARA keeps every pad number and joins wired scalar nets within that instance. Electrical checks count each group once, report conflicting outputs and flag bus connections. Group membership is independent of pin names, descriptions and graphic lines.

The parts browser and Properties panel show the active groups. TSM 31 saves them with the placed drawing. Earlier placements keep their previous wiring. To adopt a new declaration, place the updated part and reconnect its wires.

### Signal lamps and protected indicators

The IEC drawing uses the crossed circle and adjacent type code from DIN EN 60617-8, example 08-10-01. The six entries represent three families. Each has a separate CERN `[alt]` symbol with pad 2 on the left. Select **IEC 60617** on the existing entry to keep the wiring. Replacing it with the other entry can reverse the pads and change their spacing.

| Lamp | Code | Terminals |
| --- | --- | --- |
| [Oshino OL-1089](https://www.oshinolamps.com/filament-lamps/unbased-wire-terminal-lamps.html) | IN | The 12 V, 60 mA filament lamp has two leads, E1 and E2. |
| [VCC A1C](https://vcclite.com/_pdf/Neon%20Indicator%20Lamps_7_%26_8.pdf) | Ne | The neon indicator uses E1 and E2. Both the neon and filament entries previously carried an infrared LED description. |
| [Schneider Harmony ZBVBx7](https://www.se.com/au/en/product/ZBVB17/light-block-harmony-xb4-harmony-xb5-white-for-head-22mm-integral-led-pins-for-printed-circuit-board-24v/) | LED | The protected 24 V indicator uses terminals 1 and 2. The [ZBVB37 data sheet](https://www.mouser.com/datasheet/2/357/Schneider-Electric-1577764.pdf#page=1) specifies AC/DC supply. The symbol represents the complete light block. |

The five Schneider catalogue rows report zero pins. Each of the [CERN footprints](https://gitlab.com/ohwr/cern-kicad-libs/-/tree/4195920508ceb0670d11939a9a8e62dadd9b35bd/PcbLib/ICs%20And%20Semiconductors%20THD.pretty) for ZBVB17, 37, 47, 57 and 67 has pads 1 and 2. The original `[alt]` drawings still show diodes in **Standard**. Their hidden pin names now match the corresponding primary entries in both styles.

### Panel meters and display interfaces

The final ten alternatives use the differential voltmeter (08-02-11) or display (12-52-01) convention. Choose the drawing independently of the pin functions. Both styles share the electrical roles below.

| Module | What to check when wiring |
| --- | --- |
| [Lascar DPM160, page 2](https://www.farnell.com/datasheets/82468.pdf#page=2) | Both layouts use weak bidirectional leads 1, 3, 4 and 11. The internal reference uses negative supply 7 and outputs 8 and 9. Pins 14 and 15 accept the measurement reference. COM on 10 is actively driven and DGND on 16 supplies the digital section. |
| [Murata DMS-40LCD, pages 2–3](https://www.murata.com/-/media/webrenewal/products/power/datasheet/40lcd.pdf#page=2) | DP1–DP4 and HOLD on the non-backlit model are active low. Pin 7 accesses the internal reference in either direction. Keep ACOM on 10 separate from the supply return on 3. |
| Lascar OEM 1L-LED | The schematic has eleven terminals. **Compare footprint** reports extra pad 8 and withholds the mapping. The [OEM 1B-LED sheet](https://lascarelectronics.com/wp-content/uploads/oem-1b-led-datasheet-issue-6_03_2022.pdf#page=3) calls pad 8 NC. Its model number differs from CERN’s OEM 1L-LED, so the 1L mapping remains unverified. See TIARA-s10v.166. |
| [Batron BTHQ21605V, pages 6–7](https://www.farnell.com/datasheets/21334.pdf#page=6) | The serial data lead is pad 4. Pads 7 and 8 serve the backlight. |
| [Distar DS-C2004A2-YFSDYE-NAA](https://www.scribd.com/document/375175385/4x20-lcd) | This 16-terminal variant has a parallel bus with bidirectional DB0–DB7 on 7–14. The [linked CERN footprint](https://gitlab.com/ohwr/cern-kicad-libs/-/blob/4195920508ceb0670d11939a9a8e62dadd9b35bd/PcbLib/ICs%20And%20Semiconductors%20THD.pretty/DS_DISTAR_DS-C2004A2-YFSDYE-NAA.kicad_mod) has only four mounting holes. **Compare footprint** reports missing pads 5–16 and withholds the entire mapping (TIARA-s10v.165). The separate 16-contact header still needs verification (TIARA-s10v.177). |
| [Midas MDOB128064V1V-YS, pages 2 and 4](https://midasdisplays.com/wp-content/uploads/2024/12/MDOB128064V1V-YS.pdf#page=2) | For I²C select SDA_I2C on 1 for the [controller acknowledgement](https://www.sunrom.com/download/SSD1306.pdf#page=21) and SA0 on 3. SPI uses SDA as an input and either D/C on 3 for four wires or VSS_TIE for three wires. Wire VSS_TIE to ground. For 3 V select NC on 7 and power 6. For 5 V select NC on 6 and power 7. |
| Midas MDT0096A | The 80 × 160 TFT retains both grounds on 8 and 13, TP0 and TP1, and the original passive lead labelled NC on 9. Exact electrical roles require confirmation (TIARA-s10v.167). |
| [DLR1414, pages 1–2](https://cricklewoodelectronics.com/uploads/files/DLR1414.pdf) and [SLG2016, pages 1 and 4](https://media.digikey.com/pdf/Data%20Sheets/Osram%20PDFs/SLx2016.pdf) | Both use four 5 × 7 characters. The red DLR1414 uses supply pins 6 and 7. The green 0.180-inch SLG2016 uses 4 and 14 and has separate blank and clear inputs. |

These modifications retain the corresponding licences above. The original symbols can be compared at TIARA commit `3ea57e5173f87249eee65c663def814ccf38a99f`.

### KiCad single-row connectors

The three generic series offer both drawings for 1 through 60 positions. Standard keeps the original KiCad artwork. The alternative uses the open terminal of IEC 60617 03-02-02 because these parts specify neither a plug nor a socket. The mounting contact `MP` ends at its own bar. The screen contact `SH` ends at the outer enclosure. Both use separate passive pads with no implied ground connection.

Both drawings share the same pins and wire positions. TIARA removes literal quotation marks around descriptions for sizes 41 through 60 and narrows each footprint filter to the stated row length. These are generic symbols without assigned packages. Check pitch, orientation, mounting and pad identifiers when choosing a footprint.

### KiCad two-row connectors with lettered pads

The three generic series include 360 two-row symbols with 1 to 60 contacts per row. The alternative drawing uses the same open terminals as the single-row series. In both styles, row a is on the left and row b is on the right. Position numbers increase downwards. `Row_Letter_First` uses `a1` and `b1`. `Row_Letter_Last` uses `1a` and `1b`. Pad identifiers are case-sensitive. Neither scheme is interchangeable with numbered pads.

The revised descriptions correct the row and position wording, punctuation and stray quotes. Each footprint filter specifies the position count per row. A size match cannot determine pad numbering. Verify the complete pad list before assigning a package, including any MP or SH pad.

### KiCad numeric and odd-pin two-row connectors

All three generic connector libraries now have standard and alternative drawings throughout. The 355 numeric two-row entries retain their original ordering. Odd and even pins alternate across the two sides. Top-to-bottom numbering finishes the left column before starting at the top of the right column. Counterclockwise numbering starts the right column at the bottom. For the 108 odd-pin entries, the last odd contact has no partner on the right.

The count filters distinguish the number of positions per row from the total in `2Rows-…Pins` footprints. Verify physical pin order when choosing a package. `Conn_02x40_Top_Bottom_Shielded_1` has the same drawing and pin map as the unsuffixed entry. Both names remain available. Its Value now includes the suffix.

### Drivers, fiber optics and gas sensors

On 2026-12-26 TIARA updated 10 drivers, 2 optical modules and 15 gas sensors. Both styles use the same terminals. Before replacing a symbol in an existing schematic, check these connections.

- MQ-6 now groups pads 1 and 3 together and pads 4 and 6 together. Move wires from the two lower electrode positions to the matching upper terminals. Pads 2 and 5 are the heater.
- AFBR-2624Z exposes pin 4 for signal ground. AFBR-1624Z has no physical pin 2. CCS811 follows the CCS811B revision 3 pinout with pad 8 unused. Check the revision before replacing older parts wired to AUX.
- DRV8860 uses a rising-edge latch and needs a pull-up on DOUT. DRV8860_PWPR and TPL9201_TSSOP have package filters but no default footprint. Check the thermal pad and mask opening against the TI package drawing before assigning a footprint.

### RF mixers, NFC and RFID

On 2026-12-26 TIARA updated 19 KiCad entries across RF_Mixer, RF_NFC and RF_RFID. Existing active terminals keep their positions in both styles. The alternate drawings use frequency conversion, modulation and data flow marks. Review these differences when updating a schematic.

- HMC213B pad 4 is available for an optional ground connection. HMC213A retains its hidden NC. HTRC11001T now includes the unused pad 11.
- ADL5801 needs manual footprint selection. [Analog Devices](https://www.analog.com/media/en/technical-documentation/data-sheets/ADL5801.pdf#page=40) specifies CP-24-8. The previous default referenced CP-24-3. Check bias paths for the open-collector mixer outputs.
- On ST25R3911B, connect exposed pad 33 to VSS on the board. On ST25DV, leave the exposed pad floating. The eight-pin tag uses an open-drain interrupt. The twelve-pin version uses a CMOS interrupt with its own VDCG supply.
- ST25DV16K-IER8C3 and ST25DV64K-IER8C3 remain available for existing designs without footprint assignments. [ST Table 261](https://www.st.com/resource/en/datasheet/st25dv04k.pdf#page=153) limits the C package to ST25DV04K. Check the actual order code and pinout before replacing either entry.

### Broadcast receivers and wireless modules

On 2026-12-26 TIARA updated 23 entries in RF_AM_FM, RF_WiFi and RF_ZigBee. Both styles retain the existing active terminal positions. Check these differences before updating older schematics.

- On the four Si473x-D60-GU receivers, leave 6 and 7 floating. Pads 10 and 11 now join ground terminals 13 and 14 respectively. MCS3142 shows ground pad 11 and keeps pad 7 tied to VSS as Microchip specifies.
- On MC13192, ground pads 3 and 4 and hold SM low for normal operation. Existing designs may show pads 3 and 4 as injection inputs. On AT86RF233, AVDD and DVDD represent the default internal regulator outputs. Check the regulator configuration before using external supplies.
- CC2520 now includes NC pad 18. DCOUPL is for local decoupling only. Select the CC2520 and Si4362 footprints manually after checking the exposed pad and peripheral lands. The [TI example](https://www.ti.com/lit/ds/symlink/cc2520.pdf#page=130) uses 3.15 mm square copper. [Silicon Labs](https://www.silabs.com/documents/public/data-sheets/Si4362.pdf#page=43) specifies 2.55 to 2.65 mm on both axes.
- HF-A11-SMT pads 12 and 13 are reserved. Its manual disagrees about pin 14 polarity. TIARA retains active-low nLink pending clarification. On USR-C322, disconnect any old wires on 6, 7 and 8. The module requires these pins to float.
- XBee_SMT follows the Digi 868LP pin table. Check your module variant before using pin 36. Never drive RESET high. It also acts as an open-drain output.

### Bluetooth, GPS and cellular modules

On 2026-12-26 TIARA updated 23 entries in RF_Bluetooth, RF_GPS and RF_GSM. Check existing wires before refreshing symbols. Both styles use the same terminals.

- On Linx RXM-GPS-RM and RXM-GPS-FM, pad 7 now exposes the lock indicator. Pad 17 provides 2.8 V to an active antenna. Do not feed an external supply into VOUT. Power VBACKUP as specified by Linx.
- BL652 uses active-low reset at pad 7. BTM112 reset is active high and BTM222 reset is active low. The RN4871 has an onboard antenna. Disconnect pad 1. The RN4871U has a different pinout.
- For BM78SPPS5MC2 and BM78SPPS5NC2, connect VDD_IO to LDO33_O as shown in the reference circuit. Leave pads 8 and 10 open. TIARA follows [Microchip Table 1-1](https://ww1.microchip.com/downloads/en/DeviceDoc/60001380C.pdf#page=6) for pad 28 despite the P3_6 net in Figures 2-11 and 2-12. Verify with Microchip before using that net. The footprint name uses a lowercase x.
- On BM83, pads 18 and 19 receive digital microphone data. Leave pad 25 open. On SPBTLE-RF and RF0, disconnect pads 1 through 3.
- On L70-R leave 16 and 17 open and reserve a zero-ohm link to ground at 18. On L80-R leave 7, 8 and 11 open. SIM28ML hardware guide V1.01 requires leaving EXTINT open and only documents serial operation on 16 and 17.
- SIM7020E and SIM7020C use the SIM800C land pattern. Check the electrical assignments before swapping modules. SIM7020 pad 28 is reset while SIM800C uses it for the RTC supply.

### Mini-Circuits RF components, filters and switches

On 2026-12-26 TIARA updated 30 KiCad entries across RF, RF_Filter and RF_Switch. The Standard and IEC styles keep the same external terminals. RF filters, attenuators and directional couplers use passive ports for ERC. Their labels still identify the manufacturer's reference direction.

- ADCH-80 and ADCH-80A use different pins for the RF and DC connections. Check the CD542 layout against PL-210 or PL-026 respectively. Avoid using the directional coupler footprint for either choke. ADC-10-1R isolates pin 4.
- The [TCP-2-10X circuit](https://www.minicircuits.com/pdfs/TCP-2-10X%2B.pdf#page=1) requires a PCB connection between 2 and 5. TIARA groups both pads at C_EXT. Install a 1.5 pF capacitor to ground at each pad and 100 ohms between 3 and 4.
- RBPF-246 passes 236 to 256 MHz. Leave pad 14 open. SXBP-202 uses the shorter HF1317 case with the same PL-230 copper layout as HF1139. Check 3D model height separately.
- KSW and KSWA use pin 5 for RF_OUT1. MSWA-2-20 uses pin 8 and MSW-2-20 uses pin 6. These switches require complementary negative control voltages. Choose the XX112 land pattern manually for the KSW family, including the underside ground contact. On the DQ1225 switches connect pad 13 to ground and check the land pattern against the manufacturer's recommendation before fabrication.

### RF integrated circuits from Analog Devices and TI

The 26 entries in RF, RF_Amplifier and RF_Switch use the same terminals in both styles. When updating a placed symbol, check the following connections before routing.

- [AD8302](https://www.analog.com/media/en/technical-documentation/data-sheets/ad8302.pdf) needs a 14-lead TSSOP. Replace any previous 16-pad assignment. COMM uses pads 1 and 7. CC1190 groups grounds 1, 3, 9, 12 and 17. Both entries now use individual pad numbers at the original common connection.
- [CC1200](https://www.ti.com/lit/ds/symlink/cc1200.pdf#page=6) leaves 16 open. Use the DCPL pins only for decoupling. CC2500 uses DGUARD on 18. HMC431 isolates the unused leads and grounds 15 and the exposed paddle. Remove any old wire on the shared NC terminal.
- ADL5541 and ADL5542 require the Analog Devices footprint with one copper pad numbered 2 for the grounded leads and exposed paddle. Bias RFOUT via a choke. TRF37A73 also needs DC bias on RFOUT. TI recommends connecting 3, 4, 6 and 8 to ground for board reliability. These four leads remain separate passive terminals.
- HMC1099PM5E and HMC8500PM5E carry gate bias on the input pair and drain bias on the output pair. Follow the device-specific matching and bias sequence. Connect the new NIC terminal to ground to reproduce the reference layout. Likewise ground the new NC terminal on HMC849A for its characterized layout. This switch isolates both throws when EN is high. MAX2679 and MAX2679B share the output and shutdown input on A2.

### RF port selection and board connections

On 2026-12-26 TIARA reviewed 27 RF entries, including the remaining 15 KiCad RF_Switch parts. In both styles the digits beside each throw give the required control levels in top-to-bottom order. For complementary inputs the drawing shows 01. Use the manufacturer's specified voltage levels, differential limits and DC blocking components.

- [MASWSS0143](https://cdn.macom.com/datasheets/MASWSS0143.pdf#page=2) and [MASWSS0176](https://cdn.macom.com/datasheets/MASWSS0176.pdf#page=2) use SOT-26 with 0.95 mm pitch. Existing boards need the SOT-23-6 footprint in place of the inherited 0.65 mm SC-70. With control bits 01 the former selects RF2 and the latter RF1. MASW-007221, MASWSS0143 and MASWSS0192 now have their own drawings.
- On SKY13380-350LF ground pad 17 and leave 16 open. For SE5004L ground 2 and leave 1 unused. On QPL9547 connect the exposed paddle 9 to ground. Pads 3, 4, 5 and 8 may float or connect to ground individually. SGL0622Z uses 2 and the paddle for ground. Leave 3 and 5 through 8 unused.
- The [PD4859J5050S2HF mounting drawing](https://cdn.ttm.com/repository/products/wireless-xinger/power-dividers/PD4859J5050S2HF/PD4859J5050S2HF.pdf#page=4) requires an external 0603 resistor of 100 ohms between outputs 4 and 6. The two DC4759J5020AHF configurations reverse the input and direct ports. Check coupled and isolated connections too.
- CMX901 requires all its NC leads grounded. Connect the final stage supply through the RF output network. Join MMZ09332BT1 pads 7, 8 and 9 at the common output and supply feed. The separate pads remain available for wiring. QPL9547 and SGL0622Z also take bias through the output.

### Susumu attenuators, NXP gain blocks and Mini-Circuits filters

On 2026-12-26 TIARA reviewed 40 entries in RF, RF_Amplifier and RF_Filter. Both styles use the same terminals.

- When updating BGA28xx amplifiers, wire the newly visible GND1 on pin 4 to ground. Pins 2 and 5 still share GND2. The gain in each description is a typical value at the stated frequency and supply voltage.
- PAT1220-C shows the attenuation on the body. The 0 dB Standard drawing shows a through path. The other ten show the resistive pi network. Ground pad 3 in each case.
- Check the impedance before replacing a filter. BFCN-152W-75 uses 75 Ohm ports. BFCN-5100 has its output on pin 5 and ground on pin 3. The high-pass descriptions give both the passband and the 3 dB cutoff.

### RF prescalers and band-pass filters

On 2026-12-26 TIARA reviewed 46 KiCad entries in RF and RF_Filter. Both styles keep the existing connection points.

- Count the open SW pins in the prescaler table. Drive the remaining switches high as specified by the manufacturer. Each open switch doubles the divisor. On MC12093D drive SB low for standby. MC12080 needs an external output load.
- The 39 BFCN filters in this group use input 1, output 3 and ground on 2 and 4. Check the exact FV1206 variant before layout.
- The SAW filters now use passive ports and FL references. TA0232A has balanced input and output pairs. TA0970B uses input B and output E, mapped to footprint pads 2 and 5. B3715 uses a smaller 3 mm package.
- STA0232A and STA1090EC keep their imported connection points for existing designs. Both show CHECK PINS and have no default footprint. Verify the manufacturer pinout before assigning a package or fabricating a board.

### High-pass and low-pass chip filters

On 2026-12-26 TIARA reviewed 51 HFCN and 81 LFCN symbols. All 201 RF_Filter entries now have Standard and IEC styles. The two Sawtron pinouts above still need confirmation.

- Check the specified passband separately from the 3 dB cutoff. HFCN-1200 has a cutoff of 1180 MHz and a passband from 1220 to 4600 MHz.
- Reassign LFCN-722 to FV1206-4 on existing boards. It has four contacts but the generic FV1206 pattern has different pad geometry. HFCN-1500+ specifies FV1206-15 with the PL-137 layout shared with FV1206.
- Keep the suffix when choosing a footprint. HFCN-2700 has four pads and HFCN-2700A has six. Ground 2 and 4 on both, plus 5 and 6 on the six-pad part.
- A DC rating on a high-pass port does not imply a DC path through the device. For the LFCN D variants, check the specified input-to-output current and temperature limits for the individual part.

### RF gain blocks and ASK radios

On 2026-12-26 TIARA reviewed 50 SOT-89 gain blocks and two Microchip radios. Both styles keep the same external connection points.

- On the SPF5189Z family, including the ADL5610 and 48 Mini-Circuits parts, pad 3 carries the RF output and DC bias. Use the bias network recommended for the part. The KiCad SOT-89-3 footprint joins the tab to pad 2. Check impedance before substituting a gain block. The four PGA parts ending in -75 use 75 ohms.
- [MICRF112](https://ww1.microchip.com/downloads/aemDocuments/documents/WSG/ProductDocuments/DataSheets/MICRF112-Data-Sheet-DS70005554.pdf#page=26) pin 5 switches the FSK tuning capacitor to ground. KiCad uses the open-collector electrical type for this open-drain switch.
- [MICRF220](https://ww1.microchip.com/downloads/en/DeviceDoc/micrf220_Final.pdf#page=2) shuts down when pin 8 is high. Check any inverter or startup logic connected to the previous active-low label. Pins 12 and 13 connect to external capacitors. Leave pin 15 open.

### Sub-GHz, 2.4 GHz and ultra-wideband radios

On 2026-12-26 TIARA reviewed the last 23 entries in KiCad RF. All 66 entries have Standard and IEC styles. Check existing wires before refreshing placed radios, especially these connections.

- Float [MRF89XA](https://ww1.microchip.com/downloads/aemDocuments/documents/WSG/ProductDocuments/DataSheets/MRF89XA-Data-Sheet-DS70000622.pdf#page=15) pin 13 (RST/TEST8) during power-on. For manual reset drive it high for 100 microseconds and then release it. Pin 32 is marked NC in the pin table but must join the ground group in normal use.
- Leave SX1272/73 pin 21 (RF_MOD) open. Check existing wires before refreshing this now hidden lead.
- SX1231 and SX1272/73 reset on a high pulse. SX1261/62 and SX1276/77/78/79 reset low. On SX1278, connect 21 and 22 to ground. They carry high-band RF on SX1276/77/79. Connect [SX1261/62](https://cdn.sparkfun.com/assets/6/b/5/1/4/SX1262_datasheet.pdf#page=12) pin 1 to pin 7 for SX1261 or to pin 10 for SX1262.
- The nRF24L01 and nRF24L01+ footprints have pad 21. Leave it isolated following Nordic's reference layout. The breakout uses an eight-pin header. Check its orientation against the actual module.
- On [DW1000](https://forum.qorvo.com/uploads/short-url/r5PMb4zRBEinG9SXIqpaYYXMQYD.pdf#page=8) connect 20 to 44 and ground FORCEON and TESTMODE. Pin 44 is passive in the symbol so the two ends of the same regulated rail can be joined. Pull reset low with an open-drain driver and release it.
- AX5043 VDD_ANA pins supply local decoupling. Ground unused GPADC inputs. Si446x TX needs DC bias through the matching network. Check the revision of Synoxo F113, F115 and F117 before using the revised series ratings.

### u-blox GNSS receivers

On 2026-12-26 TIARA reviewed 21 u-blox receivers. All 26 KiCad RF_GPS entries now have Standard and IEC styles. Existing wire connection points stay in place. Check the precise module variant when updating a schematic.

- [NEO-M8M](https://content.u-blox.com/sites/default/files/NEO-M8-FW3_DataSheet_UBX-15031086.pdf#page=18) accepts 1.65 to 3.6 V on VCC and reserves pin 14. NEO-M8N and NEO-M8Q use 2.7 to 3.6 V and drive LNA_EN on 14. NEO-M9N now has its own drawing with the manufacturer's USB and SPI names.
- On [MAX-M10S](https://content.u-blox.com/sites/default/files/MAX-M10S_DataSheet_UBX-20035208.pdf#page=11) and [MIA-M10Q](https://content.u-blox.com/sites/default/files/documents/MIA-M10Q_DataSheet_UBX-22015849.pdf#page=12) the minimum VCC is 1.76 V. The 1.65 V minimum applies to V_BCKP. Ground VIO_SEL for 1.8 V I/O or leave it open for 3.3 V I/O. Keep V_IO at or below VCC.
- [MIA-M10Q](https://content.u-blox.com/sites/default/files/documents/MIA-M10Q_DataSheet_UBX-22015849.pdf#page=10) needs D2 wired to E2. Provide separate zero-ohm links from F9 and G7 to ground. Without an RTC, ground RTC_O and leave RTC_I open.
- [ZOE-M8](https://content.u-blox.com/sites/default/files/ZOE-M8_DataSheet_UBX-16008094.pdf#page=19) uses the opposite unused RTC connections. Ground RTC_I and leave RTC_O open. G9 is now accessible solely for the optional link to H9 (V_BCKP) when there is no backup supply. Otherwise leave G9 open.
- [ZED-F9P-04B](https://content.u-blox.com/sites/default/files/ZED-F9P-04B_DataSheet_UBX-21044850.pdf#page=11) has 54 perimeter contacts. The KiCad footprint groups the central ground lands under pad 55. On LEA-M8F, connect V_BCKP to VCC. Keep the shared timing and safeboot pins on NEO-M8T and LEA-M8T high or undriven during startup.

### Cellular modules

On 2026-12-26 TIARA reviewed 18 Quectel, u-blox and Telit modules. All 22 RF_GSM entries now have Standard and IEC styles. Check the hardware revision before replacing older drawings. Wire endpoints for previously visible pads stay in place.

- [BC66 hardware design v1.4](https://quectel.com/content/uploads/2024/02/Quectel_BC66_Hardware_Design_V1.4-4.pdf#page=5) retired SPI on 3–6. TIARA marks these four pads as visible no-connects so the rules checker can flag stale wires. USB download uses 47 (mode), 49 (3.3 V), 50 (D+) and 51 (D−). The [BC95](https://www.codico.com/media/productattach/q/u/quectel_bc95_hardware_design_v1.3_1330586_34.pdf#page=17) has 52 reserved pads. Leave them open.
- On [BG95 QuecOpen modules](https://python.quectel.com/wp-content/uploads/2024/09/Quectel_BG95_Series_QuecOpen_Hardware_Design_V1.3.pdf#page=35), pins 15 and 17 connect internally. Avoid holding PWRKEY low. Use only one of the internally connected ADC inputs. Leave 56 open except on BG95-MF, which uses it for Wi-Fi scanning.
- [M95 v3.2](https://quectel.com/content/uploads/2024/02/Quectel_M95_Hardware_Design_V3.2-1.pdf#page=24) assigns pads 16–18 to the second SIM and 41–42 to PCM. Check the multiplexing of 12, 20, 25 and 26 before enabling those interfaces.
- [SARA-U2](https://content.u-blox.com/sites/default/files/SARA-U2_DataSheet_UBX-13005287.pdf#page=22) requires a ground connection on reserved pad 33. It now shares the GND wire. [LENA-R8001](https://content.u-blox.com/sites/default/files/documents/LENA-R8_DataSheet_UBX-22003110.pdf#page=21) uses that pad for USB_BOOT. The separate R8001M10 variant adds GNSS.
- [SE150A4](https://atoma.spb.ru/sites/default/files/documents/telit_se150a4_smart_module_hardware_user_guide_r1.pdf) spans seven units, all of which belong to one 210-pad package. Its charge indicator on 197 sinks LED current. The camera supply on 195 is 2.8 V. For [UL865](https://iot.com.tr/uploads/pdf/Telit_UL865_Hardware_User_Guide_r8.pdf) reserve VRTC for RTC backup.

### ESP modules and WEMOS boards

On 2026-12-26 TIARA reviewed 24 RF_Module entries. Both styles use KiCad pin functions for selectable signals. Select the function that matches the fitted memory before checking the wiring. TIARA does not infer a memory option from the order code.

- [ESP32-S2-WROVER and WROVER-I](https://documentation.espressif.com/esp32-s2-wrover_esp32-s2-wrover-i_datasheet_en.pdf#page=11) use IO26 on pad 25 for PSRAM chip select by default. It stays visible as a no-connect so existing wires trigger a warning.
- For [S3 MINI-1 and MINI-1U](https://documentation.espressif.com/esp32-s3-mini-1_mini-1u_datasheet_en.pdf#page=12) ending in N4R2, select **PSRAM** on pad 26. For [S3 WROOM-1](https://documentation.espressif.com/esp32-s3-wroom-1_wroom-1u_datasheet_en.pdf#page=12) with octal PSRAM, select **PSRAM** on each of pads 28–30. [S3 WROOM-2](https://documentation.espressif.com/esp32_s3-wroom-2_datasheet_en.pdf#page=11) always leaves those pads disconnected.
- [WROOM-32E and 32UE](https://documentation.espressif.com/esp32-wroom-32e_esp32-wroom-32ue_datasheet_en.pdf#page=12) have separate R2 symbols for 2 MB PSRAM. They reserve pad 27 and keep IO17 on pad 28. Check 3.0 to 3.6 V on the ESP32-WROOM-32 family.
- On [C3-DevKitM-1](https://docs.espressif.com/projects/esp-dev-kits/en/latest/esp32c3/esp32-c3-devkitm-1/user_guide.html), pad 4 is IO2 with ADC1_CH2. Use a single power source. On [WEMOS C3 mini v2.1.0](https://www.wemos.cc/en/latest/_static/files/sch_c3_mini_v2.1.0.pdf), J2 pins 2–5 are IO3, IO2, IO1 and IO0. The [D1 mini](https://www.wemos.cc/en/latest/_static/files/sch_d1_mini_v3.0.0.pdf) uses a different mapping. Its D0–D8 labels now offer the corresponding GPIO names.

### LoRa and FSK radio modules

The 32 radio entries reviewed on 2026-12-26 have standard and IEC drawings with the same connection points. Check the fitted antenna option before wiring a RAK module.

- On [RAK3172](https://docs.rakwireless.com/product-categories/wisduo/rak3172-module/datasheet/) and [RAK4200](https://docs.rakwireless.com/product-categories/wisduo/rak4200-module/datasheet/), use pad 12 for the PCB antenna feed. On [RAK811](https://docs.rakwireless.com/product-categories/wisduo/rak811-module/datasheet/) use pad 33. If the module has the IPEX connector, manually select `NC/IPEX` on that pad. The electrical rules check then flags a wire there. [RAK4200 pins 15–17](https://downloads.rakwireless.com/LoRa/RAK4200/Hardware-Specification/RAK4200_Module_Specifications_V1.4.pdf#page=5) must stay open in either configuration.
- [Ra-01](https://m5stack.oss-cn-shenzhen.aliyuncs.com/resource/docs/datasheet/module/ra-01_product_specification_cn_v1.0.pdf#page=10) uses pin 1 for the antenna. [Ra-02](https://make.net.za/wp-content/datasheets/Ai-Thinker%20Ra-02%20Datasheet%20v1%20-%20English.pdf#page=10) grounds it. On [HT-CT62](https://resource.heltec.cn/download/HT-CT62/HT-CT62%28Rev1.1%29.pdf#page=6), GPIO3–7, GPIO8 and GPIO10 also connect to the SX1262. ADC choices are available on GPIO0–2.
- [RFM69HCW](https://www.hoperf.com/uploads/RFM69HCW-V1.1datasheet_1695352208.pdf#page=76) resets high on pad 6. [RFM95W through RFM98W](https://cdn.sparkfun.com/assets/a/e/7/e/b/RFM95_96_97_98W.pdf#page=109) reset low there. Ground pad 16 on [RFM69W](https://media.soselectronic.com/KatList/Hope/RFM69W-V1.3.pdf#page=10) and [RFM69HW](https://www.hoperf.com/uploads/RFM69HW-V1_3Datasheet_1702458847.pdf#page=10). On the HCW version, pad 16 is DIO2.
- Leave pad 5 of [MM002](https://wiki.nemeus.fr/index.php/Application_Note%3A_MM002_Hardware_Overview) open. The Murata [Type ABZ options](https://www.murata.com/-/media/webrenewal/support/faqs/products/lpwa/lora/hardware/lora_lineup.ashx?cvid=20180201040523818200&la=en-sg) -078 and -091 omit the secure element. TIARA marks the unused STSAFE reset on pad 31 as no-connect.
- Select an SMD or through-hole footprint for RFM69HCW. The RFM9xW S2 ordering codes use the SMD footprint. MM002, iM880A and iM880B still require a separately verified land pattern.

### Radio module revisions and pin choices

Select pin functions to match the fitted hardware. Both drawings use the same pad numbers. Changing drawings keeps your pin selections.

- [STM32WB5MMG, DS13252 revision 8, pages 7–10](https://www.st.com/resource/en/datasheet/stm32wb5mmg.pdf#page=7) requires you to wire ANT_IN and RF_OUT (58 and 59) to ground. Leave pad 85 open. The default PB1 and PB0 on pads 43 and 44 apply to revision X. For revision Y select `NC/REV_Y` on both pads so the electrical rules check can flag accidental connections.
- On the IQRF [TR-52D](https://fccid.io/R24-TR-5XDX/User-Manual/Users-Manual-2351093.pdf) and [TR-72D](https://www.iqrf.shop/pdf/Datasheet-TR-72D-160302.pdf) families, C2 defaults to RC2. If solder bridge S1 is closed, select `VOUT/S1` for the power output.
- On [SAM R21 without RF pads](https://ww1.microchip.com/downloads/aemDocuments/documents/WSG/ProductDocuments/DataSheets/ATSAMR21-Smart-Connect-Module-DS70005459A.pdf), the symbol covers pads 1–42. In SPI host mode pads 7 and 8 are MOSI and MISO. In client mode select `Client_MISO` and `Client_MOSI` respectively.
- [DWM3000](https://mm.digikey.com/Volume0/opasdata/d220001/medias/docus/6530/DWM3000%20Data%20Sheet.pdf) uses the production pinout with EXTRXE on pad 9 and EXTTXE on pad 10. Engineering samples marked E1.0 swap these functions. Pad 4 supports SYNC and pad 5 is VDD1.
- Leave pad 3 of [TD1208](https://raw.githubusercontent.com/Telecom-Design/Documentation_TD_RF_Module/master/TD1208%20Datasheet.pdf) open. On [TD1205](https://raw.githubusercontent.com/Telecom-Design/Documentation_TD_RF_Module/master/TD1205%20Datasheet.pdf) use the battery connections on 1 and 2 or VDD and GND on 3 and 4.

### Sensor pin choices and board connections

When updating a design, check the board connections as well as the drawing. Existing embedded symbols keep the pin data saved with the design.

- On the four-pin [AM2302](https://e2e.ti.com/cfs-file/__key/communityserver-discussions-components-files/908/DHT22_5F00_detailed_5F00_Datasheet.pdf#page=3), leave pin 3 open and connect ground to pin 4. The earlier symbol tied both pads to ground. The new symbol keeps the ground wire at its original endpoint. On [SHT1x](https://sensirion.com/en/media/documents/BD45ECB5/61642783/Sensirion_Humidity_Sensors_SHT1x_Datasheet.pdf#page=5), leave pads 5–8 open.
- [AS3935](https://www.mouser.com/pdfdocs/AMS_AS3935_Datasheet_v4.pdf#page=3) leaves pad 14 open and grounds the exposed pad. With EN_VREG high, select `VREG_OUT` on 6. With the internal regulator disabled, select `VREG_IN` and connect it to VDD.
- On [Honeywell ABP](https://prod-edam.honeywell.com/content/dam/honeywell-edam/sps/siot/en-us/products/sensors/pressure-sensors/board-mount-pressure-sensors/basic-abp-series/documents/sps-siot-basic-board-mount-pressure-abp-series-datasheet-32305128-ciid-155789.pdf?download=false#page=14), the analog version uses supply pin 6 and output pin 3. Digital versions use supply pin 2. Check the pressure range, port and package against the ordering code before choosing a footprint.
- Connect the four pad pairs on [MS5525DSO](https://www.mouser.com/datasheet/2/418/6/ENG_DS_MS5525DSO_D20-786470.pdf#page=15) on the PCB, even though each pair appears as a single terminal. Join 1 to 3, 2 to 4, 11 to 13 and 12 to 14. Select SDA on pad 6 for I2C or SDI for SPI.
- On [BME280](https://www.bosch-sensortec.com/media/boschsensortec/downloads/datasheets/bst-bme280-ds002.pdf#page=38), [BME680](https://www.bosch-sensortec.com/media/boschsensortec/downloads/datasheets/bst-bme680-ds001.pdf) and [BMP280](https://www.bosch-sensortec.com/media/boschsensortec/downloads/datasheets/bst-bmp280-ds001.pdf), set pad 5 to `ADDR` for the I2C address strap or `SPI_SDO` for four-wire SPI output. On [MPL3115A2](https://www.nxp.com/docs/en/data-sheet/MPL3115A2.pdf), switch INT1 and INT2 to their `/OD` functions if firmware enables open-drain operation.
- [LV 25-P](https://www.lem.com/sites/default/files/products_datasheets/lv_25-p_v21.pdf#page=4) uses an external series resistor in its primary circuit. The M terminal supplies a measurement current. The symbol represents the electrical connections and does not simulate the transfer characteristic.

### Capacitive touch controllers

The 24 entries in `Sensor_Touch` use the same terminals in both body styles. The alternative drawings use a touch qualifier based on DIN EN 60617-7, 07-19-04. On fixed open outputs, a diamond with a bar above it denotes sourcing and one with a bar below it denotes sinking (12-09-04 and 12-09-05).

- [AT42QT1070](https://ww1.microchip.com/downloads/en/DeviceDoc/Atmel-9596-AT42-QTouch-BSW-AT42QT1070_Datasheet.pdf#page=4) defaults to seven keys and I2C. In standalone mode set MODE high and select OUT0 through OUT4 on pads 12, 17, 16, 15 and 14 for VQFN or 3, 8, 7, 6 and 5 for SOIC. OUT0 is the guard channel. Switching pin functions does not configure the device.
- On [AT42QT1110](https://ww1.microchip.com/downloads/en/DeviceDoc/Atmel-9520-AT42-QTouch-BSW-AT42QT1110_Datasheet.pdf), use either eleven keys, ten keys with SYNC, or seven keys with individual DETECT outputs. The software lets you select each pad separately. Choose a consistent mode.
- Check the [Infineon CapSense pin tables](https://www.infineon.com/assets/row/public/documents/30/49/infineon-cy8cmbr3002-cy8cmbr3102-cy8cmbr3106s-cy8cmbr3108-cy8cmbr3110-cy8cmbr3116-datasheet-en.pdf#page=9) before routing unused electrodes. At startup, AXRES shares pad 7 on CY8CMBR3002 and 3102, pad 18 on 3106S and 3116, pad 12 on 3108, and pad 14 on 3110. Keep that pad off ground during power-up. Confirm the revised QFN footprint against your board before updating an existing design.
- [MPR121](https://www.nxp.com/docs/en/application-note/AN3894.pdf) shares electrodes 4–11 with GPIO0–7 and LED0–7. The [regulator bypass](https://resurgentsemi.com/wp-content/uploads/2018/09/MPR121_rev5-Resurgent.pdf?d453f8&d453f8#page=4) requires VREG tied to VDD and a 1.71–2.75 V supply.
- [PCA8886](https://www.nxp.com/docs/en/data-sheet/PCA8886.pdf) and [PCF8883](https://www.nxp.com/docs/en/data-sheet/PCF8883.pdf) source current through P-channel switches. Place the load between OUT and ground. VREG is a regulator output for decoupling. PCF8883 has no fixed footprint. The filter offers SOIC-8 only, so verify a separate land pattern for WLCSP.

### Proximity sensors

All 36 `Sensor_Proximity` entries offer Standard and IEC 60617 views. Both use the same pad numbers and wire locations. The alternate drawings distinguish reflected light, interrupted beams and capacitive or inductive sensing.

**Check existing boards before replacing these symbols.** The following corrections change the pad numbers at existing wire locations. Refresh the symbol and footprint together, then verify the LED and detector nets on the board. Changing the drawing style alone keeps all connections intact.

- [BPR-105 and BPR-205](https://led.ystone.com.tw/ftp/Photo%20Interrupters-Reflective%20Type.pdf) use 1 for the anode and 2 for the cathode. Replace the old Everlight cutout footprint with `OptoDevice:Kodenshi_SG105`, or its `_Reverse` variant for the opposite mounting direction. The two LED pads exchange numbers. The detector stays on 3 and 4. BPR-105F has cathode 1 and anode 2 and keeps the through-hole Everlight footprint.
- [SG-107](https://www.kodenshi.co.jp/top/wp-content/uploads/2022/05/SG-107.pdf#page=3) and [SG-107F](https://www.alldatasheet.com/html-pdf/259150/KODENSHI/SG-107F/774/2/SG-107F.html) mark the emitter at pin 1. Pin 2 is the collector, 3 the cathode and 4 the anode. [SG-105](https://www.kodenshi.co.jp/top/wp-content/uploads/2022/05/SG-105.pdf#page=3) and [SG-105F](https://asset.conrad.com/media10/add/160267/c1/-/en/000399627DS01/datablad-399627-kodenshi-auk-reflectie-lichtsluis-sg-105fca-399627-1-stuks.pdf) mark the anode at pin 1. Confirm which part is fitted before updating a design.

For [LDC1312/14](https://www.ti.com/lit/ds/symlink/ldc1312.pdf#page=3) and [LDC1612/14](https://www.ti.com/lit/ds/symlink/ldc1612.pdf#page=4), connect ground to pin 8 even if the exposed pad is grounded. INTB is an active-low push-pull output. The LC terminals drive and sense the external resonator. On [APDS-9160-003](https://download.mikroe.com/documents/datasheets/APDS-9160-003%20Datasheet.pdf#page=2), wire LEDK to LDR when using the internal LED driver. On [RPR-0720](https://fscdn.rohm.com/en/products/databook/datasheet/opto/optical_sensor/photosensor/rpr-0720-e.pdf#page=2), check the separate VCSELA limits against VCC.

### Motion sensors

All 35 `Sensor_Motion` entries offer Standard and IEC 60617 views. In the IEC view, a diagonal separates the sensed quantity from the output. The labels a, ω, B and θ indicate acceleration, angular velocity, magnetic field and angle. The # sign indicates a digital output. Choose the pin functions for the bus and interrupt mode in use. Changing a pin label does not program the sensor.

**Check these parts before updating an existing board.**

- [LSM303D](https://www.st.com/resource/en/datasheet/lsm303d.pdf#page=50) uses five lands on each vertical edge and three on each horizontal edge. Replace the former four-per-edge footprint with `Package_LGA:LGA-16_3x3mm_P0.5mm_LayoutBorder3x5y` and check routing against the pin 1 mark.
- [MPU-9150](https://product.tdk.com/system/files/dam/doc/product/sensor/mortion-inertial/imu/data_sheet/mpu-9150-datasheet.pdf#page=39) requires a verified 4 × 4 mm LGA-24 land pattern. TIARA leaves the footprint blank. Check the centre keepout and routing restrictions in section 11.
- `KX122-1042` remains searchable with a **CHECK P/N** warning. The [original submission](https://gitlab.com/kicad/libraries/kicad-symbols/-/merge_requests/1545) points to a different part, KX112-1042. Confirm the ordering code and pinout before assigning a footprint or wiring this entry.

Review reserved connections when refreshing existing designs. [IIM-42652](https://product.tdk.com/system/files/dam/doc/product/sensor/mortion-inertial/imu/data_sheet/ds-000440-iim-42652-typ-v1.1.pdf#page=20) requires ground at pad 7. Pads 2, 3, 10 and 11 may float or connect to ground. [IIS3DWB](https://www.st.com/resource/en/datasheet/iis3dwb.pdf) allows ground or VDD_IO on pads 2 and 3, and open or VDD_IO on 10 and 11. [BNO055](https://www.bosch-sensortec.com/media/boschsensortec/downloads/datasheets/bst-bno055-ds000.pdf) exposes debug pins 7 and 8. Leave them unused for normal operation.

### Energy sensors

The 46 `Sensor_Energy` entries offer Standard and IEC 60617 views. The IEC measuring transducer shows P for power, E for energy or U for voltage, with # for digital output. Changing styles preserves pad numbers and wire locations. Choose the correct alert polarity, serial interface and GPIO mode to match the device configuration.

**Check these connections when updating a schematic.**

- [MCP39F521](https://ww1.microchip.com/downloads/en/DeviceDoc/20005442A.pdf#page=11) requires DR on pin 28 to float. TIARA now hides that pin and marks it as no-connect. Remove any existing wire to DR. Join COMMONB and COMMONA on pins 4 and 5, and connect exposed pad 29 to DGND.
- The [PAC1942-2](https://ww1.microchip.com/downloads/aemDocuments/documents/MSLD/ProductDocuments/DataSheets/PAC194X-Family-Data-Sheet-DS20006543.pdf#page=18) and [PAC1952-2](https://ww1.microchip.com/downloads/en/DeviceDoc/PAC195X-Family-Data-Sheet-20006539B.pdf#page=18) WLCSP drawings show **CHECK CH2**. In each datasheet, Table 3-2 assigns C1, D1, D2 and D3 to the second channel, while note 2 calls them inactive. TIARA retains the provisional signal locations and leaves the footprint blank. Confirm the ball assignments with Microchip before routing. The VQFN versions use different pads and a separate note.
- [INA260](https://www.ti.com/lit/ds/symlink/ina260.pdf#page=4) senses bus voltage on pin 12. Pin 13 may float or connect to ground. Pads 1–3 and 14–16 carry the current through the integrated shunt.
- On [ATM90E26-YU](https://ww1.microchip.com/downloads/aemDocuments/documents/OTH/ProductDocuments/DataSheets/Atmel-46002-SE-M90E26-Datasheet.pdf#page=9), select UTX and URX on 26 and 27 for UART operation. Tie CS high and SCLK low in that mode.

### Magnetic sensors

The 76 `Sensor_Magnetic` entries have Standard and IEC 60617 views. The transducer marks the input as B for magnetic flux density or θ for angle. The output mark is U for voltage or # for digital data. Both views keep the same wire endpoints.

**Check these connections when updating a schematic.**

- [DRV5033](https://www.ti.com/lit/ds/symlink/drv5033.pdf) switches need a pull-up on OUT. The [DRV5055-Q1](https://www.ti.com/lit/ds/symlink/drv5055-q1.pdf) has an analog output. OUT is pin 2 on DBZ and pin 3 on LPG.
- [AH1806-W](https://www.diodes.com/datasheet/download/AH1806.pdf) shows **CHECK PINS**. The SC59 drawing numbers the lone lead 2, while KiCad SC-59 numbers it 3. The imported symbol retains 2 as OUT and 3 as GND pending confirmation. Verify the physical pinout before assigning a footprint. For the SIP version AH1806-P, choose the footprint for the actual lead spacing.
- On [AS5048A and AS5048B](https://www.mouser.com/datasheet/2/588/AS5048_DS000298_4_00-1100510.pdf), ground TEST on pin 5 and remove any connections to pins 6–10. Those five pins are now hidden no-connects. On [Si7210 DFN](https://www.silabs.com/documents/public/data-sheets/si7210-datasheet.pdf#page=20), pads 3 and 7 are also no-connects.
- On [MT6701QT](https://www.magntek.com.cn/upload/pdf/202407/MT6701_Rev.1.8.pdf), pad 17 is now a separate passive exposed pad. Review the board connection when replacing a symbol that implicitly joined it to ground. On [MT6816CT](https://www.jht-tech.com/static/upload/file/20221220/1671515893168539.pdf), select MISO on pin 6 for SPI data out.

### Optical sensors

The 75 `Sensor_Optical` entries offer Standard and IEC 60617 views. Both use inward arrows for incident light. The alternatives use the light-sensitive resistor, photodiode and phototransistor conventions in 05-06-01, 05-06-02 and 05-06-04. The NPN emitter arrow points outwards. The eight-stage tubes use the photocathode and dynode conventions in 05-07-08 and 05-08-12. For sensors with an integrated converter, the diagonal box marks a digital output with # and an analog output with U.

**Review existing PCB connections before updating symbols.** The schematic wire locations for both diodes stay the same. Their pad numbers change.

| Part | Imported assignment | Updated assignment |
| --- | --- | --- |
| [SFH216](https://datasheet4u.com/pdf/486487/SFH216.pdf#page=1) | 1 K, 2 A | 1 A nearest the tab, 2 K. Use the TO-18 lens footprint. |
| [SFH2400](https://look.ams-osram.com/m/603400502021bc6b/original/FH-2400.pdf#page=9) | 1 K, 2 A | 1 K, 2 no-connect, 3 A on the SmartDIL footprint. |

- For [SFH2701](https://look.ams-osram.com/m/66950a6870611f5d/original/SFH-2701.pdf#page=8), the generic 1206 footprint replaces the unavailable castellated footprint. Check land dimensions against the recommended pattern before fabrication.
- For [onsemi J-series SiPMs](https://www.onsemi.com/pdf/datasheet/microj-series-d.pdf), connect T to a common ground or bias plane for heat dissipation. It groups the isolated balls. F is the fast signal. The diagram does not imply a DC connection between T and any signal.
- For [Lepton](https://groupgets-files.s3.amazonaws.com/lepton/Lepton%20Engineering%20Datasheet%20Rev%20400%20%28500-0659-00-09%29.pdf#page=71), leave 17 open during normal operation and remove any data or clock connections on 28, 29, 31 and 32. Rev 400 reserves those four pins. Use VoSPI for video and select VSYNC on 2 when enabled. The symbol has no default socket.
- [AS7262](https://look.ams-osram.com/m/663487deeb7089a7/original/AS7262-DS000486.pdf#page=4) and its AS7261 and AS7263 relatives drive the flash clock and chip selects. Select RX and TX on 11 and 12 for UART. For [AS72651](https://look.ams-osram.com/m/76ce4c0d80cd1565/original/AS7265x-DS000612.pdf#page=5), the pinout assumes firmware 11 or later.
- The two generic photomultiplier tubes have logical terminal names only. Check the socket wiring and the eight dynode connections against your tube before assigning a footprint.

### CERN gain, sense and reference pins

- The [INA821](https://www.ti.com/lit/ds/symlink/ina821.pdf#page=4)
  REF input is pad 6. The [INA828](https://www.ti.com/lit/ds/symlink/ina828.pdf#page=3)
  REF input is pad 5. Both were marked as outputs. Refresh the symbols
  and check that each reference net is driven.
- The INA821 gain resistor goes between 2 and 3. The package diagram,
  pin table and resistor placement description on page 4 agree. The
  mention of 1 and 8 in section 8.3.1 appears to be a documentation
  error. Those pins are the inverting input and positive supply.
- AD8276, AMP03GP, AMP03GS, INA105K, INA106, INA132, INA133 and INA134
  use reference input 1 and feedback sense input 5. Both pins were
  passive. Rerun ERC and check the sense connection.
  Keep pad 8 unconnected. The INA106 has gain 10 in the
  standard difference circuit. The other seven models have unity gain.

### CERN OPA amplifiers and buffers

**Check OPA818 pin 1 when refreshing an existing schematic.** TI's
[pin table](https://www.ti.com/lit/ds/symlink/opa818.pdf#page=3) reverses the logic stated in its
[electrical limits](https://www.ti.com/lit/ds/symlink/opa818.pdf#page=6) and
[layout example](https://www.ti.com/lit/ds/symlink/opa818.pdf#page=24). Both drawings use the latter
interpretation. High enables the amplifier and low powers it down.
Leave pin 6 open. Use pin 2 only for feedback. Its internal connection
to output 7 has limited current capacity.
Keep pins 2 and 7 on separate nets. The simulation model must account
for the [internal trace](https://www.ti.com/lit/ds/symlink/opa818.pdf#page=5),
measured at 0.8–1.7 Ω with the device off. The symbol adds no resistor.
Both pins follow the output classification in the pin table. TI describes
[core power-down](https://www.ti.com/lit/ds/symlink/opa818.pdf#page=14)
without specifying a high-impedance state for OUT.

- On the bottom-pad [OPA564AIDWP](https://www.ti.com/lit/ds/symlink/opa564.pdf#page=6), solder the
  newly exposed land 21 to V−. Pins 3 and 8 are active-high fault
  outputs. Pull pin 4 low to disable the output.
- On [OPA454](https://www.ti.com/lit/ds/symlink/opa454.pdf#page=3) and [OPA462](https://www.ti.com/lit/ds/symlink/opa462.pdf#page=3), pin 8 is E/D.
  Pin 1 is its common return. Pin 5 is an active-low open-drain flag.
  Connect the exposed pad to V−.
- On [OPA547](https://www.ti.com/lit/ds/symlink/opa547.pdf#page=1), [OPA548](https://www.ti.com/lit/ds/symlink/opa548.pdf#page=3) and [OPA549](https://www.ti.com/lit/ds/symlink/opa549.pdf#page=2),
  E/S accepts a shutdown request and reports thermal shutdown.
  Wire both output pins and both pairs of supply pins on OPA549.
- Check the current-sense resistor on [OPA541AM](https://datasheet.octopart.com/OPA541AM-Texas-Instruments-datasheet-8317528.pdf#page=3) and
  [OPA541AP](https://www.ti.com/lit/ds/symlink/opa541.pdf#page=3). Keep the sense lead separate
  from the drive output. On the AP package, route both output leads
  and all four supply leads.

The catalogue correction changes the manufacturer of
[OPA2673IRGV](https://www.ti.com/lit/ds/symlink/opa2673.pdf#page=5) to Texas Instruments.
It preserves the symbol and footprint references.

### CERN differential ADC drivers

**Review existing feedback and ground nets after updating the symbols.**
TIARA connects each signed feedback tap to its matching output only
when the symbol declares the pair. For example, on [ADA4930-1](https://www.analog.com/media/en/technical-documentation/data-sheets/ADA4930-1_4930-2.pdf#page=1)
the pairs are 10 and 4, and 11 and 1. On ADA4930-2 the channels have
separate pairs. Only the isolated thermal pad 25 is shared.
The CERN patches show the feedback paths in the default view and
omit TIARA's private connectivity properties.

- Leave pin 7 open on the [AD8475](https://www.analog.com/media/en/technical-documentation/data-sheets/AD8475.pdf#page=7) MSOP. The symbol now
  includes this missing contact. Leave pin 6 open on the
  [AD8476](https://www.analog.com/media/en/technical-documentation/data-sheets/AD8476.pdf#page=6) MSOP in either orientation.
- Pin 7 disables [ADA4922-1](https://www.analog.com/media/en/technical-documentation/data-sheets/ada4922-1.pdf#page=3) when low and
  [ADA4941-1](https://www.analog.com/media/en/technical-documentation/data-sheets/ada4941-1.pdf#page=3) when high. On the former, check the
  supplies on pins 3 and 6 and leave pin 1 open.
- On [ADA4945-1](https://www.analog.com/media/en/technical-documentation/data-sheets/ADA4945-1.pdf#page=23), MODE and both clamp pins are inputs.
  Drive DISABLE low to shut down. Wire pad 17 to the negative supply.
- Ground the exposed pad on [ADL5562](https://www.analog.com/media/en/technical-documentation/data-sheets/adl5562.pdf#page=7) and
  [ADL5565](https://www.analog.com/media/en/technical-documentation/data-sheets/adl5565.pdf#page=10). The ADL5565 datasheet confirms an internal
  ground connection. VCOM sets common mode on both parts.

**Review the ADL5562 footprint before layout.** The CP-16-22 exposed
pad measures 1.60 mm square nominally, with limits of 1.45 and
1.75 mm. The existing footprint uses 1.45 mm of copper. Verify the
ground connection, solder paste and mask with the assembler.
See [ADL5562 figure 48](https://www.analog.com/media/en/technical-documentation/data-sheets/adl5562.pdf#page=21).

### CERN high-speed comparators

**Check ADCMP582BCPZ pins 9 and 12 before powering an existing board.**
The old symbol marked them DGND. Both supply the output stage from
positive VCCO. Pin 15 is analog ground and pin 13 is VEE.
See [ADCMP582 figure 4 and table 5](https://www.analog.com/media/en/technical-documentation/data-sheets/ADCMP580_581_582.pdf#page=8).

- Check pin 8 on ADCMP573 and ADCMP582. It returns the latch
  terminations to VTT, normally VCCO minus 2 V. On
  [ADCMP573](https://www.analog.com/media/en/technical-documentation/data-sheets/adcmp572_573.pdf#page=6) the datasheet calls this pin
  VCCO/VTT because ADCMP572 uses the same package differently.
- The [ADCMP563 LFCSP](https://www.analog.com/media/en/technical-documentation/data-sheets/adcmp563_564.pdf#page=6)
  power unit now exposes pad 17. Connect it to VEE or leave it
  floating. The QSOP still has 16 pads.
- On [ADCMP603](https://www.analog.com/media/en/technical-documentation/data-sheets/adcmp603.pdf#page=7) and [ADCMP605](https://www.analog.com/media/en/technical-documentation/data-sheets/adcmp604_605.pdf#page=7) drive SDN low to shut down.
  Drive LE/HYS low to latch. TIARA groups exposed pad 13 with VEE
  on pins 3, 5, 9 and 11. Leave the pad floating or connect it to VEE.

### CERN comparator controls and amplifier feedback

**Connect both MAX912 ground pads.** Pins 3 and 14 still share one
schematic contact. A single wire reaches both pads in either view.
The combined label `14,3` identifies the pair.
The [MAX912](https://www.analog.com/media/en/technical-documentation/data-sheets/MAX912-MAX913.pdf#page=6) pin table covers both channels.

- On [MAX961](https://www.analog.com/media/en/technical-documentation/data-sheets/MAX961-MAX999.pdf#page=11), pin 3 is active-high shutdown. Ground this input
  for normal operation. Pin 5 is the ground return.
- On [AD829](https://www.analog.com/media/en/technical-documentation/data-sheets/ad829.pdf#page=1) and [AD844](https://www.analog.com/media/en/technical-documentation/data-sheets/ad844.pdf#page=1), pins 1 and 8 adjust offset.
  AD829 uses pin 5 for compensation. AD844 exposes the transimpedance
  node on 5. Check for supply or control nets on those pins.
- Check the ground plane connection to exposed pad 9 on AD8000,
  AD8099 and ADA4899-1. For ADA4817-1 and ADA4898-1 see the package
  instructions in the symbol description.
- TIARA joins the secondary feedback pad to the output internally on
  AD8000, AD8099, ADA4817-1 and ADA4899-1. Check the feedback resistor
  connection after updating a symbol.

### CERN comparators and exposed pads

**Check the full LTC2057 package code before updating a design.** CERN
previously used the same symbol for three different packages.
The [package drawings](https://www.analog.com/media/en/technical-documentation/data-sheets/2057f.pdf#page=2)
show which one needs a board connection.

- For the DFN, select `LTC2057HVHDD` or `LTC2057HVHDD [alt]`.
  **Route exposed pad 9 to V− on pad 4.** Check the board copper
  and netlist. The symbol keeps the two pads separate until wired.
- For SOIC-8 and MSOP-8, retain the corresponding `LTC2057xS8`
  orientation. Pin 5 is NC and omitted. All three packages use
  [shutdown control](https://www.analog.com/media/en/technical-documentation/data-sheets/2057f.pdf#page=22)
  on 1 relative to SDCOM on 8.
- On the [LT6105 DCB](https://www.analog.com/media/en/technical-documentation/data-sheets/6105fa.pdf#page=11)
  the manufacturer connects exposed pad 7 internally to V− on 3.
  TIARA models that connection. On the board, connect pad 7 to
  V− or leave it floating.
- The [LT1711 and LT1712](https://www.analog.com/media/en/technical-documentation/data-sheets/171112f.pdf#page=2)
  are 4.5 ns comparators. LT1711 has one channel and complementary
  outputs. LT1712 has two channels with separate latch inputs.
- For [LT1206CX8](https://www.analog.com/media/en/technical-documentation/data-sheets/1206fb.pdf#page=2),
  use the SO-8 package with V+ on 1 and 8. Ground 4 for normal
  operation. On the [LT1223](https://www.analog.com/media/en/technical-documentation/data-sheets/1223fb.pdf#page=9)
  and [LT1227](https://www.analog.com/media/en/technical-documentation/data-sheets/1227fb.pdf#page=9),
  pulling pin 8 low puts the output into high impedance.

### CERN gain, feedback and reference pins

On the [INA146](https://www.ti.com/lit/ds/symlink/ina146.pdf#page=3),
**check pins 5 and 8 before reusing a circuit**. Pad 5 is the gain
input RG. The previous label duplicated REF on pad 1. Pad 8 is the
first-stage output VO1. Rerun electrical rules checks after updating.

- The two [INA143](https://www.ti.com/lit/ds/symlink/ina143.pdf)
  layouts exchange resistor pairs. For gain 10, use inputs 2 (−)
  and 3 (+), sense 5 and reference 1. For gain 0.1, choose
  `INA143 [alt]` and use inputs 5 (−) and 1 (+), sense 2 and
  reference 3. Switching between Standard and IEC keeps the selected
  gain and all contacts in place.
- On the [INA2128U](https://www.ti.com/lit/ds/symlink/ina2128.pdf#page=3),
  sense pins 7 and 10 are inputs. Check the feedback paths from
  outputs 6 and 11. Both channels share supply pins 8 and 9.
- Connect [INA327](https://www.ti.com/lit/ds/symlink/ina327.pdf#page=2)
  pin 5 to V+ as well as pin 9. Pin 6 controls enable. The symbol
  keeps both supply contacts explicit.
- For [INA240AxD](https://www.ti.com/lit/ds/symlink/ina240.pdf#page=3)
  and [INA286](https://www.ti.com/lit/ds/symlink/ina286-q1.pdf#page=3),
  leave pad 4 floating or connect it to ground. The contact remains
  passive in both styles. The INA240 uses the SOIC pinout. Verify the
  suffix before selecting the gain.

### CERN dual amplifiers and current monitors

**Check the AD8222 package before replacing existing symbols.** The
[CERN catalogue](https://gitlab.com/ohwr/cern-kicad-libs/-/blob/91d41b8e333f38b67f7a79947e9d53bbd20ddf6b/CERN.sqlite)
uses the same symbol for two different footprints. The
[ordering guide](https://www.analog.com/media/en/technical-documentation/data-sheets/ad8222.pdf#page=23)
distinguishes the two packages.

- For AD8222BCPZ (CP-16-26), select `AD8222BCPZ` or `AD8222BCPZ [alt]`.
  **Wire EP on unit A to the negative supply.** The CERN footprint
  `QFN65P400X400X80-17N-S260` numbers that pad 17. The
  [pin table](https://www.analog.com/media/en/technical-documentation/data-sheets/ad8222.pdf#page=7)
  calls it 0. Check the footprint, routed copper and netlist. The
  symbol makes no implicit connection.
- For AD8222HACPZ (CP-16-19), keep the 16-terminal symbol. The
  `AD8222-` layouts also have 16 terminals and retain their taller
  drawings. Channel A uses RG1 on 2 and 3. REF1 and REF2 are inputs
  on 6 and 7. Check the drive on both reference nets.
- The [INA213](https://www.ti.com/lit/ds/symlink/ina213.pdf#page=15)
  `INA213xIDCK [alt]` drawing showed 10 kΩ input resistors. Both are
  now 20 kΩ, consistent with 1 MΩ feedback and gain 50 V/V. The DCK
  reference on pad 1 is an input on INA210, INA213 and INA214.

### CERN instrumentation amplifier reference pins

On both input orders of the
[AD8220](https://www.analog.com/media/en/technical-documentation/data-sheets/ad8220.pdf#page=9),
[AD8221](https://www.analog.com/media/en/technical-documentation/data-sheets/ad8221.pdf#page=9)
and [AD8236](https://www.analog.com/media/en/technical-documentation/data-sheets/ad8236.pdf#page=8),
REF on pad 6 is an input. The original symbols marked it as an output.
Refresh the symbols and rerun electrical rules checks on the reference
net. The pad numbers and external wire endpoints are unchanged.

### CERN duplicate pad corrections

**Review existing MAX40070ANA16 and LTC6090CS8E boards.** Refresh the
schematic and compare the netlist with the routed board. Updating the
library alone leaves existing copper unchanged.

- The [MAX40070ANA16 WLP](https://www.analog.com/media/en/technical-documentation/data-sheets/MAX40070-MAX40072.pdf#page=10)
  entry assigned B2 to both enable and OUT. Check that B2 goes to
  active-low enable and B3 goes to the open-drain output. A4 is the
  reference output. Check for an unintended short or an unrouted B3.
- The [LTC6090CS8E](https://www.analog.com/media/en/technical-documentation/data-sheets/6090fe.pdf#page=2)
  default drawing had a second thermal flag on pin 6 along the V+
  lead. Check for dangling wires there. Pin 6 is OUT, pin 5 is the
  open-drain flag and pin 8 is the active-low disable input. The
  exposed pad 9 connects internally to V− on pin 4.
- The alternate [INA181](https://www.ti.com/lit/ds/symlink/ina181.pdf#page=4)
  and [INA2180](https://www.ti.com/lit/ds/symlink/ina2180.pdf#page=5)
  entries each repeated output 1. Check that the retained output
  carries the intended net. Both INA2180 units still share supplies.
  Both INA181 input orders also change REF on pad 5 from passive
  to input. Check that the reference net is driven and rerun ERC.

### CERN alternate input orders and package wiring

**Recheck boards that use `LT6105xMS8 [alt]` or `TLV1701 [alt]`.**
Compare the routed nets with the manufacturer pin table before applying
power. Updating schematic symbols cannot reroute the board.

- The [AD8422ACP](https://www.analog.com/media/en/technical-documentation/data-sheets/ad8422.pdf#page=12)
  alternate now exposes pad 9. The default renames that pad from
  `-Vs` to `EP`. Check the land number against the footprint and
  review its net before updating the board. Connect the exposed pad
  to the negative supply or leave it unconnected. Rerun ERC.
- The [LT6105 MS8](https://www.analog.com/media/en/technical-documentation/data-sheets/6105fa.pdf#page=2)
  alternate used the six-lead DFN pinout. For MSOP-8, move IN+ from
  6 to 8, V− from 3 to 4, and OUT from 4 to 5. Remove the old EP
  connection on 7. Check for dangling wires. Pads 3, 6 and 7 are NC.
  If the fitted part is the DFN, select the DCB symbol and footprint.
- The [TLV1701 DBV](https://www.ti.com/lit/ds/symlink/tlv1701.pdf#page=5)
  alternate assigned IN+ to 3, IN− to 4 and OUT to 1. Both orders now
  use IN+ 1, IN− 3 and open-collector OUT 4. Check the pull-up network.
- On channel B of `ADA4817-2ACPZ [alt]` and `LTC6256CMS [alt]`, the
  original numbers agreed with the drawn polarity. TIARA corrected
  the names and left the connections in place.

### CERN amplifier and comparator control pins

**Check existing boards using `MAX40108ATA [alt]` before applying power.**
The old symbol mapped all six functions to the wrong pads. In particular,
it connected the supplies to pads 2 and 6, which the
[MAX40108 TDFN pin table](https://www.analog.com/media/en/technical-documentation/data-sheets/max40108.pdf#page=9)
requires leaving unconnected. Both input orders now use OUT 1, IN+ 3,
IN− 4, GND 5, VDD 7 and active-low SHDN 8. Refresh the schematic, update
the PCB and check each routed net against the package. Library updates
cannot repair existing copper.

The CERN footprint has a center land numbered 9. The pin table gives no
net for it. TIARA leaves it unassigned. Confirm the land pattern and
electrical treatment with the manufacturer before fabrication.

For the [ADCMP601](https://www.analog.com/media/en/technical-documentation/data-sheets/adcmp600_601_602.pdf#page=7),
pin 5 controls latching and hysteresis. Check any nets designed around the
old DIS name. Driving LE/HYS low latches the output.

### Current-sense amplifiers

**Check existing boards using `MAX44284HAUT [alt]` before applying power.**
The old alternate symbol assigned VDD to 6, OUT to 1 and active-low SHDN
to 5. The [manufacturer pin table](https://www.analog.com/media/en/technical-documentation/data-sheets/MAX44284.pdf#page=10)
and the standard symbol agree on VDD 1, OUT 5 and SHDN 6. Check the
saved symbol, update the board from the corrected schematic and compare
the routed nets at all three pads. Refreshing a library cannot repair a
board that was routed using the old numbers.

For the six-lead [INA190 DCK](https://www.ti.com/lit/ds/symlink/ina190.pdf#page=3)
and [INA199 DCK](https://www.ti.com/lit/ds/symlink/ina199.pdf#page=3),
pin 1 sets the output reference. The INA190 enable input exists only
on the DDF and RSW packages. Check the package when selecting a device
from a catalogue that lists the whole family.

Each default triangle and its optional IEC drawing use the same contacts.
The IEC view uses the general amplifier symbol without the infinite-gain
qualifier because each part has a fixed gain.

The 152 entries in `Amplifier_Current` offer Standard and IEC 60617 views. Switching views keeps the same external wire positions. For AD8213 the supply pins are on the first channel. Place the separate supply unit for INA2180 and INA4180.

**Check these connections when updating a board.**

- [INA240](https://www.ti.com/lit/ds/symlink/ina240.pdf#page=3) pad 4 on SOIC or 1 on TSSOP and [INA282 through INA286](https://www.ti.com/lit/ds/symlink/ina282.pdf#page=3) pad 4 can float or connect to ground. These pads are now visible. To retain an existing ground connection, wire the pad explicitly. [INA241](https://www.ti.com/lit/ds/symlink/ina241a.pdf#page=2) requires pad 4 grounded on all three packages. It stays tied to pad 2.
- [INA253](https://www.ti.com/lit/ds/symlink/ina253.pdf#page=3) requires pad 15 grounded. Leave 7 and 14 floating. Route SH+ and SH− to the amplifier inputs according to the selected filtering circuit.
- On [AD8218](https://www.analog.com/media/en/technical-documentation/data-sheets/AD8218.pdf), leaving VS open lets IN+ power the monitor. Select the supply function on IN+ or VS to match the circuit. [AD8219](https://www.analog.com/media/en/technical-documentation/data-sheets/AD8219.pdf) requires a connection on VS. [LTC6102](https://www.analog.com/media/en/technical-documentation/data-sheets/6102fe.pdf#page=10) uses VREG for bypassing only.
- [MAX471](https://www.analog.com/media/en/technical-documentation/data-sheets/MAX471-MAX472.pdf) exposes both shunt connections on each side. Join pads 2 and 3 together and pads 6 and 7 together on the board.
- On the three-lead [ZXCT1009F](https://www.diodes.com/datasheet/download/ZXCT1009.pdf), [ZXCT1107 and ZXCT1109](https://www.diodes.com/assets/Datasheets/ZXCT1107_10.pdf), KiCad SOT-23 pad 3 is the single lead. Use the package drawing to match the sense leads. For [ZXCT1010](https://www.diodes.com/datasheet/download/ZXCT1010.pdf), page 1 shows pin 4 toward the supply and pin 5 toward the load. The names in the page 2 table conflict with its descriptions. The symbol follows the drawing and preserves the previous polarity.

### Temperature sensors

The 120 entries in `Sensor_Temperature` have Standard and IEC 60617 views. In the IEC view, a diagonal stroke across a resistor indicates a variable resistance. The positive temperature coefficient is marked +t. Integrated sensors use a conversion box with the measured quantity on the upper left and the output on the lower right. The digital potentiometer [DS1804](https://www.analog.com/media/en/technical-documentation/data-sheets/DS1804.pdf) retains its original library identifier for existing schematics.

- [DS1621](https://www.analog.com/media/en/technical-documentation/data-sheets/DS1621.pdf) and its S and V variants use two-wire communication. On [DS28EA00](https://www.analog.com/media/en/technical-documentation/data-sheets/DS28EA00.pdf#page=5), select DONE and EN for a sequence detection chain.
- Leave [KTY82](https://www.ic-components.fi/files/db/KTY82-110%2C235.pdf#page=1) substrate pin 3 floating. On KTY83, KTY84 and KTY85 the marked end is negative. Platinum RTD entries are generic two-wire devices. Choose the footprint for the probe or connector in use.
- [MCP9601](https://ww1.microchip.com/downloads/aemDocuments/documents/MSLD/ProductDocuments/MCP960X-Data-Sheet-20005426.pdf#page=17) uses separate pad numbers on a common ground connection. This includes 10, 18 and exposed pad 21. Refresh the PCB from the schematic and check all eight pads if replacing the combined pad name.
- On [TMP116](https://www.ti.com/lit/ds/symlink/tmp116.pdf#page=36) and [TMP117](https://www.ti.com/lit/ds/symlink/tmp117.pdf#page=35) WSON packages, TI recommends leaving the thermal pad unsoldered for best accuracy. If soldered, leave it floating or ground it. For [TMP20](https://www.ti.com/lit/ds/symlink/tmp20.pdf#page=3), pad 2 shares the ground connection with 5 in SC70 and 6 in SOT-563.
- **Si705x requires a land pattern check.** The [Si705x drawing](https://www.farnell.com/datasheets/2245061.pdf#page=21) specifies a 1.6 × 2.5 mm thermal land. The nearest generic KiCad DFN has a 1.5 × 2.4 mm land. The footprint filter suggests this pattern for comparison and leaves the default empty. Solder the paddle to a floating land. Leave 3 and 4 open or connect them to VDD. Do not ground them.

### Current sensors

All 261 entries in `Sensor_Current` offer Standard and IEC 60617 views. Read the divided square from upper left to lower right. I denotes current, U voltage and B magnetic flux density. The A136x parts sense a magnetic field and need an external current path. Arrows on multiple primary windings indicate positive current direction.

- **Check the lead form and suffix.** [ACS770](https://www.allegromicro.com/-/media/files/datasheets/acs770-datasheet.pdf) sensors use different current ranges even when the footprints match. For [ACS780](https://www.allegromicro.com/~/media/files/datasheets/acs780-datasheet.pdf) and [ACS781](https://www.allegromicro.com/~/media/files/datasheets/acs781-datasheet.pdf) 150 A models, the 150 A rating is transient. The continuous rating is 100 A.
- **Use footprint pad numbers when wiring.** The [ACS711 EX](https://www.allegromicro.com/~/media/files/datasheets/acs711-datasheet.pdf) has twelve contact positions. KiCad combines each pair of primary contacts into one pad, so contacts 5 through 12 map to pads 3 through 10. On the [CKSR 50-NP/SP1](https://www.lem.com/sites/default/files/products_datasheets/cksr_50-np_sp1_v3.pdf) the shared footprint has no leads at positions 1, 2, 9 and 10. Leave those pads open.
- **Check the supply before changing variants.** [HX /SP2](https://www.lem.com/sites/default/files/products_datasheets/hx_3_50-p_sp2_series.pdf) uses a single positive rail and both pins 1 and 2 at ground. Standard dual-supply HX parts use a negative rail on pin 1. The [HO /SP33](https://www.lem.com/sites/default/files/products_datasheets/ho-np-sp33-1000-series-v7.pdf) family runs at 3.3 V.
- **Select the order code from the datasheet.** Existing KiCad identifiers remain usable. For the [ACS710](https://www.allegromicro.com/~/media/files/datasheets/acs710-datasheet.pdf), [ACS716](https://www.allegromicro.com/~/media/files/datasheets/acs716-datasheet.pdf), [ACS720](https://www.allegromicro.com/~/media/files/datasheets/acs720-datasheet.pdf) and [ACS726](https://datasheet.octopart.com/ASEK726LLF-40B-T-Allegro-datasheet-27840814.pdf) entries whose names differ from the selection table, the description gives the corresponding manufacturer code.

### Analog signal processing

All 22 entries in `Analog` have Standard and IEC 60617 views. Both use the same terminals. The LF398 Standard view retains the triangle, and the IEC view uses a rectangle marked S/H.

- **Choose a channel function.** Each [AD5593R](https://www.analog.com/media/en/technical-documentation/data-sheets/AD5593R.pdf) channel can show ADC input, DAC output, digital input, push-pull output or open-drain output. Pin 8 can show an external reference input or the internal reference output. Selecting a pin function describes the intended wiring. Firmware must still program the device.
- **Check the logic reference.** [LF398](https://www.ti.com/lit/ds/symlink/lf398-n.pdf#page=14) samples when the logic input is high relative to LREF and holds when it is low. The eight-pin packages use pins 8 and 7 for these signals. SOIC-14 uses pins 11 and 10.
- **Distinguish the gain controls.** [PGA112 and PGA113](https://www.ti.com/lit/ds/sbos424c/sbos424c.pdf) share a pad map but have different gain steps. Pin 3 can represent CH0 or VCAL. For [PGA281](https://www.ti.com/lit/ds/symlink/pga281.pdf#page=6), G3 through G0 select the input gain and G4 selects an output multiplier of 1 or 1.375. EF goes high on a fault.
- **Check the board layout.** TI calls the PGA112 and PGA113 package DGS VSSOP-10. KiCad uses `TSSOP-10_3x3mm_P0.5mm` for this pad arrangement. Both use 0.5 mm pitch and 1.45 × 0.30 mm lands. The KiCad rows are 4.30 mm apart, compared with 4.40 mm in the [TI example layout](https://www.ti.com/lit/ds/sbos424c/sbos424c.pdf#page=56). Check the land pattern before fabrication.

### Switched-capacitor regulators

All 40 entries in `Regulator_SwitchedCapacitor` offer Standard and IEC 60617 views. Both use the same pad numbers and wire endpoints.

**Check older LT1054 boards before updating.** Previous versions of `LT1054xSW` applied the eight-pin numbering to a 16-pad footprint. In the [wide SOIC](https://www.analog.com/media/en/technical-documentation/data-sheets/LT1054-1054L.pdf#page=2), the eight functions move from pins 1 through 8 to pads 3 through 6 and 11 through 14, in order. Compare each net with the package drawing before fabricating or reusing a board. The eight-pin `LT1054` and `LT1054L` keep their pad numbers.

- On the [MAX1044](https://www.analog.com/media/en/technical-documentation/data-sheets/icl7660-max1044.pdf), pin 1 is BOOST. On the ICL7660, it has no connection.
- The [LM2665](https://www.ti.com/lit/ds/symlink/lm2665.pdf#page=3) defaults to a voltage doubler. For split operation, select `SPLIT_OUT` on pin 1 and `SPLIT_IN` on pin 5 together. The two choices are independent in the editor.
- The adjustable [LTC1751](https://www.analog.com/media/en/technical-documentation/data-sheets/1751f.pdf) takes feedback on pin 1. Select the open-drain PGOOD function there for the fixed 3.3 V and 5 V versions.
- On the [TPS60500](https://www.ti.com/lit/ds/symlink/tps60503.pdf#page=3), connect FB through a divider. On the TPS60501 through TPS60503, connect FB directly to OUT. Check the DGS land pattern before fabrication. KiCad’s TSSOP-10 has 4.30 mm row spacing, while the [TI example layout](https://www.ti.com/lit/ds/symlink/tps60503.pdf#page=30) uses 4.40 mm.

### Video and display interfaces

The 32 reviewed entries in `Video` offer Standard and IEC 60617 views. Each pair uses the same pad numbers and wire endpoints.

- **Review existing designs.** The [ADV7280](https://www.analog.com/media/en/technical-documentation/data-sheets/ADV7280.PDF#page=11) uses pads 17, 18, 22 and 23 for AIN1 through AIN4 respectively. Older drawings duplicated AIN2. On the [SAA7182](https://rcl-radio.ru/wp-content/uploads/2014/11/SAA7182.pdf#page=4), pin 37 accepts RTCI. The [MB88303P](https://bitsavers.trailing-edge.com/components/fujitsu/_dataBooks/1987_Fujitsu_8_16_Bit_Microprocessors_Microcomputers_Peripherals.pdf#page=691) has three open-drain outputs DO0 to DO2 on pins 2 to 4.
- **Choose a pin function.** [AD9891 and AD9895](https://www.analog.com/static/imported-files/data_sheets/AD9891_9895.pdf#page=7) share a ball grid. Only the AD9895 uses E1 and E2 for data. F2 carries D0 on AD9891, D2 on AD9895, or serial readback on either device. Set the sync direction to match the operating mode.
- **Check the transmitter configuration.** For the [TFP410](https://www.ti.com/lit/ds/symlink/tfp410.pdf#page=3), select the address and serial bus functions when using I²C. Ground pad 34 and the exposed pad. Leave pad 49 open or tie it high. Choosing a pin label does not program the chip.
- **Match the exact package.** MAX310 and MAX311 use the 16-pin layout here. Their 18-pin SO packages have different numbering. The TDA8501 filter covers the wide SO-24 version only. The CX7930, ICX415AQ and TDA7260 require a separately checked footprint. In particular, the [TDA7260](https://www.pilianidis.gr/images/sync_products/03-TDA7260/03-TDA7260.pdf) needs a 400 mil DIP-20.

### Thyristors and triacs

All 52 entries in `Triac_Thyristor` offer Standard and IEC 60617 views. Both drawings keep the same external wire endpoints.

- **Check the tab.** The [Z01](https://www.st.com/resource/en/datasheet/z01.pdf) connects tab 4 to A2 on pad 2. The [X02](https://www.st.com/resource/en/datasheet/x02.pdf) connects both pads to the anode. The [CT401T](https://www.jscj-elec.com/gallery//file/CT401T-600%20SOT-223-3LK%20V1.pdf) drawing identifies three leads. Select a footprint only after confirming the tab connection for your device.
- **Match the suffix.** [BTA16 and BTB16](https://www.st.com/resource/en/datasheet/bta16.pdf) have insulated and non-insulated tabs respectively. ST DS2114 gives conflicting gate trigger currents for 600C and omits 800C from its selector. Verify the exact part before using either C grade. BW, CW and SW devices specify triggering in quadrants I to III.
- **Check the pin order.** The six generic triacs list terminals in pad order in their names. The [BT169](https://media.digikey.com/pdf/Data%20Sheets/NXP%20PDFs/BT169_Series.pdf) uses A, G, K. The [TIC106](https://www.dena-de.com/uploads/shop/recursos/TIC106.pdf) uses K, A, G.

### Digital potentiometers

The 65 entries in `Potentiometer_Digital` have Standard and IEC 60617 views. Each view preserves the external connection points for the same part and unit.

- **Check existing boards.** The [DS1267](https://www.analog.com/media/en/technical-documentation/data-sheets/DS1267.pdf#page=1) SOIC needs the wide 300 mil package. The old 3.9 mm footprint is too narrow. SOUT is the analog wiper connection for stacked operation. COUT is the digital cascade output.
- **Place the control unit.** MCP44xx units A through D contain the four resistor networks. Unit E carries the bus and supply pins. On [MCP4441 and MCP4461](https://ww1.microchip.com/downloads/en/DeviceDoc/22265a.pdf#page=39) pad 14 is active-low EEPROM write protection. On [MCP4431 and MCP4451](https://ww1.microchip.com/downloads/en/DeviceDoc/22267A_MCP4431.pdf#page=39) it is unused.
- **Select the bus.** On the [MCP41U83](https://ww1.microchip.com/downloads/aemDocuments/documents/APID/ProductDocuments/DataSheets/MCP41U83-Data-Sheet-DS20007000.pdf#page=21), connect SPI2C to DGND for SPI or to VDD for I²C. Select the corresponding functions on pads 1–4 of the 7N package or 2–5 of the ST package. Check the 7N land pattern against the manufacturer's drawing on page 78. TIARA leaves the footprint unassigned.
- **Check uncertain pins.** The [MCP4251](https://ww1.microchip.com/downloads/aemDocuments/documents/OTH/ProductDocuments/DataSheets/22060b.pdf#page=31) cover and Table 3-1 disagree on write protection. The symbol follows the table. The unused pads remain accessible for the rail connections described in section 3.11. Verify the package before relying on them.
- **Choose the exposed pad connection.** On [AD5272 and AD5274](https://www.analog.com/media/en/technical-documentation/data-sheets/AD5272_5274.pdf#page=10) in LFCSP, leave EP open or connect it to VSS. Earlier drawings stacked both connections.

### Transistor power modules

All 35 entries in `Transistor_Power_Module` offer Standard and IEC 60617 views. The IEC drawing identifies the inverter, bridge rectifier, brake chopper, driver and thermistor where present. These function symbols do not model switching behavior.

- **Review existing gate wiring.** On [FS75R07N2E4](https://www.infineon.com/assets/row/public/documents/24/49/infineon-fs75r07n2e4-datasheet-de.pdf#page=8) and the [Littelfuse XN2MM family](https://www.mouser.com/datasheet/2/240/littelfuse_power_semiconductor_igbt_module_mg1275w-466990.pdf#page=5), the auxiliary emitter leads E1 to E6 use even pads 2 through 12. E2, E4 and E6 share the negative rail internally. Older symbols stacked pads 8 and 12 on pad 4. Check those two newly exposed returns when updating a schematic.
- **Distinguish the DC links.** The [XBN2MM](https://www.mouser.com/datasheet/2/240/Littelfuse_Power_Semiconductor_IGBT_Module_MG1275W-466934.pdf#page=7) has a rectifier on pads 21 and 23 and an inverter on 22 and 24. The control returns marked AUX have their own physical leads. The [EasyPACK 1B FS25](https://www.infineon.com/dgdl/Infineon-FS25R12W1T7-DataSheet-v02_00-EN.pdf?fileId=5546d46270c4f93e0170f188efca7334#page=12) uses EU, EV and EW for the lower emitters with the phase nodes as high-side references.
- **Check the input polarity.** All seven STGIPS entries use active-high HIN. LIN is active high on STGIPS10C60-H, STGIPS10K60A and STGIPS10K60A2. It is active low on STGIPS10K60T, STGIPS14K60, STGIPS14K60T and STGIPS20K60. OUTU, OUTV and OUTW are floating driver references.
- **Check pads 15 and 16.** On [STGIPS10K60A](https://datasheet.octopart.com/STGIPS10K60A-STMicroelectronics-datasheet-12510368.pdf#page=3) and A2 they are the thermistor terminals. On [STGIPS10K60T](https://www.igbt-modules-semiconductor.com/files/c1/stgips10k60t.pdf#page=3) and STGIPS14K60T they provide shutdown and a ground-referenced thermistor. On the other three modules pad 15 combines shutdown with an open-drain fault output, and pad 16 is the comparator input. Selecting a pin function changes its electrical rules in TIARA.

### Microchip PIC10

Each of the 24 `MCU_Microchip_PIC10` parts offers Standard and IEC 60617 views. Select a pin function to use ICSP, reset, a timer or a device-specific peripheral. GP3 and RA3 remain input only. Eight-lead parts include hidden NC pads 1 and 6. The DFN drawing exposes pad 9 separately without assuming a connection to VSS.

The [PIC10F200 family](https://ww1.microchip.com/downloads/en/devicedoc/40001239F.pdf#page=2) adds comparator functions on the 204 and 206. The [PIC10F220 and 222](https://ww1.microchip.com/downloads/en/DeviceDoc/41270E.pdf#page=3) have two external ADC inputs and 16 and 23 bytes of SRAM respectively. The [PIC10F320 and 322](https://ww1.microchip.com/downloads/aemDocuments/documents/MCU08/ProductDocuments/DataSheets/PIC10%28L%29F320-322-Data-Sheet-40001585E.pdf#page=3) use RA pins and add PWM, logic and waveform functions.

### Microchip PIC12

All 114 `MCU_Microchip_PIC12` entries offer Standard and IEC 60617 views. Select a pin function for the intended peripheral and check the device configuration registers for alternative pin assignments. GP3 or RA3 remains input only. The 21 MC package variants have a separate passive connection for exposed pad 9.

- [PIC12F752 and HV752](https://ww1.microchip.com/downloads/en/DeviceDoc/40001576D.pdf#page=3) use RA0 through RA5. The pad numbers and wire positions are unchanged.
- [PIC12CE673 and CE674](https://ww1.microchip.com/downloads/en/DeviceDoc/30561b.pdf#page=1) have 16 bytes of data EEPROM. The [PIC12F519](https://ww1.microchip.com/downloads/en/DeviceDoc/41319B.pdf#page=4) has 64 bytes of data Flash.
- The library retains the name `PIC12LF1840T48-xST` for existing circuits. Its [PIC12LF1840T48A datasheet](https://ww1.microchip.com/downloads/en/DeviceDoc/40001594C.pdf#page=289) shows readback on DATA in advanced mode. Pad 9 is bidirectional and RFOUT on pad 7 is an output. The radio supply and return are separate from the MCU supply and return.

### Microchip AVR Dx

All 50 `MCU_Microchip_AVR_Dx` entries offer Standard and IEC 60617 views. PF6 is input only in both reset and GPIO modes. UPDI supports traffic in both directions. Use the pin selector for serial, timer, clock, event, logic and analog functions. Device firmware must configure the corresponding route and peripheral.

- The [DA family](https://ww1.microchip.com/downloads/en/DeviceDoc/AVR32DA28-32-48-Data-Sheet-40002228B.pdf#page=2) offers touch sensing. The [DB family](https://ww1.microchip.com/downloads/en/DeviceDoc/AVR32DB28-32-48-DataSheet-DS40002301A.pdf#page=2) has two or three op amps and a separate VDDIO2 supply for PORTC.
- Pin choices were checked using the [Microchip AVR-Dx device pack](https://packs.download.microchip.com/) version 2.8.343 and the family datasheets. The pack lists TCB4 on PC6 for the AVR32DA48. Its TCBROUTEA register only supports TCB0 through TCB3. The TCB4 output is available on 64-pin devices.

### Intel386 EX

Use the Intel-specific 132-pin PQFP for `I386EX_PQFP`. [Intel’s package table](https://datasheets.chipdb.org/Intel/x86/386/datashts/27242004.PDF#page=5) leaves pad 103 unconnected. The 144-pin TQFP has a different pin map. D16 identifies the external data bus on the 32-bit CPU.

The [signal table](https://datasheets.chipdb.org/Intel/x86/386/datashts/27242004.PDF#page=8) describes pad 113 as an input with an open-drain driver in DMA mode. The shared symbol uses bidirectional for that pad. Select EOP for the open-drain output role or CTS1 for the serial input, which needs an external pull-up. BUSY low at the falling edge of RESET selects self-test on pad 92.

The [HOLD table](https://users.wpi.edu/~rjduck/TS3300/27248502.pdf#page=538) distinguishes outputs that release the bus from strobes that stay driven high. The IEC drawing marks the five Schmitt inputs with hysteresis symbols.

### Intel and Innovasic 186 and 188 processors

The D16 and D8 marks identify the width of the **external data bus**. Both families have a 16-bit CPU. On the [80186 and 80188](https://datasheets.chipdb.org/Intel/x86/8018x/datashts/27243002.PDF#page=5), pad 64 carries BHE and S7 or S7 alone. On the [CMOS XL devices](https://datasheets.chipdb.org/Intel/x86/8018x/datashts/27243104.PDF#page=19), that pad carries BHE or refresh. Select the function that matches the fitted device and bus mode.

Use the TIARA footprint library for these 68-pin parts. The PLCC has pin 1 at the end of the left row in board view. A PLCC numbered from the middle of a side would misroute the bus. The [military PGA](https://datasheets.chipdb.org/Intel/x86/8018x/datashts/80186/27127602.pdf#page=4) uses two rows around the perimeter, with pin 1 at the lower left. Check the package and assembly clearances against the exact order code before fabrication. The M80C186 QFP uses a different pin map.

### Intel 8080 and 808x processors

The [8080 and 8080A](https://bitsavers.org/components/intel/MCS80/98-153B_Intel_8080_Microcomputer_Systems_Users_Manual_197509.pdf#page=75) release the address bus during HOLD. D0–D7 are bidirectional. Their selectable status labels describe the [SYNC phase](https://bitsavers.org/components/intel/MCS80/98-153B_Intel_8080_Microcomputer_Systems_Users_Manual_197509.pdf#page=20). The processor still uses the same eight wires for data.

Use separate minimum and maximum mode entries for the [8086](https://datasheets.chipdb.org/Intel/x86/808x/datashts/8086/231455-006.pdf) and [8088](https://datasheets.chipdb.org/Intel/x86/808x/datashts/8088/231456-006.pdf). MIN_HI and MAX_LO on pin 33 show the required strap. Both `8088` and `8088_Min_Mode` use the minimum-mode drawing. DEN is active low. Pin 28 uses opposite memory and I/O levels on the two processors.

The [8087](https://datasheets.chipdb.org/Intel/x86/808x/datashts/8087/205835-007.pdf) reads the host queue status. Its address and status lines also drive the bus during coprocessor cycles. Leave pads 17, 18, 29 and 30 disconnected.

### Intel MCS-48

The eight DIP-40 symbols in `MCU_Intel` use the [Intel MCS-48 pin table](https://bitsavers.org/components/intel/_dataBooks/1988_Intel_Embedded_Controller_Handbook_Volume_I_8-Bit.pdf#page=102). T0 can drive a clock. T1 accepts an event counter input. For [external clock drive](https://bitsavers.org/components/intel/_dataBooks/1988_Intel_Embedded_Controller_Handbook_Volume_I_8-Bit.pdf#page=110), select CLKIN on X1 and its opposite phase on X2. The 8035, 8039 and 8040 require external program memory.

Use P2.0 through P2.3 and the PROG output strobe for the 8243 expander. On the 8748 and 8749, PROG also accepts a programming pulse. The `_LO_H` selections reflect the [HMOS programming](https://bitsavers.org/components/intel/_dataBooks/1988_Intel_Embedded_Controller_Handbook_Volume_I_8-Bit.pdf#page=122) and [verification](https://bitsavers.org/components/intel/_dataBooks/1988_Intel_Embedded_Controller_Handbook_Volume_I_8-Bit.pdf#page=125) diagrams. Check the exact device suffix and package before programming. The [early 8748](https://bitsavers.org/components/intel/8048/1980_MCS-48_Users_Manual.pdf#page=158) has different requirements.

### Intel MCS-51

The five HMOS DIP-40 parts in `MCU_Intel` have Standard and IEC 60617 views. For an [external oscillator](https://datasheets.chipdb.org/Intel/MCS51/DATASHTS/27231802.PDF#page=5), select CLKIN on XTAL2 and connect XTAL1 to ground. For a crystal, keep the default XTAL1 input and XTAL2 output. The ROMless P8031AH requires external code memory and EA tied low.

On Port 0, select AD0 through AD7 for the multiplexed bus. Choose the OD functions for open-drain outputs with external pull-ups. In [serial mode 0](https://bitsavers.org/components/intel/_dataBooks/1988_Intel_Embedded_Controller_Handbook_Volume_I_8-Bit.pdf#page=166), RXD carries data in both directions and TXD drives the clock. Only P8052AH and P8752BH offer T2 and T2EX.

On P8751BH and P8752BH, choose ALE during normal operation or the [programming pulse input](https://datasheets.chipdb.org/Intel/MCS51/DATASHTS/27231802.PDF#page=17) on pin 30 during programming. The VPP supply option on pin 31 belongs to these two EPROM devices.

### Microchip 8051

All 15 entries in `MCU_Microchip_8051` offer Standard and IEC 60617 views. On the [AT89C2051](https://ww1.microchip.com/downloads/en/DeviceDoc/doc0368.pdf#page=3) and [AT89C4051](https://ww1.microchip.com/downloads/en/DeviceDoc/doc1001.pdf#page=3), P1.0 and P1.1 double as comparator inputs. These pins require external pull-ups when used as digital I/O. The [AT89S2051 and S4051](https://ww1.microchip.com/downloads/en/DeviceDoc/doc3390.pdf#page=3) also support serial programming and a PWM output on P3.5.

The three `AT89x51xx` keys follow the [AT89S51 pinout](https://ww1.microchip.com/downloads/en/DeviceDoc/doc2487.pdf#page=2). During programming the device receives MOSI and SCK and drives MISO. The external bus drives the read and write strobes. RST accepts an active-high reset and can drive high after a watchdog timeout. XTAL2 is the oscillator output.

### Microchip AT90

All 19 parts in `MCU_Microchip_AVR` have Standard and IEC 60617 views. Pin choices depend on the device and package.

- [AT90CAN](https://ww1.microchip.com/downloads/en/DeviceDoc/doc7679.pdf#page=5) transmits on PD5 and receives on PD6. Programming uses PE0 and PE1.
- [AT90PWM1](https://ww1.microchip.com/downloads/en/DeviceDoc/doc4378.pdf#page=68) uses PD2 and PD3 for alternate SPI data and serial programming. Select the function to set its electrical direction.
- [AT90USB82 and 162](https://ww1.microchip.com/downloads/en/DeviceDoc/doc7707.pdf#page=3) share D+ and D− with PS/2 clock and data. For [64-pin USB parts](https://ww1.microchip.com/downloads/en/DeviceDoc/doc7593.pdf#page=246), only the AT90USB647 and 1287 offer the host signals UID and UVCON.

### Microchip PIC24

All seven `MCU_Microchip_PIC24` parts have Standard and IEC 60617 views. Pin choices reflect the package and voltage variant. Select the function that matches the peripheral configuration.

- On the [PIC24FV32KA304](https://ww1.microchip.com/downloads/en/devicedoc/39995c.pdf#page=6), pin 7 connects to the regulator capacitor. INT2 uses pin 10 and OC1 uses pin 43. RA5 is input only.
- On the [PIC24FJ256DA210](https://ww1.microchip.com/downloads/en/DeviceDoc/39969b.pdf#page=31), VUSB powers the USB transceiver. VBUS senses the bus voltage on RF7.
- The [GA306 QFN](https://ww1.microchip.com/downloads/aemDocuments/documents/OTH/ProductDocuments/DataSheets/30009996g.pdf#page=391) has a 7.15 mm square exposed pad. It is a separate passive terminal (65) because the package drawing does not specify an internal connection. Check the board connection with Microchip. TQFP parts have 64 terminals.

### Microchip PIC32

All 17 `MCU_Microchip_PIC32` entries have Standard and IEC 60617 views. Pin choices distinguish the GPIO direction from that of the selected peripheral.

- On [PIC32MK GPD and GPE](https://ww1.microchip.com/downloads/en/DeviceDoc/PIC32MK_GP_MC_Familly_Datasheet_60001402G.pdf#page=6), connect VBAT to VDD as specified in note 7. RC13 and RB8 are input only in GPIO mode. SOSCO drives the crystal on pad 74.
- On the [PIC32MM QFN](https://ww1.microchip.com/downloads/en/DeviceDoc/PIC32MM0064GPL036-Family-Data-Sheet-DS60001324C.pdf#page=6), pad 1 is RB0. The thermal pad has no internal electrical connection.
- [MX1xx](https://ww1.microchip.com/downloads/en/DeviceDoc/PIC32MX1XX2XX-28-36-44-PIN-DS60001168K.pdf#page=12) and [MX2xx](https://ww1.microchip.com/downloads/en/DeviceDoc/PIC32MX1XX2XX-28-36-44-PIN-DS60001168K.pdf#page=13) parts with 16 or 32 KiB of Flash lack programming channel 4. Only the MX2xx group has USB.
- The [MX575 entries](https://ww1.microchip.com/downloads/en/DeviceDoc/60001156J.pdf#page=5) target TQFP-64. A QFN board needs a separate exposed pad. On the [MX795](https://ww1.microchip.com/downloads/en/DeviceDoc/60001156J.pdf#page=30) and MX575, RG2 and RG3 are inputs in GPIO mode and bidirectional for USB.

### Microchip SAM V71

All three `MCU_Microchip_SAMV` symbols use LQFP-144 and offer Standard and IEC 60617 views. Pin 3 supplies the regulator output. NRST is active low and bidirectional. The [schematic checklist](https://ww1.microchip.com/downloads/aemDocuments/documents/MCU32/ProductDocuments/DataSheets/SAM-E70-S70-V70-V71-Family-Data-Sheet-DS60001527.pdf#page=1953) specifies the negative reference connection and the USB bias circuit.

Use the selectable functions to distinguish JTAG from SWD and MII from RMII. The [revision history](https://ww1.microchip.com/downloads/aemDocuments/documents/MCU32/ProductDocuments/DataSheets/SAM-E70-S70-V70-V71-Family-Data-Sheet-DS60001527.pdf#page=1978) deprecates the SDRAM controller, so the pin choices omit its signals.

### Microchip SAM E

All 16 `MCU_Microchip_SAME` symbols offer Standard and IEC 60617 views. Pin functions depend on the package and silicon revision.

- On E51, E53 and E54, connect the buck inductor between VSW and VDDCORE as shown in the [supply diagrams](https://ww1.microchip.com/downloads/aemDocuments/documents/MCU32/ProductDocuments/DataSheets/SAM-D5x-E5x-Family-Data-Sheet-DS60001507.pdf#page=44). On E53 QFN-64, pad 65 is now a separate passive terminal. [Microchip recommends grounding the exposed pad](https://ww1.microchip.com/downloads/aemDocuments/documents/MCU32/ProductDocuments/DataSheets/SAM-D5x-E5x-Family-Data-Sheet-DS60001507.pdf#page=1949). Check its connection when updating an existing design.
- The E70 parts here use revision A, which [lacks I²S](https://ww1.microchip.com/downloads/en/DeviceDoc/80000767C.pdf#page=19). The E70J LQFP-64 keeps its physical DM and DP labels, but [USB is unavailable](https://ww1.microchip.com/downloads/en/DeviceDoc/80000767C.pdf#page=34). Its two extra UART transmit choices follow the [64-lead pinout](https://ww1.microchip.com/downloads/aemDocuments/documents/MCU32/ProductDocuments/DataSheets/SAM-E70-S70-V70-V71-Family-Data-Sheet-DS60001527.pdf#page=38).

### Microchip SAM L21

All 20 `MCU_Microchip_SAML` symbols support Standard and IEC 60617 views. VDDCORE is the [internal regulator output](https://ww1.microchip.com/downloads/aemDocuments/documents/MCU32/ProductDocuments/DataSheets/SAM-L21-Family-Data-Sheet-DS60001477.pdf#page=36). Descriptions list system SRAM and low-power SRAM separately.

[Ground the exposed pad on every QFN board](https://ww1.microchip.com/downloads/aemDocuments/documents/MCU32/ProductDocuments/DataSheets/SAM-L21-Family-Data-Sheet-DS60001477.pdf#page=1147). QFN-32 pad 33 is bonded internally to ground. QFN-48 pad 49 and QFN-64 pad 65 are isolated inside the package and now have separate passive EP terminals. Recheck their connections after updating existing schematics.

### Microchip SAM D and DA1

All 87 `MCU_Microchip_SAMD` parts have Standard and IEC 60617 views. Select the exact order code before choosing pin functions. D11 adds USB to the small packages. D21 L variants use a different analog and PWM pinout and omit USB. The D21 17D and 17L parts add TCC3.

- D09, D10 and D11 start with active-low reset on PA28. Select PA28 as GPIO only if the firmware disables external reset. The QFN-24 symbols now expose footprint pad 25 as a passive EP.
- On D21 and DA1, [QFN-32 pad 33](https://ww1.microchip.com/downloads/en/DeviceDoc/SAM_D21_DA1_Family_Data%20Sheet_DS40001882E.pdf#page=1072) is internally grounded. The exposed pads of QFN-48 and QFN-64 are isolated inside the package.
- D51 uses VSW to drive the buck inductor. [QFN-64 pad 65](https://ww1.microchip.com/downloads/aemDocuments/documents/MCU32/ProductDocuments/DataSheets/SAM-D5x-E5x-Family-Data-Sheet-DS60001507.pdf#page=1949) has its own passive EP terminal. Check the recommended board ground connection when updating an existing design.

### Raspberry Pi microcontrollers

RP2040, RP2350A/B and RP2354A/B support Standard and IEC 60617 views. Select ADC and peripheral roles on the GPIO pins. On RP2350 and RP2354 the ADC inputs start at GPIO26 on package A and GPIO40 on package B. RUN is high to run and low to reset. QSPI chip select doubles as a boot input.

- On [RP2040](https://datasheets.raspberrypi.com/rp2040/rp2040-datasheet.pdf#page=14), ground TESTEN. VREG_VOUT is the regulator output.
- On [RP2350 and RP2354](https://datasheets.raspberrypi.com/rp2350/rp2350-datasheet.pdf#page=18), VREG_LX drives an inductor and VREG_FB senses the filtered voltage. Ground VREG_PGND externally.
- [RP2354](https://datasheets.raspberrypi.com/rp2350/rp2350-datasheet.pdf#page=1342) uses a 3.3 V QSPI supply for its in-package flash. The symbols reserve this bus for memory and expose secondary chip select on supported GPIOs.

### Espressif microcontrollers

The seven `MCU_Espressif` parts share pad positions between Standard and IEC 60617 views. Select a pin function to use its signal name and electrical direction. Verify boot straps and external memory wiring before reassigning GPIOs.

- [ESP32-C3](https://www.espressif.com/sites/default/files/documentation/esp32-c3_datasheet_en.pdf#page=23) uses GPIO2, GPIO8 and GPIO9 for startup. Use GPIO11 only with a separate flash supply. USB uses GPIO18 and GPIO19.
- [ESP32-S2](https://www.espressif.com/sites/default/files/documentation/esp32-s2_datasheet_en.pdf#page=23) samples GPIO0, GPIO45 and GPIO46. [ESP32-S3](https://www.espressif.com/sites/default/files/documentation/esp32-s3_datasheet_en.pdf#page=26) also samples GPIO3. GPIO46 is input-only on S2 and bidirectional on S3. Both use GPIO19 and GPIO20 for USB. These symbols describe the base chips with external flash.
- [ESP32-PICO variants](https://www.espressif.com/sites/default/files/documentation/esp32-pico_series_datasheet_en.pdf#page=22) reserve different pins for flash. Only V3-02 uses pads 28 and 29 for internal PSRAM. On all three, check GPIO0, GPIO2, GPIO5, GPIO12 and GPIO15 at reset. TIARA clears the generic QFN-48 assignment. Check existing boards against [Figure 16](https://www.espressif.com/sites/default/files/documentation/esp32-pico_series_datasheet_en.pdf#page=59), which specifies a 4.50 mm opening for ground pad 49 and 6.73 mm between opposite rows of pads.
- [ESP8266EX](https://www.espressif.com/sites/default/files/documentation/0a-esp8266ex_datasheet_en.pdf#page=9) requires pad 5 to remain open. Check older designs for a supply connection there. Pad 31 takes a 12 kΩ resistor to ground. The [package drawing](https://www.espressif.com/sites/default/files/documentation/0a-esp8266ex_datasheet_en.pdf#page=27) gives a nominal 3.70 mm square exposed pad.

### Microchip SAMA processors

ATSAMA5D21 and SAMA7D65-4HB have Standard and IEC 60617 views. Select the unit first, then the peripheral signal for each pin. The same ball can have different directions for different functions. Check the I/O set and bank voltage against the processor pin table before combining functions.

- [ATSAMA5D21](https://ww1.microchip.com/downloads/aemDocuments/documents/MPU32/ProductDocuments/DataSheets/SAMA5D2-Series-Datasheet-ds60001476.pdf#page=6) exposes 72 PIOs. The family table includes CAN and touch functions unavailable on this device. The part-specific choices omit them. Both DDR strobe pairs are bidirectional. Ball C9 retains DDR_D5 from [revision C, page 40](https://ww1.microchip.com/downloads/en/DeviceDoc/SAMA5D2-Series-Data-Sheet-DS60001476C.pdf#page=40). The corresponding 196-ball cell is blank in [revision L, page 39](https://ww1.microchip.com/downloads/aemDocuments/documents/MPU32/ProductDocuments/DataSheets/SAMA5D2-Series-Datasheet-ds60001476.pdf#page=39).
- [SAMA7D65-4HB](https://ww1.microchip.com/downloads/aemDocuments/documents/MPU32/ProductDocuments/DataSheets/SAMA7D6-Series-Data-Sheet-DS60001851.pdf#page=41) exposes 142 PIOs and four backup pins with WKUP2 through WKUP5 input options. NRST_OUT requires an external pull-up. Only [DSI data lane 0](https://ww1.microchip.com/downloads/aemDocuments/documents/MPU32/ProductDocuments/DataSheets/SAMA7D6-Series-Data-Sheet-DS60001851.pdf#page=1487) supports bidirectional communication. The [power sequence](https://ww1.microchip.com/downloads/aemDocuments/documents/MPU32/ProductDocuments/DataSheets/SAMA7D6-Series-Data-Sheet-DS60001851.pdf#page=3799) identifies VDDOUT25 as the regulator output and VDDIN25 as a supply input.

### Dialog and SimpleLink wireless microcontrollers

Both views use the same connection points. Select the function on each GPIO to set its label and electrical direction. Pin choices describe possible routes. Check the combined peripheral configuration before assigning a bus.

- [DA14691 and DA14695](https://www.renesas.com/en/document/dst/da1469x-datasheet?language=en#page=41) each expose 44 GPIOs. Only the DA14695 offers LCD, QSPI RAM and battery charger functions. K2 and K5 are battery inputs. B8 resets the device when low. Connect VSUP_RF to V14 externally and leave J4 and K4 open. The [ball table](https://www.renesas.com/en/document/dst/da1469x-datasheet?language=en#page=43) and Table 147 put QSPI RAM select on E1 (P0_04) and clock on D1 (P0_05). The port numbers in the prose on page 49 are reversed.
- [CC1312R1F3RGZ](https://www.ti.com/lit/ds/symlink/cc1312r.pdf#page=8) uses exposed pad 49 as its only ground. RESET_N has no internal pull-up. DCOUPL is for decoupling only. VDDS supports 1.8 to 3.8 V, with a 2.1 V minimum in the +14 dBm boost mode. [The ADC input map](https://software-dl.ti.com/simplelink/esd/simplelink_cc13x2_26x2_sdk/5.10.00.48/exports/docs/drivers/doxygen/html/_a_d_c_buf_c_c26_x2_8h.html) runs from AUXIO7 on DIO_23 to AUXIO0 on DIO_30.

### Nordic wireless devices

The twelve `MCU_Nordic` entries share wire positions across Standard and IEC 60617 views. Pin choices cover the fixed package functions. Configure programmable peripheral routes separately in firmware.

- [nRF51x22 QFN48](https://docs-be.nordicsemi.com/bundle/nRF51-Series/raw/resource/enus/nRF51822_PS_v3.4.pdf#page=13) uses pad 45 for XL2 and 46 for XL1. Connect the exposed pad to ground. The two antenna pins form a differential pair.
- The [nRF52810](https://docs.nordicsemi.com/r/bundle/ps_nrf52810/page/pin.html) and [nRF52811](https://docs.nordicsemi.com/r/bundle/ps_nrf52811/page/pin.html) QFN32 packages expose AIN2, AIN3, AIN4 and AIN6. The [nRF52820](https://www.nordicsemi.com/Products/nRF52820) uses analog inputs for its comparator. The [nRF52832](https://docs.nordicsemi.com/r/bundle/ps_nrf52832/page/pin.html) shares P0.18 between trace data and SWO.
- Check the build code before wiring DEC5. Select NC on [nRF52820](https://docs.nordicsemi.com/r/bundle/ps_nrf52820/page/pin.html) from Dxx, [nRF52833](https://docs.nordicsemi.com/r/bundle/ps_nrf52833/page/pin.html) from Bxx and [nRF52840](https://docs.nordicsemi.com/r/bundle/ps_nrf52840/page/pin.html) from Fxx. Connect DEC4 to DEC6 on these packages.
- On the [nRF5340 aQFN94](https://docs.nordicsemi.com/r/bundle/ps_nrf5340/page/chapters/pin.html), check the recommended ground connections for A25, B12, B26, G1, H2 and J31. The four unnumbered footprint corner lands have no electrical function.
- [nRF9151](https://docs.nordicsemi.com/r/bundle/ps_nrf9151/page/recommended_op_conditions.html) and [nRF9160](https://docs.nordicsemi.com/r/bundle/ps_nrf9160/page/recommended_op_conditions.html) accept 3.0 to 5.5 V on the battery supply and 1.7 to 3.6 V on VDD_GPIO. Leave SIM_DET and the reserved pads open. On the [nRF9160 pin list](https://docs.nordicsemi.com/r/bundle/ps_nrf9160/page/pin.html), 40 GND_Shield contacts share the ground connection with VSS pad 103. TIARA names the whole stack VSS and retains each pad number.

### Parallax Propeller and Puya PY32

- The [Propeller P8X32A datasheet](https://downloads.parallax.com/propeller-1-documentation/) shows the startup functions on page 4. Use P28 and P29 for EEPROM clock and data, P30 for transmit and P31 for receive. These pins can return to GPIO after startup. Tie BOEn high or low. With BOEn low, RESn provides a weak output and still accepts a low reset signal.
- The [Puya PY32F002A pin maps](https://www.puyasemi.com/download_path/%E6%95%B0%E6%8D%AE%E6%89%8B%E5%86%8C/MCU%20%E5%BE%AE%E5%A4%84%E7%90%86%E5%99%A8/PY32F002A_Datasheet_V0.2.pdf#page=19) show PB6 and PF4 sharing TSSOP pad 5. Select BOOT0 for the startup input. [Revision 1.1, note 4](https://www.puyasemi.com/download_path/%E6%95%B0%E6%8D%AE%E6%89%8B%E5%86%8C/MCU%20%E5%BE%AE%E5%A4%84%E7%90%86%E5%99%A8/PY32F002A%E7%B3%BB%E5%88%97%E6%95%B0%E6%8D%AE%E6%89%8B%E5%86%8C_V1.1.pdf#page=28) specifies analog mode for the unused port on this shared pad. On QFN16, pad 5 is PF2 and pad 17 is exposed ground. Both packages expose [nine external ADC inputs](https://www.puyasemi.com/download_path/%E6%95%B0%E6%8D%AE%E6%89%8B%E5%86%8C/MCU%20%E5%BE%AE%E5%A4%84%E7%90%86%E5%99%A8/PY32F002A%E7%B3%BB%E5%88%97%E6%95%B0%E6%8D%AE%E6%89%8B%E5%86%8C_V1.1.pdf#page=6), including ADC_IN9 on PB1. Both variants select PF2 or active-low reset through the option bytes.

### Analog Devices microcontrollers

- The [ADuC816 pin table](https://www.analog.com/media/en/technical-documentation/data-sheets/aduc816.pdf#page=19) identifies P1.2 through P1.7 as inputs in digital mode. Select the DAC or excitation output on a capable pin when using the analog peripheral. Port 0 needs pull-ups as GPIO. Pin 40 selects program memory or serves as an emulation I/O. Pin 41 drives PSEN during normal operation and samples the download strap at reset.
- The [MAX32660](https://www.analog.com/media/en/technical-documentation/data-sheets/max32660.pdf#page=16) and [MAX32670](https://www.analog.com/media/en/technical-documentation/data-sheets/MAX32670-MAX32671.pdf#page=7) support single and dual supplies. Leave VCORE in its passive mode for bypass capacitors only. Choose VCORE_EXT to model an external core supply. The MAX32670 VREG1 pin takes only its bypass capacitor.
- MAX32660 accepts I²S clocks as a target. MAX32670 can also generate the clocks. Its [bootloader](https://www.analog.com/media/en/technical-documentation/data-sheets/MAX32670-MAX32671.pdf#page=46) samples pads 5 and 20 at reset. Both must be low for bootloader entry.

### NXP and Motorola HC11 microcontrollers

- The [A family memory table](https://www.nxp.com/docs/en/data-sheet/MC68HC11A8.pdf#page=16) distinguishes A0, A1, A7 and A8. A7 has ROM but lacks EEPROM. The [DIP-48](https://www.nxp.com/docs/en/data-sheet/MC68HC11A8.pdf#page=148) exposes four ADC inputs, while the PLCC-52 exposes eight. The existing CC names identify library entries. Check the actual order code and package before purchasing.
- Use the default port pins for GPIO. Choose AD0 through AD7 on port C for the multiplexed bus. The [F1](https://www.nxp.com/docs/en/data-sheet/MC68HC11F1.pdf#page=21) has separate data and address lines on ports C and F. Its CSPROG output is active low. The other three chip selects have programmable polarity.
- The [MC68HC711D3 drawing](https://www.nxp.com/docs/en/data-sheet/MC68HC711D3.pdf#page=15) matches the 44-pin entry. Connect both ground pins and leave pad 31 unconnected. Select VPP and CE for programming. In SPI master mode, use PD5 for a software-driven output and select the active-low SS input for slave selection or mode-fault detection.

### HC12 and HCS12 microcontrollers

- The [MC68HC812A4](https://www.nxp.com/docs/en/data-sheet/MC68HC812A4.pdf#page=20) uses a separate address bus. Choose D8 through D15 on port C for wide transfers or D0 through D7 for narrow transfers. PAD7 can supply RAM standby power. The generic [MC68HC912](https://www.nxp.com/docs/en/data-sheet/M68HC12B.pdf#page=25) entry follows the B32 pinout with port DLC and VFP. Its port A and B pins multiplex address and data. VPP_MON denotes the EEPROM charge pump monitor on PE1.
- The [MC9S12DT256 device table](https://www1.futureelectronics.com/doc/NXP/9S12DT256DGV3.pdf#page=15) specifies CAN0, CAN1 and CAN4. The symbol represents the PV package. Tie TEST to VSS. With the internal regulator enabled, VDD1, VDD2 and VDDPLL are bypass nodes. With VREGEN low, select the external power inputs for all three rails. [The signal descriptions](https://www1.futureelectronics.com/doc/NXP/9S12DT256DGV3.pdf#page=64) place SPI2 clock on PP7 and select on PP6. The alternate port H route uses PH6 for clock and PH7 for select.
- KiCad calls the footprint for the 112-pin [case 987](https://www.nxp.com/docs/en/data-sheet/MC68HC812A4.pdf#page=238) package `PQFP-112_20x20mm_P0.65mm`. Its source drawing is 98ASS23330W. The [B32 package](https://www.nxp.com/docs/en/data-sheet/M68HC12B.pdf#page=332) is case 841B with a 14 mm square body and 0.65 mm pitch.

### NXP LPC110x and LPC111x microcontrollers

- The [LPC1102 and LPC1104 ball maps](https://www.nxp.com/docs/en/data-sheet/LPC1102_1104.pdf#page=6) differ at the supply, oscillator, reset and SPI pads. Only the LPC1104 has a dedicated ISP entry on PIO0_1. Choose the active-low reset input on C1 for the LPC1102 or B2 for the LPC1104.
- The [LPC111x ordering table](https://www.nxp.com/docs/en/data-sheet/LPC111X.pdf#page=6) distinguishes the original, L and XL series. XL adds alternate routes, including SPI1 on HVQFN33. The 48-pin devices also have SPI1 on the earlier series. PIO0_4 and PIO0_5 use open-drain drivers. Their bidirectional type represents both input and output operation.
- [Pin tables 8 through 11](https://www.nxp.com/docs/en/data-sheet/LPC111X.pdf#page=29) assign VSS to the QFN exposed pad. Connect pad 33 to ground. Check the [reflow drawings](https://www.nxp.com/docs/en/data-sheet/LPC111X.pdf#page=116) against your board process. The generic KiCad footprints have different centre lands from the NXP reflow examples.

### LPC11E and LPC11U in LQFP-48

- The [LPC11E1x ordering table](https://www.nxp.com/docs/en/data-sheet/LPC11E1X.pdf#page=3) identifies the E14 as a 32 kB flash device with 4 kB EEPROM and 10 kB SRAM. Leave pads 19 and 20 unconnected on the E series. The USB devices use them for D− and D+ respectively. PIO0_4 and PIO0_5 have open-drain drivers in GPIO and I²C modes.
- Memory descriptions separate the main and USB banks according to the ordering tables for [LPC11U1x](https://www.nxp.com/docs/en/data-sheet/LPC11U1X.pdf#page=3), [LPC11U2x](https://www.nxp.com/docs/en/data-sheet/LPC11U2X.pdf#page=3) and [LPC11U3x](https://www.nxp.com/docs/en/data-sheet/LPC11U3X.pdf#page=5). LPC11U34FBD48/311 has no dedicated USB SRAM. The 48-pin parts lack the I/O Handler of the 64-pin U37H.
- The library key `LPC11U37FBD48-401_` remains available to existing designs. The value `LPC11U37FBD48-401` follows the ordering table with a hyphen in place of the slash.

### LPC122x microcontrollers

- [NXP tables 2 through 4](https://www.nxp.com/docs/en/data-sheet/LPC122X.pdf#page=4) map 39 GPIOs on the 48-pin package and 55 on the 64-pin package. Only the latter exposes port 2. VREF_CMP accepts the comparator reference. VDD feeds the regulator and ADC, while VDDIO supplies the I/O pins. PIO0_10 and PIO0_11 use open-drain drivers.
- At reset, pads 10 and 11 carry SWDIO and SWCLK respectively. Select PIO1_2 and PIO0_18 for the alternate debug route. [In deep power-down](https://www.nxp.com/docs/en/data-sheet/LPC122X.pdf#page=26), use an external pull-up on WAKEUP and hold RESET high.

### LPC81x, LPC82x and LPC83x microcontrollers

- [LPC81xM tables 1 and 2](https://www.nxp.com/docs/en/data-sheet/LPC81XM.pdf#page=3) list LPC812M101JDH16 for the 16-pin LPC812 TSSOP. The symbol retains the old lookup key LPC812M001JDH16. The SO20 version offers two USARTs and one SPI. The TSSOP20 version offers three USARTs and two SPI controllers.
- Select a fixed function or a switch matrix route on a GPIO. Each pin can drive at most one output. PIO0_10 and PIO0_11 are open-drain. Use these pins for full I2C compliance on LPC81xM. [LPC82x](https://www.nxp.com/docs/en/data-sheet/LPC82X.pdf#page=7) and [LPC83x](https://www.nxp.com/docs/en/data-sheet/LPC83X.pdf#page=7) fix I2C0 to this pair. Only LPC82x has additional movable I2C buses.
- LPC81xM revisions 1A and 2A use PIO0_1 for ISP entry. The symbols show PIO0_12 for later revisions of these packages. Check the silicon revision before wiring the boot strap.
- HVQFN33 pad 33 is VSS. Compare the generic 3.45 mm center land with the 3.75 mm reflow examples in [LPC82x figure 47](https://www.nxp.com/docs/en/data-sheet/LPC82X.pdf#page=76) and [LPC83x figure 45](https://www.nxp.com/docs/en/data-sheet/LPC83X.pdf#page=72) before layout.

### LPC176x, LPC214x and LPC433x microcontrollers

- [LPC176x tables 2 and 5](https://www.nxp.com/docs/en/data-sheet/LPC1769_68_67_66_65_64_63.pdf#page=4) distinguish USB device mode on LPC1764 from OTG, Ethernet and CAN options. Pad 13 is unconnected. Keep pull-ups on the open-drain P0[27] and P0[28] pins. P2[10] selects ISP when held low at reset. For MCABORT on pad 35, follow the active-low input described in [UM10360 section 25.3](https://pessina.mib.infn.it/CROSS/html/File_pdf/LPC1768_UM10360.pdf#page=533).
- [LPC214x tables 2 and 3](https://www.nxp.com/docs/en/data-sheet/LPC2141_42_44_46_48.pdf#page=2) separate 2 kB USB endpoint RAM from the extra 8 kB shared with USB DMA on LPC2146 and LPC2148. P0.2, P0.3, P0.11 and P0.14 are open-drain. P0.14 selects ISP at reset. P0.31 is output-only and must stay free of external pull-downs during reset.
- [LPC4333JET100 and LPC4337JET100](https://www.nxp.com/docs/en/data-sheet/LPC435X_3X_2X_1X.pdf#page=6) have a 16-bit external memory bus and full-speed USB1 without ULPI. [P2_7 low](https://www.nxp.com/docs/en/data-sheet/LPC435X_3X_2X_1X.pdf#page=65) selects external boot or ISP. With BOOT_SRC zero, P2_9, P2_8, P1_2 and P1_1 select the source in descending bit order. Wire [USB0_RREF](https://www.nxp.com/docs/en/data-sheet/LPC435X_3X_2X_1X.pdf#page=57) via 12 kΩ ±1% to ground. Use a common supply for VDDIO and VDDREG. The schematic keeps their pin stacks separate.

### Cypress FX2LP and PSoC 4200M

- [FX2LP pin table 11](https://www.infineon.com/assets/row/public/documents/30/49/infineon-cy7c68013a-cy7c68014a-cy7c68015a-cy7c68016a-ez-usb-fx2lp-usb-microcontroller-high-speed-usb-peripheral-controller-datasheet-en.pdf#page=26) covers two 56-pin layouts. Ground the reserved input on QFN pad 14 or SSOP pad 21. Pull both open-drain I2C lines up to VCC with 2.2 kΩ even without a peripheral. PA4 and PA5 select FIFOADR0 and FIFOADR1. CLKOUT and CTL0 through CTL2 can enter a high-impedance state.
- The [LTX sawn QFN](https://www.infineon.com/assets/row/public/documents/30/49/infineon-cy7c68013a-cy7c68014a-cy7c68015a-cy7c68016a-ez-usb-fx2lp-usb-microcontroller-high-speed-usb-peripheral-controller-datasheet-en.pdf#page=63) uses a 4.5 × 5.2 mm exposed pad. Solder pad 57 to the thermal land connected to the ground plane. The symbol groups the repeated VCC, GND, AVCC and AGND contacts by rail. The exposed pad has a separate connection.
- [PSoC 4200M TQFP-64](https://www.infineon.com/assets/row/public/documents/30/49/infineon-psoc-4200m-datasheet-datasheet-en.pdf#page=20) leaves pads 34 through 36 unconnected. AXI has 0.8 mm pitch and AZI has 0.5 mm pitch. Join all ground domains on the board. The 51 GPIOs include SWD on P3.2 and P3.3. CAN routes are available on M485. M475 omits CapSense and direct LCD drive.
- [VCCD on pad 48](https://www.infineon.com/assets/row/public/documents/30/49/infineon-psoc-4200m-datasheet-datasheet-en.pdf#page=24) defaults to a regulator output requiring a bypass capacitor. Select VCCD_EXT for regulated external operation at 1.8 V ±5%, tie VCCD to VDDD and disable the internal regulator in firmware.

### Cypress PRoC BLE

- [Tables 1 and 2](https://media.digikey.com/pdf/Data%20Sheets/Cypress%20PDFs/CYBL10X6X_Family_Datasheet_RevL_3-23-17.pdf#page=8) distinguish QFN antenna grounds 11 and 13 and exposed ground pad 57 from the single WLCSP antenna ground G7. In both 68-ball versions, connect VDDR to F8, J3 and J6. Leave J7 open. Check the footprint against the package drawing before layout. The library leaves both WLCSP footprints blank.
- [Tables 3 and 4](https://media.digikey.com/pdf/Data%20Sheets/Cypress%20PDFs/CYBL10X6X_Family_Datasheet_RevL_3-23-17.pdf#page=11) assign SWDIO to P0.6 and SWDCLK to P0.7. The generic QFN symbol exposes common routes only. Select the [specific ordering code](https://media.digikey.com/pdf/Data%20Sheets/Cypress%20PDFs/CYBL10X6X_Family_Datasheet_RevL_3-23-17.pdf#page=33) for extra serial ports, timers, CapSense or LCD functions. Cypress marks CYBL10563-56LQXQ and the thin CYBL10563-68FLXIT as engineering samples.

### Cypress PSoC 4100 and 4200 BLE

- [4100 BLE ordering codes](https://www.infineon.com/assets/row/public/documents/30/49/infineon-psoc-4-psoc-4100-ble-family-datasheet-programmable-system-on-chip-datasheet-en.pdf#page=53) specify two op amps, a 24 MHz core and an 806 ksps ADC. [4200 BLE ordering codes](https://www.infineon.com/assets/row/public/documents/30/49/infineon-psoc-4-4200-ble-family-datasheet-programmable-system-on-chip-datasheet-en.pdf#page=55) specify four op amps, four universal digital blocks, a 48 MHz core and a 1 Msps ADC. CY8C4247LQQ-BL483 supports 105 °C operation and LCD drive. Gesture support belongs to BL493.
- Ground the exposed pad. VCCD is a regulator output. Its bypass capacitor differs between [4100 BLE](https://www.infineon.com/assets/row/public/documents/30/49/infineon-psoc-4-psoc-4100-ble-family-datasheet-programmable-system-on-chip-datasheet-en.pdf#page=26) and [4200 BLE](https://www.infineon.com/assets/row/public/documents/30/49/infineon-psoc-4-4200-ble-family-datasheet-programmable-system-on-chip-datasheet-en.pdf#page=27). Pin 45 accepts an external ADC reference or a bypass capacitor.
- [4100 BLE table 5](https://www.infineon.com/assets/row/public/documents/30/49/infineon-psoc-4-psoc-4100-ble-family-datasheet-programmable-system-on-chip-datasheet-en.pdf#page=23) lists routes for two op amp blocks while [section 1.4.2](https://www.infineon.com/assets/row/public/documents/30/49/infineon-psoc-4-psoc-4100-ble-family-datasheet-programmable-system-on-chip-datasheet-en.pdf#page=12) describes one block with two amplifiers. TIARA leaves the block-specific op amp choices off the 4100 and generic symbols pending confirmation. [4200 BLE table 5](https://www.infineon.com/assets/row/public/documents/30/49/infineon-psoc-4-4200-ble-family-datasheet-programmable-system-on-chip-datasheet-en.pdf#page=24) maps the two blocks to P1 and P2.

### Silicon Labs C8051F32x, C8051F38x and EFM8BB1

- [F320 and F321 pin definitions](https://www.silabs.com/documents/public/data-sheets/C8051F32x.pdf#page=32) identify the shared active-low reset and C2 clock. Reset can also pull the line low. Choose VDD_REG for the regulated output and VDD for an external supply. VBUS senses the USB bus. The F321 package omits P2.4 through P2.7.
- [F38x package diagrams](https://www.silabs.com/documents/public/data-sheets/C8051F38x.pdf#page=18) place the crystal on P0.6 and P0.7 on 48-pin parts and P0.2 and P0.3 on 32-pin parts. TX0 and RX0 stay on P0.4 and P0.5. Other digital crossbar assignments depend on firmware. The [ADC input selectors](https://www.silabs.com/documents/public/data-sheets/C8051F38x.pdf#page=60) use package-specific codes. AMX0P.0 selects P2.0 on the 48-pin package and P1.0 on the 32-pin package. F384 through F387 omit the ADC and voltage reference.
- [EFM8BB1 package tables](https://www.silabs.com/documents/public/data-sheets/efm8bb1-datasheet.pdf#page=36) move P0.6 and P0.7 to comparator 1 on SOIC-16. [The reference manual](https://www.silabs.com/documents/public/reference-manuals/efm8bb1-rm.pdf#page=77) assigns VREF and AGND to P0.0 and P0.1. The QSOP-24 variants are end of life. QFN-20 pads 3, 12 and 21 share ground.
- Check bypass values by family. [F32x figure 8.1](https://www.silabs.com/documents/public/data-sheets/C8051F32x.pdf#page=69) shows 4.7 µF and 0.1 µF at each of REGIN and VDD. [F38x section 4.1](https://www.silabs.com/documents/public/data-sheets/C8051F38x.pdf#page=34) shows 1 µF and 0.1 µF at each supply. [EFM8BB1 figure 5.1](https://www.silabs.com/documents/public/data-sheets/efm8bb1-datasheet.pdf#page=34) also uses 1 µF and 0.1 µF. TIARA groups the C8051 QFN center pad with ground. [F38x figure 3.7](https://www.silabs.com/documents/public/data-sheets/C8051F38x.pdf#page=31) marks that connection as optional.

### Silicon Labs Laser Bee and Universal Bee

- [Laser Bee table 2.1](https://www.silabs.com/documents/public/data-sheets/efm8lb1-datasheet.pdf#page=3) gives 2304 bytes of RAM for EFM8LB12F32E and 4352 for EFM8LB12F64E. On [QFP-32](https://www.silabs.com/documents/public/data-sheets/efm8lb1-datasheet.pdf#page=47), P3.0 through P3.3 drive DAC0 through DAC3 on pads 10 through 7. P3.7 carries C2 data.
- The [UB3 package drawing](https://www.mouser.com/datasheet/2/368/efm8ub3-datasheet-1228627.pdf#page=38) places P1.5 on QSOP-24 pad 14. Table 6.1 repeats pad 12 for that row. Keep P2.0 and C2D on pad 12. On QFN-24, P1.5 is pad 12.
- Select VBUS on P2.1 for USB sensing. [Section 5](https://www.mouser.com/datasheet/2/368/efm8ub3-datasheet-1228627.pdf#page=36) describes the divider needed when USB can remain connected with the local supplies off. VREGIN feeds the regulator. Choose VDD_REG for the regulated output. Internal ADC measurements of USB, power and ground do not replace those electrical connections.

### Silicon Labs Gecko and EFR32

- [Gecko G230 tables 5.7 and 5.8](https://www.silabs.com/documents/public/data-sheets/efm32g-datasheet.pdf#page=91) give the pin functions for QFN-64. The table repeats 6 for PA6. TIARA keeps PA5 on 6 and PA6 on 7. The alternate function table includes comparator inputs on PC0 through PC3. The IOVDD pads 8, 26 and 55 share a connection, as do AVDD pads 23 and 27.
- [Happy Gecko ordering information](https://www.silabs.com/documents/public/data-sheets/efm32hg-datasheet.pdf#page=4) gives HG108 4 or 8 kB of RAM and HG308 8 kB at either flash size. Only [HG308](https://www.silabs.com/documents/public/data-sheets/efm32hg-datasheet.pdf#page=106) has USB on these QFN-24 parts. Choose USB_DMPU on PA0, USB_DM on PC14 and USB_DP on PC15.
- [Zero Gecko tables 5.1 through 5.5](https://www.silabs.com/documents/public/data-sheets/efm32zg-datasheet.pdf#page=65) distinguish the ZG110 current DAC on PB11 and ADC on PD6 and PD7 from ZG108. Both keep the HG108 supply groups on pads 2 and 22, and 9 and 12.
- The generic EFR32xG23 symbol follows the [ZG23 QFN-48 pinout](https://www.silabs.com/documents/public/data-sheets/efr32zg23-datasheet.pdf#page=106) and [dedicated routes](https://www.silabs.com/documents/public/data-sheets/efr32zg23-datasheet.pdf#page=112). Select trace, LCD and crystal functions on the GPIO pins. Check board-specific serial and packet trace assignments separately. [Ordering information](https://www.silabs.com/documents/public/data-sheets/efr32zg23-datasheet.pdf#page=3) distinguishes 14 and 20 dBm variants.

In the G230 stack, pads 8, 26 and 55 correspond to IOVDD_0, IOVDD_3 and IOVDD_5. Pads 23 and 27 are AVDD_1 and AVDD_0. On HG108 and both ZG families, pads 2 and 22 are IOVDD_0 and IOVDD_5. Pads 9 and 12 are AVDD_2 and AVDD_0. TIARA requires the same net name on all pads at one connection. HG308 keeps individual supply pins.

### STM32WL sub-GHz radios

- [STM32WL54/55](https://www.st.com/resource/en/datasheet/stm32wl55cc.pdf#page=20) uses a Cortex-M4 and Cortex-M0+. [STM32WLE4/5](https://www.st.com/resource/en/datasheet/stm32wle5cc.pdf#page=19) uses a Cortex-M4. The WL55 and WLE5 include LoRa. The WLE flash options of 64, 128 and 256 kB pair with 20, 48 and 64 kB of RAM.
- Use PH3 for BOOT0, PB0 for the TCXO supply and PB3, PB5 and PB8 for radio interrupts. PA12 exposes RF_BUSY. [WL5 table 21](https://www.st.com/resource/en/datasheet/stm32wl55cc.pdf#page=61) and the [WLE alternate function table](https://www.st.com/resource/en/datasheet/stm32wle5cc.pdf#page=59) list CM4_EVENTOUT on every bonded GPIO. Timer capture and compare share a pin. The [timer driver](https://github.com/STMicroelectronics/stm32wlxx-hal-driver/blob/main/Inc/stm32wlxx_hal_tim.h#L819) also supports bidirectional break operation.
- [Power connections](https://www.st.com/resource/en/datasheet/stm32wl55cc.pdf#page=26) distinguish VLXSMPS, the switching output, from VFBSMPS, the regulator supply. Only the UFBGA73 has a separate VREF+ pin. Select VREFBUF_OUT on B5 when the buffer drives an external reference. The UFQFPN48 exposed pad 49 connects to VSS. On the BGA, VSS and VSSRF have separate groups of four balls.

### STM32F2 packages and regulator modes

- The [F205 and F207 package tables](https://www.st.com/resource/en/datasheet/stm32f205rg.pdf#page=163) and [F215 and F217 package tables](https://www.st.com/resource/en/datasheet/stm32f215rg.pdf#page=163) describe the BGA as UFBGA176+25. The 25 central balls connect to VSS along with the 11 outer ground balls. Keep the 201-ball footprint with 0.65 mm pitch. C6 is reserved.
- [Regulator off mode](https://www.st.com/resource/en/datasheet/stm32f205rg.pdf#page=26) requires an external core supply and supervision. On packages with REGOFF, select V12_IN for both VCAP pins and the active-low V12_RESET function on PA0. NRST remains a separate connection. The LQFP packages keep the internal regulator enabled. IRROFF is available on the 66-ball package.
- PB2 can serve as BOOT1. The F207 and F217 provide Ethernet and camera connections. On MII the PHY supplies the transmit clock to the MCU. Check [the pin table notes](https://www.st.com/resource/en/datasheet/stm32f205rg.pdf#page=56) for the output drive limits on PC13, PC14, PC15 and PI8.
- [RM0033 section 22.2](https://www.st.com/resource/en/reference_manual/cd00225773.pdf#page=562) assigns tamper and timestamp inputs to RTC_AF1 on PC13 and RTC_AF2 on PI8. Only RTC_AF1 carries alarm, wake-up and calibration outputs.

### STM32L5 supplies and alternate pins

- The [L552](https://www.st.com/resource/en/datasheet/stm32l552ce.pdf#page=33) and [L562](https://www.st.com/resource/en/datasheet/stm32l562ce.pdf#page=35) supply diagrams distinguish three variants. Parts ending in xP use an external converter feeding both VDD12 pins. Parts ending in xQ have an internal converter with a VLXSMPS switching output and two V15SMPS connections. The remaining parts use an LDO.
- Select VREFBUF_OUT only on a [separate VREF+ pin](https://www.st.com/resource/en/datasheet/stm32l552ce.pdf#page=63). The 48 and 64 pin packages share VDDA and VREF+. The [132-ball package](https://www.st.com/resource/en/datasheet/stm32l552ce.pdf#page=95) has dedicated inverting inputs on H3 and M2. Connect the [UFQFPN exposed pad](https://www.st.com/resource/en/datasheet/stm32l552ce.pdf#page=311) to ground.
- PH3 can sample BOOT0. PB4 provides NJTRST on AF0. The [timer break pins](https://www.st.com/resource/en/reference_manual/rm0438-.pdf#page=1278) support bidirectional operation. [USART NSS](https://www.st.com/resource/en/reference_manual/rm0438-.pdf#page=1554) is a slave input. Check [ST's dead battery wiring examples](https://community.st.com/stm32-mcus-60/faq-using-dead-battery-pins-in-an-stm32-with-an-integrated-ucpd-136279) when connecting DBCC pins.

### STM32U0 reset, remapping and analog pins

- Select the active-low NRST function on PF2 and BOOT0 on PF3. The [option bytes](https://www.st.com/resource/en/reference_manual/DM00908031.pdf#page=93) determine reset direction and boot source. The symbol supports bidirectional reset. PF2 can output MCO and lacks [EVENTOUT](https://www.st.com/resource/en/datasheet/stm32u031r8.pdf#page=37).
- [PA11 and PA12 can take the roles of PA9 and PA10](https://www.st.com/resource/en/reference_manual/DM00908031.pdf#page=245). Select the alternate with the remapped port in parentheses. On [TSSOP20](https://www.st.com/resource/en/datasheet/stm32u031f4.pdf#page=33), pad 14 already bonds PA8, PA9 and PA10 together. Avoid conflicting drivers. The debug interface uses [SWDIO and SWCLK](https://www.st.com/resource/en/reference_manual/DM00908031.pdf#page=1247).
- Use VREFBUF_OUT only with the [independent reference pin](https://www.st.com/resource/en/datasheet/stm32u073mc.pdf#page=9) on LQFP80 or UFBGA81. LCD_VLCD is passive in ERC because it can take [an external voltage or a capacitor](https://www.st.com/resource/en/reference_manual/DM00908031.pdf#page=106). Check the configured supply separately.
- U031 ADC labels follow [ST's pin data](https://github.com/STMicroelectronics/STM32_open_pin_data/blob/45c04599e2e0a788c5ed9b6218dc5a28a36041f7/mcu/STM32U031R8Tx.xml) and [the NUCLEO-U031R8 example](https://github.com/STMicroelectronics/STM32CubeU0/blob/c87491e6bd00f64fbaca68471ec5cf4563c870d8/Projects/NUCLEO-U031R8/Examples/ADC/ADC_SingleConversion_TriggerSW_IT/Src/main.c#L256). PA4 uses channel 8. [DS14581 revision 2](https://www.st.com/resource/en/datasheet/stm32u031r8.pdf#page=31) numbers the external inputs one higher. Check the mapping on hardware before relying on it.

### STM32C0 shared pads and power domains

- On the [C011 SO8N](https://www.st.com/resource/en/datasheet/stm32c011j6.pdf#page=27), pad 4 carries PF2 with PA0, PA1 and PA2. Select NRST to use the reset function. Pad 8 supports BOOT0 on PA14. The [reset option](https://www.st.com/resource/en/reference_manual/dm00781702-.pdf#page=83) permits bidirectional reset.
- PA11 and PA12 can take the digital functions of PA9 and PA10. [RM0490 pages 198 and 199](https://www.st.com/resource/en/reference_manual/dm00781702-.pdf#page=198) give the pin selection and conflict restrictions. Routes on one physical pad are alternatives. When remapped, the original PA9 or PA10 pad switches to analog mode.
- On [C071 N variants](https://www.st.com/resource/en/datasheet/stm32c071rb.pdf#page=16) connect the separate VDDIO2 supply. The general-purpose variants supply that domain internally. A dedicated VREF+ takes the analog reference on 48 and 64 pin packages. Connect exposed ground pads on [UFQFPN32](https://www.st.com/resource/en/datasheet/stm32c031k6.pdf#page=92) and [UFQFPN48](https://www.st.com/resource/en/datasheet/stm32c071cb.pdf#page=118).

### STM32WB wireless MCUs

- Connect VFQFPN32 pad 33 to ground. It has its own VSS terminal alongside VSSSD. On [WB05](https://www.st.com/resource/en/datasheet/stm32wb05kz.pdf#page=30) and [WB09](https://www.st.com/resource/en/datasheet/stm32wb09ke.pdf#page=31), PB14 carries the SMBus alert. On [WB06 and WB07](https://www.st.com/resource/en/datasheet/stm32wb06kc.pdf#page=30) the alert is on PB15 and PB14 carries I2C2 data.
- Leave AT0 and AT1 unconnected on WB10, WB15, WB30, WB35, WB50 and WB55. Keep the radio and switching regulator returns separate from ordinary VSS pins in the schematic. See the [WB55 pin table](https://www.st.com/resource/en/datasheet/stm32wb55vg.pdf#page=64).
- Select BOOT0 on PH3 or the event output on an eligible GPIO. On [WB15](https://www.st.com/resource/en/datasheet/stm32wb15cc.pdf#page=52) and [WB10](https://www.st.com/resource/en/datasheet/stm32wb10cc.pdf#page=48), PB11 shares the reset terminal.
- [WBA5 package tables](https://www.st.com/resource/en/datasheet/stm32wba55hg.pdf#page=15) give the GPIO count per package. ST lists the 512 kB WBA55HE in [AN6159](https://www.st.com/resource/en/application_note/an6159-migrating-from-the-stm32wba5xxx-to-the-stm32wba6xxx-mcus-stmicroelectronics.pdf#page=2). Confirm availability before specifying this part, which is absent from DS14127 revision 10.

### STM32F1 alternate functions and thermal pads

- PB2 doubles as BOOT1. Select EVENTOUT on ports A through E under AFIO_EVCR. Ports F and G have no event output. See [RM0008](https://www.st.com/resource/en/reference_manual/rm0008-stm32f101-stm32f102-stm32f103-stm32f105-and-stm32f107-advanced-armbased-32bit-mcus-stmicroelectronics.pdf#page=183) and [RM0041](https://www.st.com/resource/en/reference_manual/cd00246267-stm32f100xx-advanced-armbased-32bit-mcus-stmicroelectronics.pdf#page=123).
- On small packages the crystal shares PD0 and PD1. On 100- and 144-pin devices OSC_IN and OSC_OUT are dedicated. Check the [pin tables](https://www.st.com/resource/en/datasheet/stm32f103rc.pdf#page=31) for shared analog reference rails and the separate VREF+ ball on WLCSP64.
- UFQFPN48 pad 49 and VFQFPN36 pad 37 are visible as EP. The [F101 package notes](https://www.st.com/resource/en/datasheet/stm32f101c8.pdf#page=73) and [F103 package notes](https://www.st.com/resource/en/datasheet/stm32f103c8.pdf#page=83) recommend wiring the UFQFPN48 pad to board ground. Confirm the connection for the specific VFQFPN36 device before routing its pad. Recheck EP when replacing an older symbol that stacked this pad with VSS.
- STM32F103 USB and CAN share 512 bytes of SRAM. Use one at a time even if you remap CAN to other pins. This restriction does not apply to the F105 and F107 connectivity line. See [RM0008, USB features](https://www.st.com/resource/en/reference_manual/rm0008-stm32f101-stm32f102-stm32f103-stm32f105-and-stm32f107-advanced-armbased-32bit-mcus-stmicroelectronics.pdf#page=622).

### STM32F0 boot selection and package grounds

- Select BOOT0 on PF11 or PB8 where it shares a pin. Pin 31 on the [STM32F042K](https://www.st.com/resource/en/datasheet/stm32f042c6.pdf#page=35) is PF11 in UFQFPN32 and PB8 in LQFP32. On remapped PA9/PA11 and PA10/PA12 contacts, select the function for the active port.
- Check existing designs using [STM32F038E6](https://www.st.com/resource/en/datasheet/stm32f038c6.pdf#page=28). Ball E2 is the active-low power reset NPOR. Only the [F031E6](https://www.st.com/resource/en/datasheet/stm32f031e6.pdf#page=28) of this pair supports PB1 on E2.
- Route [STM32F048T6](https://www.st.com/resource/en/datasheet/stm32f048t6.pdf#page=28) D6 to analog ground and F1 to digital ground. Recheck F1 when replacing the previous symbol with stacked grounds.
- Connect the [UFQFPN32](https://www.st.com/resource/en/datasheet/stm32f042c6.pdf#page=102) ground pad numbered 33 in KiCad. On [UFQFPN48](https://www.st.com/resource/en/datasheet/stm32f042c6.pdf#page=93) the exposed pad is separate. Check the board ground connection to EP49 after replacing an older symbol.

### STM32F3 boot selection and analog connections

- Configure nBOOT1 through the [option byte](https://www.st.com/resource/en/application_note/dm00073522-migrating-from-stm32f1-series-to-stm32f3-series-microcontrollers-stmicroelectronics.pdf#page=9). BOOT0 is the external boot input. On low-voltage parts, provide a separate reset signal to NPOR.
- Keep the sigma-delta supply and reference pins of the [F373](https://www.st.com/resource/en/datasheet/stm32f373cc.pdf#page=35) and F378 separate from the main ADC rails. On their LQFP48 packages pin 17 is VDD.
- Check the UFQFPN32 center pad when replacing a symbol that stacked pad 33 with VSS. [F302](https://www.st.com/resource/en/datasheet/stm32f302k8.pdf#page=129) and [F318](https://www.st.com/resource/en/datasheet/stm32f318k8.pdf#page=113) recommend soldering it to board ground. Confirm the connection for the exact part.
- On [F334 PA6](https://www.st.com/resource/en/datasheet/stm32f334c8.pdf#page=38), choose OPAMP2_VOUT for the analog output. TIARA keeps AF13 OPAMP2_DIG passive because the pin table does not specify its direction.

### STM32L1 power, boot and analog signals

- Wire the [STM32L151 VLCD pin](https://www.st.com/resource/en/datasheet/stm32l151c6.pdf#page=42) to VDD. On LCD-capable parts, VLCD can take an external supply or a capacitor for the internal converter. Check the [bias table](https://www.st.com/resource/en/datasheet/stm32l152c6-a.pdf#page=25) before using VLCDRAIL1 through VLCDRAIL3.
- PB2 doubles as BOOT1. Select ADC_IN0b where the part supports [ADC bank B](https://www.st.com/resource/en/reference_manual/cd00240193.pdf#page=196).
- The UFQFPN48 [center pad](https://www.st.com/resource/en/datasheet/stm32l151c6.pdf#page=114) is an independent EP terminal. Check the PCB ground connection to pad 49 when replacing a symbol with stacked grounds.
- UFBGA132 has 109 GPIOs. On L151QC, L152QC and L162QC, confirm ball K1 with ST before wiring. The [drawing](https://www.st.com/resource/en/datasheet/stm32l151qc.pdf#page=35) labels a third amplifier input while the [device table](https://www.st.com/resource/en/datasheet/stm32l151qc.pdf#page=11) specifies two amplifiers and the [pin table](https://www.st.com/resource/en/datasheet/stm32l151qc.pdf#page=39) leaves the signal unnamed. TIARA marks K1? passive. [QD](https://www.st.com/resource/en/datasheet/stm32l151qd.pdf#page=42) has OPAMP3_VINM there and [QE](https://www.st.com/resource/en/datasheet/stm32l151qe.pdf#page=39) has NC.

### STM32L0 boot, power and legacy parts

- On the [STM32L010x4](https://www.st.com/resource/en/datasheet/stm32l010f4.pdf#page=32), [STM32L011](https://www.st.com/resource/en/datasheet/stm32l011k4.pdf#page=24) and [STM32L021](https://www.st.com/resource/en/datasheet/stm32l021d4.pdf#page=24), PB9 shares BOOT0 and only accepts input.
- Check the UFQFPN32 center pad when changing parts. It carries [VSS on the L011](https://www.st.com/resource/en/datasheet/stm32l011k4.pdf#page=40). On the [L071](https://www.st.com/resource/en/datasheet/stm32l071k8.pdf#page=138) connect EP33 to ground in addition to pins 16 and 31. The UFQFPN48 pad is EP49.
- On the [STM32L062C8](https://www.st.com/resource/en/datasheet/stm32l062c8.pdf#page=37), supply VDD on pin 1 and VDD_USB on pin 36. The drawing shows PB9 on pin 46, which the pin table omits. Confirm the multiplexed functions with ST before routing that pin.
- ST [removed the 16 kB STM32L041](https://www.st.com/resource/en/datasheet/stm32l041c6.pdf#page=121) in 2017. The C4 and combined C4/C6 symbols retain the legacy option for existing designs.

### STM32G0 shared pins and supplies

- PA11 and PA12 are the default functions of the [remappable pins](https://www.st.com/resource/en/datasheet/stm32g031c4.pdf#page=39). Select PA9 or PA10 there only if firmware enables the corresponding remap. Larger packages also expose [dedicated PA9 and PA10 pads](https://www.st.com/resource/en/datasheet/stm32g031c4.pdf#page=38).
- On [SO8N](https://www.st.com/resource/en/datasheet/stm32g030j6.pdf#page=34), several ports share each physical lead. Check all functions on a lead before driving it. PA14 shares BOOT0, and some parts offer PF2 on the reset lead.
- Check the exact package suffix for the [VDDIO2 supply](https://www.st.com/resource/en/datasheet/stm32g0b1cb.pdf#page=52). For example, STM32G0B1CBTxN needs VDDIO2 on pin 31 where STM32G0B1CBTx has PC7. On WLCSP52 connect both E2 and [E12](https://www.st.com/resource/en/datasheet/stm32g0b1cb.pdf#page=47) to ground. When replacing an older symbol, wire each exposed VSS separately and check the EP33 or EP49 connection on UFQFPN packages.

### STM32F7 reset, USB and display connections

- On [STM32F768 and STM32F778](https://www.st.com/resource/en/datasheet/stm32f778ai.pdf#page=33) the regulator is off. Connect external core power to VCAP_1 and VCAP_2. PA0 on M13 monitors reset and cannot serve as GPIO. On packages with BYPASS_REG, select V12_RESET on PA0 when bypassing the regulator.
- The [integrated high-speed PHY](https://www.st.com/resource/en/datasheet/stm32f730i8.pdf#page=27) uses OTG_HS_REXT and VDD12OTGHS. STM32F730R8 and V8 use external ULPI, while I8 and Z8 use the integrated PHY.
- For DSI, connect [VCAPDSI to VDD12DSI](https://www.st.com/resource/en/datasheet/stm32f769ai.pdf#page=30) externally. Data lane 0 is bidirectional.
- Select [RTC_TAMP3 on PC1](https://www.st.com/resource/en/datasheet/stm32f769ai.pdf#page=69). Use PC13 for RTC_TS.
- At 1.7 V, use an [external supply supervisor](https://www.st.com/resource/en/datasheet/stm32f723ve.pdf#page=30) with PDR_ON low. Packages without PDR_ON require at least 1.8 V.

### STM32F4 boot, supply and reference pins

- PB2 doubles as BOOT1. Select V12_RESET on PA0 when [bypassing the regulator](https://www.st.com/resource/en/datasheet/stm32f446mc.pdf#page=26). In this mode, supply the core externally through VCAP_1 and VCAP_2.
- A 1.7 V supply requires external supervision on packages with PDR_ON. The [F405 and F407](https://www.st.com/resource/en/datasheet/stm32f405oe.pdf#page=14) also limit that option to 0–70 °C.
- On [F401 UFQFPN48](https://www.st.com/resource/en/datasheet/stm32f401cb.pdf#page=38), pin 9 supplies VDDA and VREF+. Connect [exposed pad 49](https://www.st.com/resource/en/datasheet/stm32f401cb.pdf#page=117) to PCB ground. TIARA shows the pad separately from the VSS pins.
- Check EVENTOUT availability before selecting an oscillator pin. The [F411 alternate function table](https://www.st.com/resource/en/datasheet/stm32f411cc.pdf#page=53) leaves PH0 and PH1 blank.

### STM32G4 reset, analog references and serial ports

- Select NRST on PG10 and BOOT0 on PB8. Check the [pin configuration](https://www.st.com/resource/en/datasheet/stm32g431cb.pdf#page=51) and option bytes before using either as GPIO.
- On [UFQFPN48](https://www.st.com/resource/en/datasheet/stm32g431cb.pdf#page=45), the exposed pad is the ground connection. Connect pad 49 to VSS. On UFQFPN32 the symbol shows EP 33 separately from pins 16 and 32.
- [VREF+](https://www.st.com/resource/en/datasheet/stm32g431cb.pdf#page=22) accepts an external reference or supplies the output of the internal reference buffer. The [LQFP128 pin table](https://www.st.com/resource/en/datasheet/stm32g473cb.pdf#page=60) assigns VREF+ to both 43 and 44.
- **Confirm PVD_IN on G431 before routing.** TIARA retains PB7 from [DS12589, page 59](https://www.st.com/resource/en/datasheet/stm32g431cb.pdf#page=59). ST's [open pin data](https://github.com/STMicroelectronics/STM32_open_pin_data/tree/45c04599e2e0a788c5ed9b6218dc5a28a36041f7/mcu) specifies PA10. Beads issue TIARA-s10v.212.125 tracks the discrepancy. [G441](https://www.st.com/resource/en/datasheet/stm32g441cb.pdf#page=57) and the other G4 families use PA10.
- UART4 TX and RX on PC10 and PC11 are available on [G491 UFQFPN48](https://www.st.com/resource/en/datasheet/stm32g491cc.pdf#page=59) and [G4A1 UFQFPN48](https://www.st.com/resource/en/datasheet/stm32g4a1ce.pdf#page=61). Check the package before selecting these pins.

### Graphic LCD and OLED modules

| Display | Wiring and variant selection |
| --- | --- |
| [Ampire AG12864E](https://www.ampire.com.tw/product-detail.aspx?PKey=20) | VDD on 1, VSS on 2 and the negative bias output on 18. The current listing marks 19 and 20 NC. The [older specification](https://www.kontest.ru/datasheet/AMPIRE/AG12864E.pdf#page=8) also describes LED and EL variants. Select the matching pair of functions. The 3.3 V option requires the AX6108 controller and retains a 5 V LED supply. |
| [EastRising ERM19264-1](https://www.buydisplay.com/download/manual/ERM19264-1_Series_Datasheet.pdf#page=8) | The 20-pin header reverses the Ampire supply order. VSS is on 1 and VDD on 2. Pad 3 is the variable contrast input V0 and pad 19 is the booster output VOUT. The data sheet gives 4.8–5.2 V for the logic supply. |
| [EastRising ER-OLEDM0.91-1](https://www.buydisplay.com/download/manual/ER-OLEDM0.91-1_Datasheet.pdf#page=8) | The four-pin I²C module exposes GND, VCC, SCL and SDA. The 3–5 V module supply rating does not establish 5 V tolerance on the bus. |
| [Newhaven NHD-C12832A1Z-FSRGB](https://newhavendisplay.com/content/specs/NHD-C12832A1Z-FSRGB-FBW-3V.pdf#page=5) | Four-wire SPI uses the serial input SI (also called SDA) on 13 and clock on 14. The common anode is pad 18. Red, green and blue cathodes occupy 19, 20 and 21. |
| [Vishay OLED-128O064D](https://www.vishay.com/docs/37902/oled128o064dbpp3n00000.pdf#page=8) | The two support pads 1 and 30 share a ground connection. For I²C select SA0 on 15 and SCL on 18. Join SDAin on 19 and SDAout on 20 externally. For SPI select SCLK and SDIN on 18 and 19. |

On the Vishay OLED, read the mode bits in **BS0, BS1, BS2** order, corresponding to pins 10, 11 and 12. Use `010` for I²C, `100` for three-wire SPI, `000` for four-wire SPI, `001` for 6800 parallel and `011` for 8080 parallel. With external panel power, leave 2–5 open, tie VBAT to VDD and feed VCC on 28. With the internal converter, fit the flying capacitors, supply VBAT and select VCC_PUMP on 28.

### Display Visions eDIPTFT modules

The eDIPTFT32 variants open with I²C selected. The 43, 57 and 70 open with CMOS UART selected. These defaults preserve existing wire positions. When changing buses, select the corresponding functions on pads 6–12 and 14–15. In SPI mode ground the mode input on 11 and leave 12 open. In I²C mode ground the mode input on 12 and select SDA and SCL on 14 and 15. Use a level converter for a PC serial port.

| Module | Package and wiring |
| --- | --- |
| [eDIPTFT32](https://www.lcd-module.com/fileadmin/eng/pdf/grafik/ediptft32-ae.pdf#page=7) | 320 × 240, 3.3–5 V. Connect both supply pairs on 1–2 and 21–22. Leave 3 and 4 open. |
| [eDIPTFT43](https://www.lcd-module.com/fileadmin/eng/pdf/grafik/ediptft43-ae.pdf#page=32) | 480 × 272, 5 V. Same supply pads as the 32. The capacitive ATS fits the standard footprint. ATC needs the larger 120 × 92 mm outline. |
| [eDIPTFT57](https://www.lcd-module.com/fileadmin/eng/pdf/grafik/ediptft57-ae.pdf#page=32) and [eDIPTFT70](https://www.lcd-module.com/fileadmin/eng/pdf/grafik/ediptft70-ae.pdf#page=36) | 640 × 480 and 800 × 480, 5 V. Connect both supply pairs on 1–2 and 29–30. An 8 Ω speaker connects across 3 and 4. Leave 21–28 open. The 70 ATC panel needs the 193 × 132 mm outline. |

Leave the internal DNC output on 18 open. Pin 20 samples TEST at startup and signals buffered data through an open-drain output. Matrix keyboard lines count down as GPIO numbers increase. For example, OUT1 doubles as MO8 and IN8 doubles as MI1. Select the corresponding terminal names when allocating the keyboard.

### Display Visions eDIP graphic LCDs

The eDIP128, 160, 240 and 320 symbols default to a CMOS UART. Use a level converter for a PC serial port. For SPI select the active-low SPI strap on 11 and ground it. For I²C ground the I²C strap on 12 and select SDA and SCL on 14 and 15. Pin 20 samples TEST at power-up and then signals buffered data with an open-drain low. The alternate functions model these two roles separately.

| Family | Wiring details |
| --- | --- |
| [eDIP128](https://www.lcd-module.com/fileadmin/eng/pdf/grafik/edip128-6e.pdf#page=4) and [eDIP160](https://www.lcd-module.com/fileadmin/eng/pdf/grafik/edip160-7e.pdf#page=4) | Connect both supply pairs. The I²C table lists 5 V on 2 despite the general 3.3–5 V rating. Check the module revision before using 3.3 V in I²C mode. Pads 25–32 run from IN8 to IN1 or OUT1 to OUT8. Leave 12 open in SPI mode. |
| [eDIP240](https://www.lcd-module.com/fileadmin/eng/pdf/grafik/edip240-7e.pdf#page=4) | Firmware 1.6 and later supports open-drain outputs on unused configuration pins. Choose the function matching the active bus. For example, pad 13 can be `OUT5_UART`, `OUT3_SPI` or `OUT7_I2C`. EEPROM write protection on 19 is active high. |
| [eDIP320](https://www.lcd-module.com/fileadmin/eng/pdf/grafik/edip320-8e.pdf#page=4) | Pad 17 provides OUT8 for UART or I²C and OUT6 for SPI. Flash write protection on 19 is active low. Leave pads 21–48 open, including the visible PDI and PDO service pins. |

Existing schematics should refresh the eDIP128 symbol to expose pin 20 and the eDIP320 symbol to replace invalid pad 78 with 48. All existing wire endpoints keep their positions.

### Display Visions DOG modules

The KiCad `Display_Graphic` library offers Standard and IEC views. The IEC panel shows the LCD resolution in pixels or, for DOGS104, characters. The backlight terminals are passive by default. Choose NC for bare display contacts. The reflective L variants cannot accept backlighting.

| Module | Connections to check |
| --- | --- |
| [DOGL128](https://www.lcd-module.com/eng/pdf/grafik/dogl128-6e.pdf#page=8) and [DOGM128](https://www.lcd-module.de/eng/pdf/grafik/dogm128e.pdf#page=8) | VSS on 26 and 33 shares a schematic connection. Select `VOUT_BOOST` on 32 for the internal charge pump or `VOUT_EXT` for external contrast power. The RGB board for DOGL uses anode pads 1–3. The DOGM drawing labels only pad 1 as ARGB. |
| [DOGS104B-A](https://www.lcd-module.com/fileadmin/eng/pdf/doma/dogs104e.pdf#page=4) | With IM1 high, use MISO and MOSI on 15 and 16. With IM1 low, join SDAout and SDAin to SDA, use SCL on 17 and ground CS. Pads 1, 2, 9 and 10 serve the separate backlight. |
| [DOGXL160-7](https://www.lcd-module.com/eng/pdf/grafik/dogxl160-7e.pdf#page=5) | Select CS0 and SI for SPI, or A2 and SDA for I²C. BM0 and D6 select the hardware mode. Tie 22 to 23 and 24 to 25 as shown in the application diagram. |

### Jumpers and display controllers

The IEC drawing uses paired lines for the fitted link and a raised arm for
an open link. SJ identifies solder jumpers. For three pads, pin 2 is the
common contact. Select the matching open, 1–2 or 1–2–3 footprint. A bridge
in the drawing describes the fitted state. The three pad numbers remain
independent in the symbol.

**Check existing TSC2007 YZG boards before updating.** The previous footprint
uses A1–C4. TI assigns A1–D3, with A1 at the lower left in the
[top view](https://www.ti.com/lit/ds/symlink/tsc2007.pdf#page=5).
Load [the TIARA footprint table](kicad/fp-lib-table) alongside the symbols.
The [new YZG footprint](kicad/TIARA.pretty/Texas_YZG-12_2.11x1.61mm_P0.5mm.kicad_mod)
uses the TI drawing orientation and 0.5 mm pitch. Check board orientation,
pad mapping and manufacturing rules before fabrication.

Intel 82720 pin 33 is AD11 and pin 2 is a read-strobe output.
XPT2046 VBAT measures battery voltage. The QFN exposed pad remains
unverified. Do not rely on its existing NC designation for layout.

**Recheck HV5622PG boards before replacing the symbol.** The PG package
uses MO-112 AA-2. The new Microchip PQFP-44 footprint has a wider pad
span than the generic part. Pin 31 enables the latches when high.
Both the HV5622 and AY0438 shift on the falling edge. LCDΦ is the
AY0438 backplane clock input.

On HD44780UxxxFS, V1 through V5 are LCD supplies. Unit 1 offers the
DB7 busy flag and an external clock option on OSC1. Units 2–3 drive
the commons, units 4–11 drive segments and unit 12 connects to an
extension driver. The FP-80B footprint applies to the FS package.

### Microchip Ethernet controllers and PHYs

- Check existing [ENC28J60](https://ww1.microchip.com/downloads/en/DeviceDoc/39662e.pdf#page=4) designs for a connection to the former WOL pin. Leave QFN pad 1 or leaded pin 5 open. Wake events use INT. QFN pad 29 now shares VSS with pad 26. With an external 25 MHz clock, select NC on OSC2 only when left open. Keep OSC2 as an output for the optional resistor in figure 2-2.
- On the [ENC424J600](https://ww1.microchip.com/downloads/en/DeviceDoc/39935c.pdf#page=9), pad 39 carries bidirectional AD1. Choose active-low CS for SPI or active-high CS for multiplexed PSP modes 5 and 6. Connect QFN pad 45 to VSS. Reserve VCAP on both controller families for the decoupling capacitor.
- [KSZ8081RNA and RND](https://ww1.microchip.com/downloads/en/DeviceDoc/KSZ8081RNA-RND-10BASE-T-100BASE-TX-PHY-with-RMII-Support-DS00002199C.pdf#page=6) start with different clocks. RNA takes 25 MHz and supplies 50 MHz on pin 16. RND takes 50 MHz on XI, leaves XO open and samples pin 16 for the address at reset. Match pin choices to register 1Fh bit 7 if changing modes. Use an external pull-up on INTRP.
- On the [LAN8710A](https://ww1.microchip.com/downloads/en/DeviceDoc/00002164B.pdf#page=8), RMIISEL high selects RMII. The address and mode bits are reset straps. On all three LAN PHYs, pulling REGOFF high disables the internal regulator. Select VDDCR_EXT on pad 6 only with an external 1.2 V supply.
- On the [LAN8720A](https://ww1.microchip.com/downloads/en/DeviceDoc/00002165B.pdf#page=28) and [LAN8742A](https://ww1.microchip.com/downloads/en/DeviceDoc/8742a.pdf#page=38), pad 14 defaults to an open-drain interrupt with an external pull-up. A low strap on pad 2 selects the 50 MHz reference output on pad 14 instead. The LAN8742A can also route a driven interrupt or power management event to an LED pin.

### Gigabit Ethernet PHYs and Intel I210-AT

- On the [Realtek RTL8211EG-VB-CG](https://dl.radxa.com/rockpi/docs/hw/datasheets/RTL8211E%28G%29-VB%28VL%29-CG-DataSheet-1.7.pdf#page=21), pins 20, 26 and 37 are the 2.5 V or 3.3 V MAC interface supply. TIARA labels them `DVDD33_IO` to distinguish them from fixed 3.3 V pin 49. Match SELRGV to the interface voltage. An external oscillator on CKXTAL1 requires CKXTAL2 at ground.
- The [VSC8541-01 and -04](https://ww1.microchip.com/downloads/aemDocuments/documents/OTH/ProductDocuments/DataSheets/VMDS-10496.pdf#page=16) and [VSC8541-02 and -05](https://ww1.microchip.com/downloads/en/DeviceDoc/VMDS-10513.pdf#page=15) share the same pins. For RMII, pad 37 receives 50 MHz. When the PHY supplies that clock, route pad 32 back to 37 and to the MAC. With an external 50 MHz source, drive pad 37 and XTAL1 together and disable the clock output. MDINT is active low and requires a pull-up.
- The [Intel I210-AT](https://cdrdv2-public.intel.com/334026/ethernet-controller-i210-i211-faq.pdf#page=5) uses the copper interface. Keep 51 at 3.3 V and 56 at 1.5 V. Leave pin 22 open when using the internal PCIe regulator. Choose VEXT_PCIE only for the [external supply option](https://cdrdv2-public.intel.com/333016/333016%20-%20I210_Datasheet_v_3_7.pdf#page=30).

### WIZnet Ethernet controllers

- [W5500](https://docs.wiznet.io/assets/files/W5500_ds_v110e-226ffec190c588b69f88d629789585e1.pdf#page=8) pin 36 drives the active-low interrupt. Ground pad 23. Leave VBG (18) and the reserved inputs 38 through 42 open. The MISO driver releases the bus on deselection.
- On [W5100S](https://docs.wiznet.io/img/products/w5100s/w5100s-ds-v128e.pdf#page=14) and [W6100](https://docs.wiznet.io/assets/files/w6100_ds_v105e-80d78a133f56617f0fde12b69b1f4ca9.pdf#page=15), select ADDR0 and ADDR1 for the parallel bus. In SPI mode leave DAT0 through DAT7 open. The [W5100S evaluation board](https://github.com/Wiznet/Hardware-Files-of-WIZnet/blob/master/02_iEthernet/W5100S/W5100S-EVB-Pico/W5100S-EVB-Pico_V110/Schematic/W5100S-EVB-Pico_SCH_V110.PDF) leaves both strobes open. Keep the QFN exposed pad separate until you verify its required net for your assembly. The package diagrams give its size but omit the electrical connection.
- With a single-ended 25 MHz clock, check the oscillator voltage. Use 1.8 V for [W5100](https://docs.wiznet.io/assets/files/W5100_DS_V128E-68b8612e5ec92bb4cdf8f53cf6bfb8a9.pdf#page=14), 1.2 V nominal for W5100S and W6100, and 3.3 V for W5500. Leave the crystal output open.

### Microchip LAN7500 and LAN9303

- Search for [LAN7500-ABZJ](https://ww1.microchip.com/downloads/en/DeviceDoc/00001734B.pdf#page=54). The old library ID `LAN7500-ABJZ` remains available for existing designs. The corrected value uses the orderable suffix. Place both units. Unit A handles power, GPIO and control. Unit B carries the USB and Ethernet pairs. Tie TEST to VSS. Select the swapped USB functions together only when the EEPROM enables port swap.
- **When updating [LAN9303 or LAN9303i](https://ww1.microchip.com/downloads/en/DeviceDoc/00002308A.pdf#page=26), reconnect the two test pins.** Tie TEST1 (33) to VDD33IO and TEST2 (34) to VSS. Exposed pad 57 takes the old ground contact. Connect VDD18PLL (41) to VDD18CORE and VDD18TX1 (48) to VDD18TX2 (51). Check these nets after replacing the symbol.
- The LAN9303 MAC and PHY selections describe port 0 on the switch. In RMII mode pad 17 supplies or receives 50 MHz. Strap inputs are sampled at reset, including on pins unused during normal operation. The LED polarity depends on configuration. Both I²C lines need external pull-ups.

### Microchip KSZ Ethernet PHYs and switches

- [KSZ8081MLX](https://ww1.microchip.com/downloads/aemDocuments/documents/UNG/ProductDocuments/DataSheets/KSZ8081MLX-Data-Sheet-DS00002264.pdf#page=6) uses MII. Join pads 4 and 31 on the 1.2 V rail. Check wires near the new visible TEST contact on pad 44. Leave it open except for the pull-up used in NAND tree testing. Pad 48 is unconnected.
- **Check existing KSZ9031RNXCA boards.** The [order code table](https://ww1.microchip.com/downloads/aemDocuments/documents/OTH/ProductDocuments/DataSheets/00002117G.pdf#page=79) specifies a 3.5 mm exposed pad for CA. The original symbol selected a 5.15 mm land. Check the suffix on the actual device before replacing the footprint. LDO_O drives the gate of an external P-channel MOSFET. Never drive this pin externally.
- [KSZ9563RNX](https://ww1.microchip.com/downloads/en/DeviceDoc/KSZ9563R-Data-Sheet-DS00002419D.pdf#page=12) and [KSZ9893RNX](https://ww1.microchip.com/downloads/aemDocuments/documents/UNG/ProductDocuments/DataSheets/KSZ9893R-Data-Sheet-DS00002420.pdf#page=11) have two copper ports and a configurable third port. In MII mode both clock pins drive signals in PHY mode and receive them in MAC mode. On KSZ9893RNX, pads 39 and 40 must remain open. Check the external reset straps in table 3-3, including the pull-down on pad 27.

### Microchip USB hubs with Ethernet

The [LAN9512](https://ww1.microchip.com/downloads/en/DeviceDoc/00002304A.pdf#page=12), [LAN9513](https://ww1.microchip.com/downloads/en/DeviceDoc/00002305A.pdf#page=12) and [LAN9514](https://ww1.microchip.com/downloads/en/DeviceDoc/00002306A.pdf#page=13) use a 64-pin JZX package with exposed ground pad 65. The industrial variants share the same connections. Place both units. Unit A holds power, clocks and control. Unit B holds the Ethernet pairs and USB ports.

- Leave TEST1 and TEST4 open. Tie TEST2 to VSS and TEST3 to VDD33IO. With a single-ended 25 MHz clock on XI, select NC on XO.
- VDD18CORE pads 15 and 38 share the internal core regulator output. Feed VDD18ETHPLL on pad 48 from VDD18USBPLL on pad 62 through the external ferrite shown in figure 2-2.
- PRTCTL shares an open-drain enable and active-low overcurrent sensing on one wire. Keep the bidirectional setting to show both roles. GPIO outputs can be push-pull or open-drain.

### TI Ethernet PHYs

DP83848C and DP83848I use 48-lead PT packages. Pads 8–12 stay
unconnected on the C variant. On the I variant they carry TCK, TDO,
TMS, active-low TRST and TDI. When updating a board, check the five
new JTAG contacts and the two reserved pins 20 and 21. TI calls
for a separate 2.2 kΩ pull-up to AVDD33 on each reserved pin.

On DP83825I, pad 25 is the grounded thermal pad. Pin 20 samples
PHYAD1 at reset and outputs CRS_DV or RX_DV in operation. For all
three PHYs, the MDI pairs can reverse direction during automatic
crossover. The MDI and MDIX choices describe fixed pair assignments.
Selecting a pin function changes the schematic. Configure the device
separately with straps or registers.

### Fans, motors and servos

Check polarity before changing connectors. Two-wire fans use pin 1
for positive supply. Three- and four-wire PC fans use pin 1 for ground
and pin 2 for supply. Choose FG_OC on pin 3 for an open-collector
tachometer. Pin 4 accepts PWM control.

The legacy Airtronics / Sanwa S symbol has ground in the center.
The newer Z connector has positive supply in the center. Check the
plug orientation and numbering before connecting a servo. The historical
Grapner library identifier still resolves to the Graupner JR symbol.

Stepper A1/A2 and B1/B2 identify winding ends. The five-wire common
is pin 1. Its IEC drawing bridges pin 4 over the common lead. The
six-wire motor brings the two taps out separately on pins 2 and 5.

### Altera programmable logic

EP310 now has a separate pin map. Its clock input and the EP320 clock
input can also serve as ordinary inputs. Pin 11 is input-only on both
devices. The original EP300 remains unverified. For EP1210 the reference
is Intel's compatible 5C121 drawing. Check the original part before routing.

On MAX II and MAX IIZ devices, choose the bank I/O or the shared clock,
output enable or clear function on each multiplexed pad. Leave the 52
unconnected balls on each EPM570F256, EPM570M256 and EPM570ZM256 open.
The FBGA and MBGA packages have different ball maps.

### Xilinx CPLD package changes

**Check existing designs before updating these symbols.** The XC9536XL
VQ64 has 18 unconnected pads. Use 21, 41 and 54 for ground and 55 for
VCCIO. Pads 14 and 26 are unconnected on this device. The XC9572XL
uses them for ground and VCCIO respectively. Compare
[DS058 p. 6](https://docs.amd.com/api/khub/documents/zErlwbqjsWXW2We6pxE8rQ/content#page=6) and
[DS057 p. 7](https://docs.amd.com/api/khub/documents/t9XwECB7JeEdzs_Mlet79w/content#page=7).

The original XCR3064 VQ44 and XCR3128 VQ100 use ground on 4 and 11
respectively. Their XL counterparts use PORT_EN there. Recheck clock,
reset, JTAG and macrocell assignments against the selected device.
In CoolRunner labels, A0 is function block 1, macrocell 1.

Two historical names remain aliases for the XL pin maps only.
`XCR3064-VQ100` and `XCR3256-TQ144` have no verified independent
non-XL pin maps here. Select the explicit XL name for an XL device.
The original XCR3064 PQ100 has different numbering and a different
footprint from the XL VQ100.

### Microchip CPLDs and Renesas GreenPAK

Select Standard or IEC 60617 without moving a wire. For ATF1502, ATF1504
and ATF1508, select the JTAG, clock, output enable or power-down function
on the shared pad. TQFP-44 exposes 32 programmable I/O on both the 32-
and 64-macrocell parts. The PLCC-84 has separate core and I/O supplies.

On SLG46826G, `EXT_OSC0` through `EXT_OSC2` select clock inputs.
`I2C_EXP0` through `I2C_EXP3` select expander outputs. On SLG47011V,
choose the ADC or DAC reference input or DAC reference buffer output on
pad 15 to show its direction. These choices label a design. They do
not program the device.

Wire the repeated regulator pads together on the PCB. For SLG46582,
join 11 to 13 and 14 to 16 as two separate nets. For SLG46583, join
11, 13, 14 and 16 for the output and 12 and 15 for the input. See the
[SLG46580/82/83 pin tables](https://www.renesas.com/en/document/dst/slg465808283-datasheet#page=7).

### PowerPC MPC8641D

The seven units share one 1,023-ball footprint. In order they cover DDR
interface 2, SerDes and Ethernet, the local bus and control signals, core
and platform power, peripheral power, ground and DDR interface 1.
Choose an alternate signal on its physical ball. The `cfg_` names show
the input sampled during reset. The same ball can drive an output later.

When updating an existing design, check the missing platform supply N16,
the corrected J15 ground number and the LCS2 through LCS4 assignments.
Unit 3 labels three groups of reserved pins with their required connections.
Keep the eight SerDes test pins and spare J17 open. See
[NXP table 63 and notes 13 through 16](https://www.nxp.com/docs/en/data-sheet/MPC8641DEC.pdf#page=103).

### Motorola 6800 and 68000 pin choices

The 6800 and 68000 families offer Standard and IEC 60617 bodies. Select
the exact variant before wiring the clock. The 6809 drives E and Q, while
the 6809E receives them. The 68008 DIP combines IPL2 and IPL0 on one pin.
Its PLCC counterpart exposes both separately and adds A20, A21 and BGACK.

On the MC68332, choose alternate functions on the pin itself. For example,
pad 85 can carry DS or PE4, and pad 125 can carry A23, CS10 or ECLK.
Changing a signal keeps its connection point. Configure the controller
separately for the selected function.

### NXP ColdFire pin choices

The six symbols in `MCU_NXP_ColdFire` offer Standard and IEC 60617 bodies.
Choose a peripheral on its physical pin. The two 64-pin LQFP parts share a
pinout. Only the 100-pin MCF5213 in this group of three exposes FlexCAN.

The MCF5282 and MCF5328 use the same 256-ball footprint with different
signal assignments. The MCF5282 exposes VPP on A6 and C11. Leave the
MCF5328 PLL_TEST ball N13 floating. Both drawings hide unused NC balls.
On the MCF5407, PP8 through PP15 can carry address bits A24 through A31.

### NXP MAC7100, M*CORE and NTAG pin choices

**Check existing MAC7101 and MAC7111 nets before replacing the part.** The previous drawings reversed the ADC references. Wire VRH to 110 and VRL to 111. Connect the newly exposed factory TEST input on 62 to ground. See [MAC7100EC, table 38](https://www.nxp.com/docs/en/data-sheet/MAC7100EC.pdf#page=40).

- MAC7101 uses pad 79 for VSSX and has two ADC modules. MAC7111 uses pad 79 for TA/AS and has an external bus. Check the silicon revision before selecting a function. [Table 37](https://www.nxp.com/docs/en/data-sheet/MAC7100EC.pdf#page=39) excludes AS, PD2 and the optional PF debug status port on mask set L49P.
- [MMC2114CFCPU](https://www.nxp.jp/docs/en/data-sheet/MMC2114.pdf#page=97) uses the single-chip 100-pin package. Leave pad 59 unconnected. The external memory bus requires a larger package.
- [NHS3100](https://www.nxp.com/docs/en/data-sheet/NHS3100.pdf#page=5) uses the HVQFN24 package. The symbol groups reserved pads 17, 18 and 21–24 with ground pad 8 and exposed pad 25. Pad 10 stays reserved separately. Pins 11 and 12 are open drain. Selecting the timer outputs on 15 and 16 replaces the SWD functions.

### TI, Trident and Renesas pin choices

The 30 entries in MCU_Texas, MCU_Trident and MCU_Renesas_Synergy_S1 have Standard and IEC 60617 views. Both use the same terminals. Choose a pin function to set its label and electrical role. Configure the matching function separately in firmware.

**Check existing designs before replacing symbols.** The old [TMS320LF2406](https://www.mouser.com/catalog/specsheets/tms320lf2407.pdf#page=10) had two pins numbered 72 and a pin numbered 0. Identify the old nets by signal and reconnect ADCIN4 to 70, ADCIN3 to 72 and BOOT_EN/XF to 86. Connect the missing VDDO supply at 47. Leave flash test pads 42 and 44 open. The new drawing uses all 100 PZ package numbers.

- Leave [TMS470R1B768](https://www.ti.com/lit/ds/symlink/tms470r1b768.pdf) pads 133 and 134 open. On the [MSP432E401Y](https://www.ti.com/lit/ds/symlink/msp432e401y.pdf), check the updated TQFP-128 footprint. LM4F entries link to their Tiva replacements. Check the original ordering code before substituting a device.
- On [MSPM0C110x](https://www.ti.com/lit/ds/symlink/mspm0c1104.pdf), check the VSS connection when replacing a grouped pin. WSON pad 9 shares ground with 3 and WQFN pad 21 with 5. The MSPS003 TSSOP has a dedicated reset on 4.
- The [Trident T32CZ20](https://tridentiot.com/wp-content/uploads/2024/11/DS-ZW-0001-01-T32CZ20-Datasheet.pdf) has no connection at pad 3. Remove any previous LDO1OUT wiring there. Connect exposed pad 41 to ground.
- On the [Renesas S128](https://www.renesas.com/en/document/dst/s128-microcontroller-group-datasheet), P200, P214 and P215 are input-only as GPIO. Selecting XCOUT on P214 changes its role to oscillator output.

### WCH RISC-V pin choices

The 15 WCH parts have Standard and IEC 60617 views. Check function selections when replacing older drawings. TIARA preserves the physical terminals when switching styles. Firmware still controls the actual pin multiplexer.

- One terminal can serve several GPIOs. Avoid simultaneous output drive on the same pad. Examples include [CH32V005D6U6 pad 12](https://www.wch-ic.com/downloads/CH32V006DS0_PDF.html) and [CH32X035G8U6 pads 16, 26 and 27](https://www.wch-ic.com/downloads/CH32X035DS0_PDF.html). Keep PC10 and PC11 as floating inputs during USB use. PC17 also selects the boot mode.
- On [CH32V203](https://www.wch-ic.com/downloads/CH32V203DS0_PDF.html) F6P6 and G6U6, pad 1 is BOOT0. Its PB8 option can only drive an output. The G6U6 uses QFN28. G8R6 has a different pinout.
- For [CH32V303, V305 and V307](https://www.wch-ic.com/downloads/CH32V307DS0_PDF.html), the LQFP64 and LQFP100 entries combine functions from multiple variants. Check the exact model and silicon revision before selecting Ethernet, camera, memory or serial routes. On the V303 LQFP48, pads 24 and 48 also supply VIO and share the VDD connection with pad 36.
- The [CH592F](https://www.wch-ic.com/downloads/CH592DS1_PDF.html) exposes four common and sixteen segment outputs. Two-wire debug reserves PB14 and PB15, which also serve COM2 and COM3.

### STC and SiFive pin choices

The ten STC and three SiFive entries offer Standard and IEC 60617 views. Pin selection changes the drawing and electrical type. Firmware and programming options still determine the hardware function. Check saved drafts before replacing older symbols.

- P5.4 can serve as reset. The [STC15W201S series](https://stcmicro.com/datasheet/STC15-English.pdf#page=63) uses active high. [STC8G](https://stcmicro.com/datasheet/STC8G-en.pdf#page=108) uses active low. On the STC8G1K08A DFN8, pad 9 is an [isolated substrate](https://stcmicro.com/datasheet/STC8G-en.pdf#page=81) that may be left floating or connected to ground.
- Compare [FE310-G000](https://www.sifive.com/document-file/freedom-e310-g000-datasheet) and [FE310-G002](https://www.sifive.com/document-file/freedom-e310-g002-datasheet) before swapping packages. Both have 19 bonded GPIOs. The nominal always-on supply changes from 1.8 V to 3.3 V. Ground pad 49 and follow the separate PLL bypass instructions for pad 8. Only the G002 exposes I2C0 and UART1.
- The [FU540-C000](https://www.sifive.com/document-file/freedom-u540-c000-manual) uses six units. Check the Ethernet clock direction on existing designs. GTX_CLK on E12 drives the external PHY in GMII mode. TX_CLK on C8 is an input in MII mode.

### STM8 packages and alternate functions

All 36 STM8 parts offer Standard and IEC 60617 views. The two views keep the same terminals. Check the exact order code before replacing a component in an existing circuit. A saved draft retains its embedded drawing. Selecting a function changes the schematic label and electrical type. Configure remapping and peripherals separately in firmware and option bytes.

- On [STM8S001J3](https://www.st.com/resource/en/datasheet/stm8s001j3.pdf#page=23), pads 1, 5, 7 and 8 each connect multiple GPIOs. Each pad is one net. Keep the other drivers on it inactive. SWIM shares pad 8.
- On [STM8L101](https://www.st.com/resource/en/datasheet/stm8l101f1.pdf#page=22) the UFQFPN20 entries use the standard PA3 pinout. The COMP_REF order codes use PA6 on pad 3 and require a different symbol. Check the reset and SWIM pins on TSSOP20, especially on older drafts that treated PA0 as a power input.
- [STM8AL318](https://www.st.com/resource/en/datasheet/stm8al3188.pdf#page=37) requires RES_VDD tied to VDD. STM8AL3L8 uses this terminal for VLCD. [STM8L151C](https://www.st.com/resource/en/datasheet/stm8l151c2.pdf#page=30) leaves pad 13 unconnected.
- [STM8S208](https://www.st.com/resource/en/datasheet/stm8s207mb.pdf#page=31) adds CAN transmit and receive on PG0 and PG1. The corresponding STM8S207 symbols omit these choices. Neither family offers the LQFP44-only PD7 timer remap in the 48, 64 or 80 pin packages.

### STM32MP1 processor and pin choices

- The [MP13 device table](https://www.st.com/resource/en/datasheet/stm32mp131a.pdf#page=16) counts 135 GPIOs. PWR_CPU_ON is a power-control output. PI4, PI5 and PI6 double as BOOT0, BOOT1 and BOOT2. Check the [boot connections](https://www.st.com/resource/en/datasheet/stm32mp131a.pdf#page=61) when assigning these pins.
- Recheck saved MP13 designs using [TIM2](https://www.st.com/resource/en/datasheet/stm32mp131a.pdf#page=72). PA0, PA15, PD3 and PG8 support CH1 only. PE2, PE15 and PF13 support ETR only. PA5 supports both. Existing placements retain the drawing saved in the draft.
- On MP15 parts, select EVENTOUT on available GPIOs. The [MDIO slave interface](https://www.st.com/resource/en/datasheet/stm32mp157c.pdf#page=105) has separate clock and data choices. Keep DDR, analog, USB and display connections distinct. Check the [USB and DSI regulator configuration](https://www.st.com/resource/en/datasheet/stm32mp157c.pdf#page=29) before connecting an external supply to a regulator pin. TIARA treats VDDA1V8_REG as passive to allow bypass operation.

### STM32H7 supplies and alternate pins

- Select the full package suffix. On TFBGA225, [OCTO](https://www.st.com/resource/en/datasheet/stm32h7r7i8.pdf#page=84) and [HEXA](https://www.st.com/resource/en/datasheet/stm32h7r7i8.pdf#page=85) differ at 23 balls. For example, M8 is VSS on OCTO and VDDXSPI1 on HEXA. Check the net assignments if changing packages.
- The [H7R](https://www.st.com/resource/en/datasheet/stm32h7r7i8.pdf#page=157) and [H7S](https://www.st.com/resource/en/datasheet/stm32h7s7i8.pdf#page=160) VDD range is 1.71 to 3.6 V with HSLV off. With HSLV on the upper limit is 2.7 V. Check the [supply supervisor conditions](https://www.st.com/resource/en/datasheet/stm32h7s7i8.pdf#page=18). Other H7 descriptions list the lower 1.62 V option only on parts with PDR_ON. That option requires [external supervision](https://www.st.com/resource/en/datasheet/stm32h743zi.pdf#page=22) and PDR_ON low.
- Pin counts distinguish ordinary port pads from [analog switch pads](https://www.st.com/resource/en/datasheet/stm32h725rg.pdf#page=94). On parts with only PC2_C or PC3_C bonded out, digital alternate functions require the corresponding switch to be closed. The symbol does not configure firmware.
- VLXSMPS drives the external inductor. VCAP terminals are passive in the library to allow for regulator configuration. Check the specific device's supply diagram before wiring them. The [H725 exposed pad](https://www.st.com/resource/en/datasheet/stm32h725rg.pdf#page=56) shares the VSS net.
- On the H725 and H735 VFQFPN68, PB10 and PB12 retain their I2C2 clock and alert choices. PB11 is absent, so those choices alone cannot provide a full I2C2 bus. I2C5 has SDA on PC9 or PC10 and SCL on PA8 or PC11. See the [H725 pin assignments](https://www.st.com/resource/en/datasheet/stm32h725rg.pdf#page=75).

### STM32H7 graphics package ground correction

**Recheck K3 before updating an existing design.** Older drawings of [STM32H7R7I8Kx](https://www.st.com/resource/en/datasheet/stm32h7r7i8.pdf#page=80) and [STM32H7S7I8Kx](https://www.st.com/resource/en/datasheet/stm32h7s7i8.pdf#page=83) labelled K3 as DVDD. On these UFBGA176 graphics variants, K3 belongs to VSS. TIARA groups K3 with the other 41 digital ground balls. Check the original wire, the updated board net and any existing saved symbol before routing. Keep the package-specific pinout when selecting a different variant.

### STM32H5 and U5 package choices

- Select the full order code before assigning a function. The [H563](https://www.st.com/resource/en/datasheet/stm32h563vi.pdf#page=17) and [H573](https://www.st.com/resource/en/datasheet/stm32h573vi.pdf#page=17) LQFP100 and LQFP144 SMPS variants lack Ethernet. Their LDO counterparts retain it. Select SWD or JTAG functions on the GPIO pins for debugging.
- The [H503 WLCSP25](https://www.st.com/resource/en/datasheet/stm32h503eb.pdf#page=48) combines VDD, VDDA and VREF+ at D4. C3 carries the corresponding grounds and VREF−. The UFQFPN32 uses exposed pad 33 for ground and VREF−.
- On the UFBGA144 versions of [U5F9](https://www.st.com/resource/en/datasheet/stm32u5f9zj.pdf#page=98) and [U5G9](https://www.st.com/resource/en/datasheet/stm32u5g9zj.pdf#page=102), check the regulator connections to VDD11 at D4 and J9 when updating a schematic. Older symbols omitted these pads.
- U5F parts lack [FDCAN](https://www.st.com/resource/en/datasheet/stm32u5f9zj.pdf#page=351). Use SDMMC2 on the U5F9 and U5G9 LQFP100 SMPS parts. For U599 and U5A9 in WLCSP208, select PC9 at D9 for the DAC trigger on EXTI line 9. TIARA omits the disputed PC5 route on P19.

### STM32L4 regulator and serial pins

- The P option can change the ball map. Recheck all connections to [STM32L452REYxP](https://www.st.com/resource/en/datasheet/stm32l452re.pdf#page=60) when updating from an older library. VDD12 is on B7 and H3. The 48-pin STM32L452CETxP retains its imported symbol pending confirmation of the external supply pinout.
- For [STM32L4P5QGIxS](https://www.st.com/resource/en/datasheet/stm32l4p5qg.pdf#page=308), S identifies the sawing option. C6 and L11 carry PG14 and PB11. The P variant uses those contacts for VDD12.
- Select UART5 on PC12, PD2, PB4 and PB5 of [STM32L4Q5RGTx](https://www.st.com/resource/en/datasheet/stm32l4q5rg.pdf#page=126). PB4 can carry RTS or DE. The TxP variant lacks PD2.

## KiCad digital isolators

The ADuM140x/141x, ISO672x/73xx/772x/776x and Si864x/866x layouts offer Standard and IEC 60617 views. Arrows show channel direction. In the IEC view, the slashes separate domains 1 and 2. A downward triangle inside a channel indicates a three-state output. Every pad has its own terminal. Connect both ground pins on each side when present. TIARA models internal ground connections only on ADuM1410, ADuM1411 and ADuM1412 in this group.

When updating a schematic, check newly exposed NC and ground terminals and the added NC pad 7 on ISO7340C and ISO7340FC. Si8663BD-AS and Si8663BD-B-IS require a wide SOIC-16 footprint. On Si864x and Si8661BD S2 orders the 8 mm figure describes the package. Check PCB pad geometry against the manufacturer's land pattern before relying on board creepage.

## Isolated interfaces and power converters

ADuM1255ASA+ and ADuM1255AWA+ have one-way clock transfer from SCL1 to SCL2. The ADuM1250 clock is bidirectional. On the wide ADuM1255AWA+, check the new [ADI land pattern](kicad/TIARA.pretty/AnalogDevices_SOIC-8_7.5x5.85mm_P1.27mm.kicad_mod) against the board. It follows [90-100146](https://mds.analog.com/api/public/content/90-100146.pdf). Existing boards retain their previous copper.

ISOW774x pin 8 can be used as EN or as an active-low fault output. On ADN465x, select LDO1 on pad 3 or LDO2 on pad 18 when using the corresponding regulator. Wire pads 3 and 9 together and pads 12 and 18 together on the board. Either side can also use direct 2.5 V power with the corresponding VIN and VDD tied externally.

Check exposed returns and unused terminals after updating a symbol. For ADuM5211, ADuM540x, ADuM541x and ADuM764x the symbol records documented internal ground bonds. Connect the specified returns on the board as well. Keep ISO121x SUB thermal copper separate from ground and from other SUB pads. Package isolation ratings do not establish PCB creepage.

## Phototransistor optocouplers

The 139 phototransistor layouts in [Isolator](kicad/Isolator.kicad_sym) have Standard and IEC 60617 views. New IEC placements use TFC. Both drawings keep the visible wire endpoints. Check the newly exposed NC contact on pad 3 of six-lead packages and leave it unwired. The LED pair on AC inputs accepts either polarity. ILD74 and ILQ74 alternate input and output pin order between channels.

Check existing board footprints before updating parts. [PC3H4 and PC3H4A](kicad/TIARA.pretty/Sharp_SOP-4_4.4x2.6mm_P1.27mm.kicad_mod) use 1.27 mm pitch. [Lite-On LTV-35xT](kicad/TIARA.pretty/LiteOn_SO-4_4.4x3.85mm_P2.54mm.kicad_mod), [single TCMT](kicad/TIARA.pretty/Vishay_SSOP-4_4.4x2.6mm_P1.27mm.kicad_mod) and [quad TCMT](kicad/TIARA.pretty/Vishay_SSOP-16_4.4x10.3mm_P1.27mm.kicad_mod) use manufacturer land drawings. SFH601-2X007 and SFH601-3X017 use 9.53 mm pad row spacing. Confirm the lead form on retired stock. Verify copper clearances, creepage and solder tolerances for the board. The component dielectric tests do not establish continuous working voltage.

For [SFH617A](https://www.vishay.com/docs/83740/sfh617a.pdf#page=4) and [SFH620A / SFH6206](https://www.vishay.com/docs/83675/sfh620a.pdf#page=4), the 5300 Vrms proof test lasts one second. The one-minute withstand rating is 4470 Vrms. Check CTR with the stated LED current and collector-emitter voltage. Order-specific NRND and EOL notices apply only to the listed variants.

## Optical receivers and switches

All 432 [Isolator](kicad/Isolator.kicad_sym) symbols now offer Standard and IEC 60617 views. In the 77 optical receivers and switches, both views preserve the 485 visible wire anchors. New IEC placements use TFC for signal conversion, BAB for the MID400 voltage monitor and QAC for TLP302x phototriacs.

When updating a schematic, check wiring near the 68 exposed NC terminals and eight restored pad 4 contacts. The [single-channel SO-8 parts](https://www.vishay.com/docs/84607/vo0600_vo0601_vo0611.pdf#page=1) have unused pads 1 and 4. Leave them separate from the output return on 5. EN is active high. Open-collector and open-drain outputs need pull-ups.

Check the ordered package before routing. The [TIARA footprints](kicad/TIARA.pretty) distinguish Broadcom and Vishay narrow SO-8 lands, Lite-On 6N135S-L and 6N136S-L gull-wing leads, and the longer HCNW wide DIP. [VOA300](https://www.vishay.com/docs/80180/voa300.pdf#page=6) uses the 8 mm clearance SMDIP footprint. NSL-32 uses formed leads. Verify the board's manufacturing and insulation requirements separately.

## FGC4 reference and Microchip gate driver

[Three additional PCB Modules from CERN](https://gitlab.com/ohwr/cern-kicad-libs/-/tree/4fd4d5fefcf9755c4177e229bacf3c075b883a66) have Standard and IEC 60617 views.

Choose `PCBM_EDA-05188-V1-0_a` to wire the 22 contacts of the FGC4 voltage reference. Its inset shows the two rows from the top, with pad 1 at the upper left. The base order `PCBM_EDA-05188-V1-0` is a placement guide without pads. Both share the same device value. Check the symbol name before placing one.

`PCBM_MICROCHIP_2ASC-12A1HP-DC` is a gate driver assembly guide. Wire the mating connectors separately. J1 uses positions 1–14. For J2 add 14 to each local number and for J3 add 22 to read the [Microchip pin table](https://ww1.microchip.com/downloads/aemDocuments/documents/DGD/ProductDocuments/DataSheets/2ASC-12A1HP_spec_V07.pdf#page=7). J3 serves channel 1 and J2 serves channel 2. Read J1 from 1 to 14 and both outputs from 8 to 1 from top to bottom, as marked on the front silkscreen.

## Trenz modules and mating connectors

Use a separate connector symbol for the board wiring. The contact numbers and dashed shield outlines are guides. Only the original MEC terminals on TE0712 and TE0714 connect to nets. The generic TE0807 has four unplated mounting holes.

* TE0712 unit 3 is JM3. The original drawing repeated JM2.
* Both TE0714 views use JM2 pin 13 for B15_L1_N and 15 for B15_L1_P. The [revision 04 schematic](https://www.trenz-electronic.de/trenzdownloads/Trenz_Electronic/Modules_and_Module_Carriers/3x4/TE0714/REV04/Documents/SCH-TE0714-04-52I-7-B.PDF#page=4) names the flash IO0 signal SPI-DQO. The [alternate CERN layout](https://gitlab.com/ohwr/cern-kicad-libs/-/tree/4fd4d5fefcf9755c4177e229bacf3c075b883a66) puts even numbers on the left. The contact assignments are identical.
* TE0741 uses carrier-side JB numbering. Each adjacent odd/even pair swaps when looking up the corresponding module-side JM contacts. For example, JB1 position 27 mates with JM1 position 28 (EN1). Select the FPGA by the exact order. The 04-D2C module uses XC7K325T and 05-A2C uses XC7K70T.

## Raspberry Pi assembly guides

Wire the mating connectors separately. The CM5116064 and Zero 2 W placement guides preserve the board outlines and contact names without adding terminals to the netlist.

* The wireless CM5116064 has 16 GB RAM and 64 GB eMMC. Its PCB measures 55 × 40 mm. The left table covers contacts 1–100 and the right table 101–200. Keep the 5 V inputs distinct from the 3.3 V and 1.8 V outputs. Check the carrier copper and enclosure against [CM5 sections 4.1.1 and 4.1.2](https://datasheets.raspberrypi.com/cm5/cm5-datasheet.pdf#page=17) before using the internal antenna.
* The Zero 2 W shows the J8 schedule above a [board top view](https://datasheets.raspberrypi.com/rpizero2/raspberry-pi-zero-2-w-mechanical-drawing.pdf). The square at the lower left of the header marks pin 1. The two Micro USB ports have separate functions. The rightmost port supplies power.

## Intel module contact guides

The Edison and MAX 10 symbols place the assembly on the board. Wire the mating connectors separately. Only the original plated mounting pads are terminals.

* Read Edison from above through the PCB, as in [Intel Figure 25](https://dl.btc.pl/kamami_wa/edisonmodule_hg_331189004.pdf#page=42). The square at lower right marks contact 1. Contacts 8 and 10 supply 3.3 V. Contact 12 supplies 1.8 V. A trailing # marks active low.
* [Altera's MAX 10 kit](https://community.altera.com/t5/s/jgyke29768/attachments/jgyke29768/fpga-device/53918/2/EK-10M08E144%20data%20sheet.pdf#page=19) uses J3 and J5 for digital I/O. J4 pairs each Arduino input with its ADC channel. The [board schematic](https://unagidojyou.com/document/2024/10/Altera_10M08S_E144_eval_schematic_REV_1_0.pdf#page=4) leaves J2 positions 1 and 8 unconnected. The tables for unfitted J8 and J9 follow sheets 6 and 7. In `60/B16P`, 60 is the FPGA package pin and B16P is the differential signal. VCC_IO names indicate bank supplies.

## Teensy 4.1 assembly guides

Both CERN entries place the same board with a padless footprint. Use separate connector symbols for wiring. **When updating an existing alternate symbol, check any wire that ended at MEC1.** That ground pin had no matching footprint pad. Connect the wire to an actual ground on the mating connector before updating the PCB.

* Read the [PJRC pinout](https://www.pjrc.com/teensy/card11a_rev4_web.pdf) with USB at the top. Each strip has its own positions 1–24. The first number in a signal label is the digital pin. Pin 16 supports A2, RX4 and SCL1. Pin 17 supports A3, TX4 and SDA1. The pulse marks PWM capability.
* The lower panel follows [PJRC's additional pin groups](https://www.pjrc.com/teensy/card11b_rev4_web.pdf). The QSPI sites share clock and data lines. Their chip selects are 48 and 51. Check which [board variant](https://www.pjrc.com/store/teensy41.html) is fitted before using Ethernet. The compact alternate is a placement marker.

## Olimex STM32-E407 assembly guides

Both symbols retain one GND terminal, MEC1, shared by four plated mounting holes on the carrier footprint. Use separate connector symbols for wiring. Check the actual hardware before relying on mounting screws for a ground return.

* The full guide follows [Olimex Rev F](https://github.com/OLIMEX/STM32F4/blob/47e87bc826042b833a0f38d230af9ac55e701d73/HARDWARE/STM32-E407/STM32-E407_Rev_F.pdf). Positions 19 and 20 of each expansion header are +5 V and GND. An asterisk marks a series resistor absent on the published schematic. Check R36 for PD pin 5 and R43–R46 for PG pins 13, 14, 16 and 17 before using those signals.
* CON4 pin 7 is AGND, connected to GND through the normally closed AGND_E bridge. JTAG pin 15 is RST and pin 3 is TRST. The R-T bridge is normally open. The guide uses the schematic where it differs from the [2021 manual](https://www.olimex.com/Products/ARM/ST/STM32-E407/resources/STM32-E407.pdf#page=14).
* CON1–CON4 each offer two alternative rows. The RJ45 guide uses cable-side numbering. TERM marks the termination network. Check the board revision and jumper settings before using the guide for another assembly.

## TI LAUNCHXL-F28379D assembly guides

Both symbols use the shared MEC1 ground terminal for the four plated carrier mounts. Place the mating headers separately to wire signals. Check the actual board and mounting hardware before using screws as a ground path.

* The full drawing follows [TI SPRUI77C, tables 5–8](https://www.ti.com/lit/ug/sprui77c/sprui77c.pdf#page=8) for revision 2.0. The centre of each pair shows local positions 1–10. The outer numbers are BoosterPack positions 1–80. The square marks local pin 1, which is at the bottom on the right. Smaller labels show possible alternate functions.
* The routing table distinguishes the six fitted BoosterPack links from the unpopulated J9 alternatives. GPIO32 connects directly to J1 pin 2 and J9 pin 59. Check [section 5.5](https://www.ti.com/lit/ug/sprui77c/sprui77c.pdf#page=7) for other revisions. DAC1 through DAC4 use filtered PWM. DACOUTA and DACOUTB identify different functions on the analog inputs.

## ST Nucleo and Discovery assembly guides

Read these pin maps from the top of the board with the debug USB connector at the top. Each square marks pin 1. Odd and even numbers occupy adjacent columns. Place separate mating headers to connect signals. The carrier footprints have no electrical pads. Check which headers are fitted on the actual board.

* [NUCLEO-F207ZG, UM1974 Table 21](https://www.st.com/resource/en/user_manual/dm00244518-stm32-nucleo144-boards-mb1137-stmicroelectronics.pdf#page=70) uses a dash for unassigned Morpho positions. Both CN11 and CN12 end at 70.
* [NUCLEO-H723ZG, UM2407 Table 22](https://www.st.com/resource/en/user_manual/dm00499160-stm32h7-nucleo-144-boards-mb1364-stmicroelectronics.pdf#page=43) identifies the MB1364 connections. CN12 pin 55 is PE13 and pin 57 is PF13 on both Nucleo boards. Check the power names before swapping boards.
* [STM32F407G-DISC1, UM1472 Figure 3](https://www.st.com/resource/en/user_manual/um1472-discovery-kit-for-stm32f407-mcus-stmicroelectronics.pdf#page=13) shows the two 50-position headers. The library key retains CERN's STM32F407-DISC1 spelling for compatibility.

## Original BeagleBone Rev A6 assembly guide

With Ethernet at the top, read P9 on the left and P8 on the right. Squares mark pin 1. The ten P6 contacts appear separately below P9. The BOOT labels identify the P8 signals sampled for boot configuration. Check the [Rev A6 manual, sections 6.13 and 7.2](https://old.beagleboard.org/static/Docs/Hardware/BONE_SRM.pdf#page=54) before assigning pin functions. The drawing follows the [C2 production nets](https://old.beagleboard.org/static/Docs/Hardware/BONE_MFG.zip) and [A6 BOM](https://old.beagleboard.org/static/Docs/Hardware/BONE_BOM.xls). P7 is unpopulated.

Place separate mating connectors for wiring. The CERN assembly marker has no electrical pins. Its four plated carrier mounts remain unassigned. On the module itself, the mounting holes share GND_EARTH with the shields. R138 links that net to DGND. Verify the mounting hardware before relying on electrical contact.

## Kria K26C carrier guide

The CERN lookup key remains PCBM_XILINX_SM-K26-XCL2G. The catalogue description specifies the commercial model with encryption disabled, listed as SM-K26-XCL2GC-ED in [DS987 v1.3, table 1](https://www.amd.com/content/dam/xilinx/support/documents/data_sheets/ds987-k26-som.pdf#page=1). AMD removed those variants from the [ordering table in v1.4](https://docs.amd.com/r/en-US/ds987-k26-som/Revision-History).

Units 1 and 2 cover [SOM240_1](https://docs.amd.com/r/en-US/ds987-k26-som/SOM240_1-Connector-Pinout). Units 3 and 4 cover [SOM240_2](https://docs.amd.com/r/en-US/ds987-k26-som/SOM240_2-Connector-Pinout). Within each connector the first unit shows columns A and B, the second C and D. The number ranges run down the page. B28 and C32 of SOM240_1 have optional PMU functions. The current names do not assume watchdog or shutdown configuration.

Unit 5 shows the four unnumbered holes in the CERN carrier footprint and the [removable module standoff option](https://docs.amd.com/r/en-US/ug1091-carrier-card-design/Board-to-Board-Assembly-Guidelines-K26-SOM). Use separate mating connectors for wiring. All five units are assembly guides with no electrical terminals.

## Jetson AGX Xavier carrier guide

The ten units retain CERN's original grouping. Read each column downwards. The contact numbers identify the mating connector. Use a separate 699-contact connector for wiring. The carrier marker has four mounting locations and no electrical terminals. TIARA preserves the IC reference for Standard placement and uses KE for a new IEC placement.

The guide follows [NVIDIA DS-09654-002 v1.6, section 3.3](https://openzeka.com/en/wp-content/uploads/2022/08/Jetson-AGX-Xavier-Series-Datasheet_DS09654002v1.6.pdf#page=43). RSVD marks reserved contacts. [L48](https://openzeka.com/en/wp-content/uploads/2022/08/Jetson-AGX-Xavier-Series-Datasheet_DS09654002v1.6.pdf#page=65) requires a 10 kΩ pull-down. [G59](https://openzeka.com/en/wp-content/uploads/2022/08/Jetson-AGX-Xavier-Series-Datasheet_DS09654002v1.6.pdf#page=57) carries the temperature sensor's open-drain output despite the NC_03 name. The ground ranges preserve the original section order. Each ground contact retains its own address.

## CERN dual D and JK flip-flops

Choose **Alternate** in the KiCad 9 Standard Logic library for the DIN EN 60617 drawing. TIARA assigns **CF** to new placements of these eight alternatives and keeps **IC** on Standard. A and B share the two implicit supply pins. Check the net names before connecting mixed-voltage logic. CERN uses VDD/VSS on 4013 and VCC/GND on the other seven symbols, including the [HEF4027B](https://assets.nexperia.com/documents/data-sheet/HEF4027B.pdf#page=3), whose data sheet calls them VDD/VSS.

| Symbol including any listed variant | Sample edge | Asynchronous set and reset | Data inputs |
| --- | --- | --- | --- |
| [4013](https://www.ti.com/lit/ds/symlink/cd4013b.pdf) | Rising | High | D |
| 4027 | Rising | High | J and K |
| [74109](https://www.ti.com/lit/ds/symlink/cd74act109.pdf), 74109_a | Rising | Low | J and complemented K |
| [74112](https://www.ti.com/lit/ds/symlink/sn74lvc112a.pdf), [74112_a](https://assets.nexperia.com/documents/data-sheet/74HC_HCT112.pdf) | Falling | Low | J and K |
| [7474](https://www.ti.com/lit/ds/symlink/sn74lvc74a.pdf), 7474_a | Rising | Low | D |

Older 74112 drawings could imply a rising edge or omit the clock wedge. Check pins 1 and 13 when updating a schematic. The new views use KiCad clock styles. In Alternate, C1 controls the inputs marked 1D or 1J and 1K. S and R act independently of C1. Consult the part's function table before driving both asynchronous inputs at once.

## CERN quad set/reset latches

The [4043 and 4044](https://www.ti.com/lit/ds/symlink/cd4043b.pdf) have different pinouts. On the 4043, output A is pin 2 and pin 13 is unused. On the 4044, output A is pin 13 and pin 2 is unused. The 4043 sets and resets high. The 4044 sets and resets low. All four sections show the same enable pin 5. Low disconnects the outputs while the latches can still change state. The downward marker inside the Alternate view identifies a three-state output. VDD and VSS are implicit.

The separate `4043_under test` entry duplicates CERN's 4043 pinout and has no assigned stock. For the [74279](https://www.ti.com/lit/ds/symlink/sn74ls279a.pdf), either active-low set input can set section A or C. Sections B and D each have one set input. Outputs have no enable. VCC and GND are implicit. TIARA uses CF for new placements of each IEC alternative.

## CERN one-shots

Choose **Alternate** for the DIN EN 60617 diagram. TIARA assigns GFB to new IEC placements and IC to Standard. The internal wedge marks a rising transition at the combined trigger gate. The analog timing terminals use KiCad's non-logic pin style. A 1 beside the pulse means that a second trigger cannot restart an active pulse.

| Symbol | Retriggerable | What can start a pulse |
| --- | --- | --- |
| [74121](https://www.ti.com/lit/ds/symlink/sn74121.pdf) | No | Either A input falling while the other is high and B is high, or B rising while at least one A input is low. B has hysteresis. |
| [74123](https://www.ti.com/lit/ds/symlink/sn74ls123.pdf#page=2), [74123_a](https://assets.nexperia.com/documents/data-sheet/74HC_HCT123.pdf#page=5) | Yes | A falling with B high, B rising with A low, or clear released with A low and B high. |
| [74221](https://www.ti.com/lit/ds/symlink/sn74ls221.pdf#page=2), [74221_a](https://assets.nexperia.com/documents/data-sheet/74HCT221.pdf#page=5) | No | As on the 123, with part-specific conditions on release of reset. Check the function table for the required input sequence during reset. |
| [74423](https://www.ti.com/lit/ds/symlink/sn74ls423.pdf) | Yes | A falling with B high or B rising with A low. Releasing clear alone cannot start a pulse. |

On the dual parts, clear low overrides the triggers and terminates the pulse. The Schmitt markings show the input characteristics common to the assigned parts. Check the exact manufacturer part for additional hysteresis. The 74121 has explicit supply pins and four unused leads. The dual parts retain shared, implicit VCC and GND.

## CERN CMOS timing devices

Choose **Alternate** for the DIN EN 60617 drawing. TIARA assigns GFB to new IEC placements. Standard keeps IC.

On the [HEF4047B](https://assets.nexperia.com/documents/data-sheet/HEF4047B.pdf#page=4), pin 5 high or pin 4 low enables astable operation. Pin 13 runs at twice the frequency of pins 10 and 11 in that mode. In one-shot mode, a rising edge on 8 with 6 low or a falling edge on 6 with 8 high can trigger the pulse. For retriggering, drive 12 and 8 together with the same positive pulse. Master reset 9 is active high. The resistor goes between 2 and 3, the capacitor between 1 and 3.

The dual CMOS timers have the opposite trigger gating to the 74LS123. On the [HEF4528B](https://assets.nexperia.com/documents/data-sheet/HEF4528B.pdf#page=3) and [HEF4538B](https://assets.nexperia.com/documents/data-sheet/HEF4538B.pdf#page=3), pin 4 rising requires 5 high, and pin 5 falling requires 4 low. The corresponding pins on the second half are 12 and 11. Reset 3 or 13 is active low. Connect capacitor returns 1 and 15 to ground as specified. On 4528 the timing pins are passive and VDD/VSS stay implicit.

[CD4098B Figure 4](https://www.ti.com/lit/ds/symlink/cd4098b.pdf#page=2) identifies an internal connection among 1, 8 and 15. TIARA joins the selected half's return to VSS using `TIARA_Bonds`. The timing node on 2 or 14 stays independent. The unassigned 744538 is a generic symbol. Check the stock record when choosing among the five 4538 drawings.

## CERN timers and dividers

In Standard Logic, choose **Alternate** for the DIN EN 60617 drawing. New IEC placements use GFB for 14528 and 74123_b and KE for 4060, 744060, 4521, 4536 and 74294. Standard placements retain IC.

- On 14528 the two visible VSS pins are supply inputs. The [MC14528B block diagram](https://www.onsemi.com/download/data-sheet/pdf/mc14528b-d.pdf#page=2) also identifies pin 8 as VSS. Connect the returns as shown. The [CD74HC123](https://www.ti.com/lit/ds/symlink/cd74hc123.pdf#page=2) has a separate trigger path on reset release.
- The CT values in the divider drawings count from zero. For example, Q4 carries bit 3. Both 4060 variants skip Q11. The [MC74HC4060A pin diagram](https://www.onsemi.com/download/data-sheet/pdf/mc74hc4060a-d.pdf#page=6) places OSC1 at 10 and OSC2 at 9. Both rail pairs on 4521 remain separate.
- On [MC14536B](https://www.onsemi.com/download/data-sheet/pdf/mc14536b-d.pdf#page=5), the bypass flag changes the base stage by eight. On [SN74LS294](https://www.ti.com/lit/ds/symlink/sn74ls294.pdf#page=12), codes zero and one inhibit counting and TP is a test output.

## CERN counters

The Standard Logic keys 4017, 4018, 4029, 4029_a, 4516, 4520, 74390, 74393, 744040 and 7490 use KE for new IEC placements. Standard drawings retain IC. Select **Alternate** in KiCad 9.

- The 4017 outputs decode decimal states. The 4018 exposes inverted register taps for [external feedback](https://www.ti.com/lit/ds/symlink/cd4018b.pdf). Its division ratio depends on the circuit.
- On both 4029 variants, pin 4 carries the least significant preset bit and pin 6 carries the corresponding output. The manufacturer labels start at zero on 4029 and one on 4029_a. In the IEC drawings, G2 qualifies counting and carry. M3 selects up counting when high. M4 selects binary operation when high on 4029 devices.
- The [74HC390](https://assets.nexperia.com/documents/data-sheet/74HC_HCT390.pdf) shares a reset between two independently clocked sections in each half. The [SN74LS90](https://www.ti.com/lit/ds/symlink/sn74ls90.pdf#page=2) also leaves the interstage connection external. Wire QA to CKB for BCD counting or QD to CKA for bi-quinary counting. On SN74LS90, driving both set-to-nine inputs high overrides the reset pair, as shown in the [reset/count function table](https://www.ti.com/lit/ds/symlink/sn74ls90.pdf#page=3).

## CERN synchronous counters

In Standard Logic, choose **Alternate** in KiCad 9 for the IEC drawings of 74161, 74163, 74190, 74193, 74269, MC100EP016AFA and MC100EP016AMN. TIARA assigns KE on new IEC placements and IC on Standard.

- Pin 1 clears the [SN74HC161](https://www.ti.com/lit/ds/symlink/sn74hc161.pdf#page=2) immediately. The [74ACT163](https://www.mouser.com/datasheet/2/149/74ac163-289171.pdf#page=2) resets on the rising clock edge. Both count in binary.
- The 74190 and 74193 have separate static and dynamic clock paths. The branch before each edge mark provides the clock level for carry or borrow. The 74269 counts up with U/D high and down with U/D low.
- Use [MC100EP016A](https://www.onsemi.com/download/data-sheet/pdf/mc100ep016a-d.pdf) pin 12 for cascading. Pins 10 and 11 form the standalone differential output. Connect all VCC and VEE leads. The QFN drawing includes pad 33 on VEE. TIARA records that internal connection in the hidden `TIARA_Bonds` property.

## CERN shift registers

Select **Alternate** for the DIN EN 60617 drawing. TIARA assigns KE to new IEC placements and IC to Standard. Both drawings keep the same external pin positions.

- For the 164 and 165 with Schmitt inputs, select [74LV165APW](https://assets.nexperia.com/documents/data-sheet/74LV165A.pdf), [SN74HCS164D](https://www.ti.com/lit/ds/symlink/sn74hcs164.pdf) or [SN74HCS165DYY](https://www.ti.com/lit/ds/symlink/sn74hcs165.pdf). For the 17-pad QFN use [SN74LV165ARGY](https://www.ti.com/lit/ds/symlink/sn74lv165a.pdf#page=3). The generic 74165_a has 16 contacts.
- The 165 loads immediately when pin 1 goes low. The [166](https://www.ti.com/lit/ds/symlink/sn74lv166a.pdf#page=10) loads on the clock edge with pin 15 low. The two clock inputs share an OR stage. Raising either input while the other is low can clock the device.
- The [4094](https://www.ti.com/lit/ds/symlink/cd74hc4094.pdf#page=10) strobe opens a transparent latch. QS1 changes on the rising edge and QS2 on the following falling edge. Only the eight parallel outputs have a high-impedance state.
- On the [74LVC594](https://assets.nexperia.com/documents/data-sheet/74LVC594A.pdf), pin 13 clears the output register. On the [74LVC595](https://assets.nexperia.com/documents/data-sheet/74LVC595A.pdf) it enables the parallel outputs. Check the package instructions for exposed pads. Pad 17 on 74595_a and SN74LV165ARGY is a separate passive contact.
- On the [TPIC6595](https://www.ti.com/lit/ds/symlink/tpic6595.pdf), wire **all four** PGND pins. TIARA records the internal connection between 1, 10, 11 and 20. LGND on pin 19 stays separate. With outputs enabled, a stored one makes the corresponding drain sink current.

## CERN parallel registers and latches

The Standard Logic entries below offer a DIN EN 60617 drawing under **Alternate**. TIARA assigns CF on new IEC placements and IC on Standard.

- On 74174, 74175 and 74273, pin 1 clears all stages immediately when low. The clock captures each D input on the rising edge. Each [74175](https://www.ti.com/lit/ds/symlink/sn74hc175.pdf) stage has both a true and an inverted output.
- On 74373, 74374, 74573 and their variants, low pin 1 enables the bus outputs. The [373 and 374](https://www.ti.com/lit/ds/symlink/sn74ls373.pdf) share a pinout. Pin 11 opens the 373 latch while high and clocks the 374 on a rising edge. The 573 also uses a transparent latch, with the data pins grouped on one side of the package.
- On 74573_b the [RKS thermal pad](https://www.ti.com/lit/ds/symlink/sn74ac573-q1.pdf#page=3) is a separate passive contact. Pin 10 is ground. Pad 21 may connect to ground or float. Keep it off other nets.

## CERN comparators, adder, encoders and display drivers

Choose **Alternate** for the DIN EN 60617 drawings. TIARA assigns KE on new IEC placements and IC on Standard.

- On 4585, P represents A and Q represents B. The cascade inputs and outputs have distinct names. On [74682](https://www.ti.com/lit/ds/symlink/sn74hc682.pdf) the Q inputs include pull-ups. The 74684 lacks those pull-ups. The [74688](https://www.ti.com/lit/ds/symlink/sn74hc688.pdf#page=7) compares for equality only. High pin 1 forces pin 19 high.
- The [74283](https://www.ti.com/lit/ds/symlink/cd74hc283.pdf) interleaves its operands. P0 and Q0 are the least significant bits. Carry enters at pin 7 and leaves at pin 9.
- On both priority encoders the highest numbered low input wins. When disabled or idle, [74148](https://www.ti.com/lit/ds/symlink/sn74ls148.pdf#page=3) drives the address high and [74348](https://www.ti.com/lit/ds/symlink/sn74ls348.pdf) releases the address bus. GS and EO remain driven.
- The [7447](https://www.ti.com/lit/ds/symlink/sn74ls47.pdf#page=3) sinks segment current. Its shared blanking and ripple output overrides lamp test. On [744511](https://assets.nexperia.com/documents/data-sheet/74HC_HCT4511.pdf#page=5), lamp test overrides blanking and pin 4 is input only.
- Pin 5 low makes 744511 transparent. On [4543](https://assets.nexperia.com/documents/data-sheet/HEF4543B.pdf#page=4), **pin 1 high** passes data through. Low holds the digit. The IEC control follows the function table. High PH reverses segment polarity, including the blank state.

## CERN decoders and demultiplexers

Standard Logic keeps the original keys, connection points and IC references. New IEC placements use KE. The IEC drawing follows DIN EN 60617-12 examples 12-32-01 and 12-33-03. The address numbers are bit indices, with 0 for the least significant bit. The output number is the selected address. Circles are native inverted pin styles.

- On 4555, 4556, 74139 and 74139_a, pins 1 and 15 enable their respective halves when low. Only 4555 selects a high output. Place unit A for the shared hidden VCC and GND pins. On 4555 and 4556 these correspond to VDD and VSS. Check those net names on designs with separate supply domains.
- On the 138 and 238 families, pins 4 and 5 must be low and 6 high. The 238 selects a high output. The 138 selects a low output. On 74138 and 74138ARSV, CERN names pins 1 through 6 A, B, C, /G2A, /G2B and G1. The [TI SN74LVC138A pin table](https://www.ti.com/lit/ds/symlink/sn74lvc138a.pdf#page=3) names them A0, A1, A2, /G0, /G1 and G2. Use the pad number when comparing enable names. RSV has no center pad.
- Choose `74138_a_Schmitt` for [74AHC138PW](https://assets.nexperia.com/documents/data-sheet/74AHC_AHCT138.pdf) and [74LVC138APW](https://assets.nexperia.com/documents/data-sheet/74LVC138A.pdf). Both specify hysteresis on all six inputs. The shared HC drawing omits that claim. The stock database is separate and still uses the original keys until the proposed remap is applied.
- Both enables on 74154 must be low. Pins 23 through 20 carry the address from least to most significant bit. The sixteen active-low outputs skip ground on pin 12.

## CERN latched decoders and multiplexers

Standard Logic keeps the original keys, pin names and wire positions. Standard placements use IC. The IEC variants use KE for the eleven logic devices and KFA for the bilateral bus switch. The selector numbers start at zero. Use the pin numbers to compare manufacturers with different signal names.

- On [4514](https://assets.nexperia.com/documents/data-sheet/74HC_HCT4514.pdf#page=4), LE high passes the address through. LE low holds it. High on pin 23 forces all outputs low without changing the address latch.
- The 151 and 251 select one of eight inputs and provide complementary outputs. With enable high, 151 drives pins 5 and 6 low and high respectively. The 251 releases both outputs. The 153 and [253](https://assets.nexperia.com/documents/data-sheet/74HC_HCT253.pdf#page=4) use separate enables for the two banks. On 253, pins 3–6 and 10–13 are inputs. Pins 7 and 9 are three-state outputs.
- The 157 and 158 select one of two inputs on each channel. The 158 inverts all four results. With enable high, 157 drives low, 158 drives high and 257 releases the bus. The [74AC11257](https://www.ti.com/lit/ds/symlink/74ac11257.pdf) uses twenty pads with six supply leads.
- On [SN74CB3T3257](https://www.ti.com/lit/ds/symlink/sn74cb3t3257.pdf), high on pin 15 opens every path. With pin 15 low, S low connects each A to its B1 and S high connects it to B2. The IEC view uses G2 to gate the transmission selector 2X0/1 as in DIN EN 60617-12, 12-37-06. All twelve signal terminals remain bidirectional. The drawing does not permanently join any pads.

## CERN bilateral switches and analog multiplexers

Standard placements keep IC. IEC placements use KFA for the switched signal paths. The MDX sections follow DIN EN 60617-12, 12-17A and 12-37-06. An X dependency identifies a possible connection. Signals can travel either way, and placing the symbol leaves the nets separate. A common control block operates each section independently. The [alt] library keys preserve their own pad positions.

- Pin 6 high opens the 4051, 4052 and 4053 paths. Pin 15 high opens the 4067 paths. On 4051, A on pin 11 selects the least significant address bit. On 4067, the address order from least to most significant is 10, 11, 14, 13.
- On [SN74LV4051A](https://www.ti.com/lit/ds/symlink/sn74lv4051a.pdf#page=3), pads 7 and 8 both connect to ground. On [TC74HC4051A](https://toshiba.semicon-storage.com/info/TC74HC4051AFT_datasheet_en_20161018.pdf?did=16132&prodName=TC74HC4051AFT#page=2), pad 7 is VEE and pad 8 is ground. For Toshiba terminal names, choose 4051_a or 4051_a [alt] in the corresponding orientation. The original catalogue assignments use the equivalent EN and X naming.
- [74LVC2G3157](https://assets.nexperia.com/documents/data-sheet/74LVC2G3157.pdf) selects Y0 when S is low and Y1 when high. Both select inputs have Schmitt action. [74HC2G66](https://assets.nexperia.com/documents/data-sheet/74HC_HCT2G66.pdf) closes each switch when its enable is high. Both dual parts retain the shared implicit VCC and GND terminals in each unit. Check those names on designs with separate supply domains.
- [SN74CB3T3384](https://www.ti.com/lit/ds/symlink/sn74cb3t3384.pdf) has two groups of five paths. Low on pad 1 enables the first group. Low on pad 13 enables the second. Equal control numbers in separate sections do not join the channels.

## CERN bus switches and three-state drivers

New IEC placements use KFA for the switched paths, KFC for line drivers and TFC for the 74LV4T125-Q1 translator. The standard view retains IC. An open downward triangle inside a driver marks a three-state output. Polarity bubbles use the pin's graphic style.

- [74CB3T16210](https://www.ti.com/lit/ds/symlink/sn74cb3t16210.pdf) has two separately enabled banks and NC on pad 1. On the [74CBT16233](https://www.ti.com/lit/ds/symlink/sn74cbt16233.pdf) the first bank uses paths 0 and 1, the second 2 and 3. With TEST low, SEL low connects A to B1 and SEL high selects B2. TEST high connects all three terminals in each channel of that bank.
- Select 74126_Schmitt for the [74LVC126A](https://assets.nexperia.com/documents/data-sheet/74LVC126A.pdf) and [74HCS126](https://www.ti.com/lit/ds/symlink/sn74hcs126.pdf). The split 74126_a keeps hidden VCC and GND pins in unit A. Use the single-body view with explicit supplies on multi-rail designs.
- On the [74VHC9125](https://toshiba.semicon-storage.com/info/74VHC9125FT_datasheet_en_20201229.pdf?did=15468&prodName=74VHC9125FT), low CONT inverts channels 1 through 4 and high G disables them. Channel 5 always drives the inverse of A5.
- Both enables must be low on the 827, 828 and [ACT8541](https://www.ti.com/lit/ds/symlink/sn74act8541.pdf). The 828 inverts all ten channels. The ACT8541 has eight channels. Its RKS thermal pad can be grounded or left open.

## CERN octal transceivers

IEC placements use KFC for the line drivers and TFC for the two voltage translators. The standard view retains IC. Low OE or G asserts EN1. DIR drives EN2. The A port carries the complemented 2 in its dependency label, so it drives when DIR is low. B drives when DIR is high. A high OE or G disables both drivers.

- Each path on [74640 and 74642](https://www.ti.com/lit/ds/symlink/sn74ls640.pdf) crosses exactly one inversion bubble, on the shared B pin. The 640 has three-state outputs. The 642 has open-collector outputs that need pull-ups.
- [742245A and 742245ABQ](https://assets.nexperia.com/documents/data-sheet/74LVC2245A.pdf) have Schmitt inputs and 30 ohm series termination. BQ pad 21 can float or connect to ground. On the [74245_c RGY package](https://www.ti.com/lit/an/scba017d/scba017d.pdf#page=12), solder the exposed pad to a thermal land. The exposed pad does not replace pin 10.
- Pad 23 is NC on [743245](https://www.ti.com/lit/ds/symlink/sn74lvcc3245a.pdf#page=3) and VCCB on [744245](https://www.ti.com/lit/ds/symlink/sn74lvc4245a.pdf#page=3). Check both port voltages. The controls reference VCCA on each device.
- The 25 ohm rating of 7425245 describes the transmission line it can drive. The [ABTH](https://www.ti.com/lit/ds/symlink/sn74abth25245.pdf) assignment includes bus hold. Check floating input behavior before substituting the [BCT](https://www.ti.com/lit/ds/symlink/sn74bct25245.pdf) version.

## CERN dual-supply transceivers

IEC placements use TFC. The X/Y marking indicates level translation. High DIR sends A to B. The bar over a direction index on the A side selects the reverse path. High OE disables both directions of the corresponding bank.

- [742T45](https://www.ti.com/lit/ds/symlink/sn74avc2t45.pdf) has one direction control and no independent output disable. [742T245](https://www.ti.com/lit/ds/symlink/sn74avc2t245.pdf) has separate direction controls and a common enable. The two 744T245 layouts each control two pairs. The 16-bit and 20-bit devices control two banks of eight and ten respectively.
- On [74AXC8T245](https://www.ti.com/lit/ds/symlink/sn74axc8t245-q1.pdf#page=22), DIR1 controls bits 1–4. A high DIR2 reverses bits 5–8 relative to DIR1. Pad 11 is DIR2 on this part and ground on 748T245. A low DIR2 selects the same direction for all eight bits.
- Use 748T245_Schmitt for the [SN74LXCH8T245](https://www.ti.com/lit/ds/symlink/sn74lxch8t245.pdf#page=20). DIR and OE have Schmitt inputs with weak pull-downs. Data bus hold and power isolation differ between device families. Consult the specific order code before substituting a part.

## CERN wide drivers, registers and transceivers

IEC placements use KFC for the line drivers and bus transceivers, TFC for the dual-supply 164245 and CF for the storage devices. Standard placements retain IC. The split layouts keep the shared implicit power pins. For explicit power wiring use the single-body layout where one exists.

- The 25244 drives two groups of four lines. The 16244 drives four groups of four. Low OE enables the associated group. The [25244 line rating](https://www.ti.com/lit/ds/symlink/sn74bct25244.pdf) describes the load. Series termination and bus hold depend on the exact order code.
- On both [164245](https://www.ti.com/lit/ds/symlink/sn74alvc164245.pdf#page=3) layouts, VCCA uses pads 31 and 42 and VCCB uses 7 and 18. The 16245 layouts use one supply. High DIR or T selects A to B.
- [162373](https://www.ti.com/lit/ds/symlink/sn74alvch162373.pdf) and [16373](https://www.ti.com/lit/ds/symlink/sn74auc16373.pdf) are transparent while LE is high. The [16374](https://www.ti.com/lit/ds/symlink/sn74alvch16374.pdf) samples on rising edges. All four supply pins are VCC. High OE releases the outputs without stopping storage.
- On the [16646](https://www.ti.com/lit/ds/symlink/sn74alvch16646.pdf#page=2) each bank shows the full paths on its first bit. CLKAB captures A and CLKBA captures B on rising edges, even with both drivers disabled. SAB and SBA select stored data when high and live data when low.

## CERN eight-input CMOS gates

The IEC view uses KE. Standard placements retain IC. Both styles preserve functional pin locations.

- [CD4068B](https://www.ti.com/lit/ds/symlink/cd4068b.pdf) and [CD4078B](https://www.ti.com/lit/ds/symlink/cd4078b.pdf) provide complementary outputs. Pad 1 gives AND or OR respectively. Pad 13 gives NAND or NOR with a native inverted pin. Pads 6 and 8 are hidden no-connects. Supply pins remain implicit.
- [CD4048B](https://www.ti.com/lit/ds/symlink/cd4048b.pdf#page=2) has two groups of four inputs. Ka inverts individual inputs when high and Kb inverts each group result when high. EXPAND joins both results at the final OR. Kc low inverts that result. Kd low releases the output. Tie unused EXPAND to VSS.

## CERN ECL translators

Standard placements keep IC. IEC placements use TFC. Read the level marking from input to output. A native inverted pin identifies the complementary side of a pair. The two signals form one channel.

- [MC100LVELT22](https://www.onsemi.com/download/data-sheet/pdf/mc100lvelt22-d.pdf#page=2) accepts D0 on 7 and D1 on 6. The positive outputs use 1 and 3. On [MC100EPT23](https://www.onsemi.com/download/data-sheet/pdf/mc100ept23-d.pdf#page=2) the second receiver uses 4 for D1, 3 for its complement and 6 for Q1.
- For [SY100EPT21LZG](https://ww1.microchip.com/downloads/aemDocuments/documents/OTH/ProductDocuments/DataSheets/sy100ept21l.pdf), select SY100EPT21L. Its D input has a pull-down and its complementary input has a divider. Keep 100EPT21D for [MC100EPT21](https://www.onsemi.com/download/data-sheet/pdf/mc100ept21-d.pdf#page=2), with dividers on both inputs. Standard drawings show the bias networks. VBB on 4 is a reference output on the 21 and 25 receivers.
- Use 100EPT23D_a for [SY100EPT23LZG](https://ww1.microchip.com/downloads/aemDocuments/documents/OTH/ProductDocuments/DataSheets/sy100ept23l.pdf). Its data sheet specifies LVPECL to LVTTL. Check the exact part before using another interface standard.
- ELT24 and ELT25 need a separate negative VEE on 1. Keep no-connect terminals open.

## CERN ECL gates and clock drivers

- In 100EL05, 100EP05 and 100EP08 the brackets group the true and complementary inputs. 100EP01 and 10EL01 have four independent OR inputs. These two symbols retain CERN's hidden VCC (8) and VEE (5). Check the corresponding supply nets when placing them.
- [100EL14](https://www.onsemi.com/download/data-sheet/pdf/mc100lvel14-d.pdf#page=2) selects CLK or SCLK. [100EP14](https://www.onsemi.com/download/data-sheet/pdf/mc100lvep14-d.pdf#page=2) selects CLK0 or CLK1. SEL high chooses the second source. The register samples active-low enable on the falling edge of the selected clock. Disabled outputs hold Q low and its complement high.
- The bar above the diamond marks an open-emitter output. This also applies to the ECL outputs of 100ELT20, 100ELT22, 100ELT24, 100LVELT22 and 10EPT20D. Check termination for the specific driver. The [10EP89 coax driver](https://www.onsemi.com/download/data-sheet/pdf/mc10ep89-d.pdf) specifies a 50 Ω DC test load to VCC minus 3 V.
- For 100EL90 and 100EL91, connect every supply and ground pin, including all three VCC pins. The two VBB terminals are reference outputs. 100EL90 translates ECL to LVPECL. 100EL91 accepts PECL or LVPECL and drives negative ECL.

## CERN ECL and CML flip-flops

Use the positive clock terminal for the rising edge. A differential clock pair shares one edge indicator. On the IEC view, C1 clocks the 1D data input. S and R act asynchronously. In 100LVEL30, pad 1 sets all three sections and each section has a separate reset.

- When migrating [100EP29D](https://www.onsemi.com/download/data-sheet/pdf/mc10ep29-d.pdf#page=2) or [100LVEL29](https://www.onsemi.com/download/data-sheet/pdf/mc100lvel29-d.pdf#page=2), place unit A and check any previous VBB net. VBB (pad 3 or 5 respectively) is now a visible reference output on A. Do not tie separate reference outputs together. The original hidden supply pins remain implicit.
- On [NB7V52M](https://www.onsemi.com/download/data-sheet/pdf/nb7v52m-d.pdf#page=2), connect the exposed pad to VEE. Its CML outputs have internal termination. On [NBSG53AMN](https://www.mouser.com/datasheet/2/308/NBSG53A-D-86305.pdf#page=2), the exposed pad needs a thermal connection and may connect to VEE. VT pins are termination connections. Use the data sheet for the required bias network.
- NBSG53AMN selects the D flip-flop with SEL high and the divide-by-two path with SEL low. Reset affects both paths. OLS sets the output swing.

## CERN ECL timing, selection and translation

- The [Micrel EP56](https://ww1.microchip.com/downloads/aemDocuments/documents/OTH/ProductDocuments/DataSheets/sy100ep56v.pdf) and [onsemi EP56](https://www.onsemi.com/download/data-sheet/pdf/mc10ep56-d.pdf#page=2) use different pad numbers. COMSEL high selects input A on both channels. Otherwise, each SEL chooses A when high and B when low. VBB0 and VBB1 are bias outputs. Check these nets when updating old designs.
- [EP140](https://www.onsemi.com/download/data-sheet/pdf/mc100ep140-d.pdf#page=2) compares rising edges on R and FB. The U and D outputs each have a complementary partner.
- For [EP195](https://www.onsemi.com/download/data-sheet/pdf/mc100ep195-d.pdf#page=3) and [EP195B](https://www.onsemi.com/download/data-sheet/pdf/mc100ep195b-d.pdf#page=3), LEN low loads D0 through D10. D0 through D9 select the delay. D10 controls the cascade outputs on pads 14 and 15. SETMIN takes priority over SETMAX. EN high holds Q low. Leave pin 17 open. Check the exposed pad connection for the exact QFN package before routing.
- [EPT622](https://www.onsemi.com/download/data-sheet/pdf/mc100ept622-d.pdf#page=2) drives ten single-ended LVPECL outputs. Either enable high passes the data. Both low force all ten outputs low. [H124](https://www.hep.ucl.ac.uk/~mp/ELECTRONICS/Motorola_MC10H124.pdf) gates four complementary output pairs with a common active-high strobe.

## CERN PLLs, bus interfaces and drivers

- Pin 13 is a three-state phase comparator output on both the [74HC4046A](https://assets.nexperia.com/documents/data-sheet/74HC_HCT4046A.pdf#page=7) and [CD74HC7046A](https://www.ti.com/lit/ds/symlink/cd74hc7046a.pdf#page=3). Pins 1 and 15 differ. The former provides phase pulses and PC3. The latter provides lock detection and its timing capacitor connection. The split 747046_a keeps its comparator, oscillator and supply units.
- [MC14490](https://www.onsemi.com/download/data-sheet/pdf/mc14490-d.pdf) requires four stable clock periods. **Check the footprint before layout.** The CERN MC14490DWG stock row assigns 20 lands to a 16-lead part. Use the verified 16-lead wide SOIC assignment and recheck all nets on existing boards. [MC14504B](https://www.onsemi.com/download/data-sheet/pdf/mc14504b-d.pdf) accepts CMOS with MODE low or TTL with MODE high.
- [ACT1071](https://www.ti.com/lit/ds/symlink/sn74act1071.pdf) and [ACT1073](https://www.ti.com/lit/ds/symlink/sn74act1073.pdf) hold each bus line independently. ACT1073 has 20 leads for 16 channels. The [VME transceiver](https://www.ti.com/lit/ds/symlink/sn74vmeh22501.pdf#page=4) can drive B and monitor it on Y simultaneously. The byte path is transparent with LE high and captures on the selected rising clock edge with LE low.
- [SN75437A](https://www.ti.com/lit/ds/symlink/sn75437a.pdf#page=2) has two clamp groups. [UCC27531DBV](https://www.ti.com/lit/ds/symlink/ucc27531.pdf#page=21) sources on OUTH and sinks on OUTL. Disabling it leaves the sink active.

## CERN Logic serial EEPROMs

The 24-series alternatives use CFA for the nonvolatile storage medium. The capacity is in eight-bit words. CS groups only the physical address straps. SDA is bidirectional with an open-drain output, and SCL uses the native clock pin style.

- [24AA014](https://ww1.microchip.com/downloads/en/DeviceDoc/21809G.pdf#page=4) pin 7 is active-high WP. On [24LC024H](https://ww1.microchip.com/downloads/en/DeviceDoc/22102A.pdf), WP protects only addresses 80h through FFh.
- The [EUI-48 variants](https://ww1.microchip.com/downloads/en/DeviceDoc/24AA02E48-24AA025E48-24AA02E64-24AA025E64-Data-Sheet-20002124H.pdf#page=6) reserve the upper half of the 256-byte array. Their five- and six-lead packages have different pin 5 functions. The [24FC02](https://ww1.microchip.com/downloads/en/DeviceDoc/24AA02-24LC02B-24FC02-Data-Sheet-20001709L.pdf#page=6) permits strapping unused leads 1–3 to either rail.
- The [24AA32A](https://ww1.microchip.com/downloads/aemDocuments/documents/MPD/ProductDocuments/DataSheets/21713M.pdf#page=5) and [64-Kbit](https://ww1.microchip.com/downloads/en/DeviceDoc/24AA64-24FC64-24LC64-64-Kbit-I2C-Serial-EEPROM-20001189U.pdf#page=7) DFN exposed pads can float or connect to VSS. CERN numbers the pad 9. The 24AA32A permits 1.7 V operation. The [24FC512](https://ww1.microchip.com/downloads/aemDocuments/documents/MPD/ProductDocuments/DataSheets/24AA512-24LC512-24FC512-512-Kbit-I2C-Serial-EEPROM-DS20001754.pdf) stores 64K × 8 bits.

## CERN serial SRAM and SPI and Microwire EEPROMs

- [23LCV1024](https://ww1.microchip.com/downloads/aemDocuments/documents/OTH/ProductDocuments/DataSheets/25156A.pdf#page=12) stores 128K × 8 and supports SPI and SDI. [23LCV04M](https://www.mouser.com/datasheet/2/268/23AA04M_23LCV04M_4_Mbit_SPI_SDI_SQI_143_Mhz_Serial-3434931.pdf#page=7) stores 512K × 8 and adds SQI. Both start in SPI mode. Select SIO0 on SI and SIO1 on SO for dual I/O. For quad I/O also select SIO3 on HOLD. SIO2 has a dedicated pin. VBAT is a backup supply input.
- [25AA02E48 and 25AA02E64](https://ww1.microchip.com/downloads/en/DeviceDoc/20002123F.pdf#page=15) have permanent identifiers. The six-lead option omits WP and HOLD. On [25AA160D](https://ww1.microchip.com/downloads/en/DeviceDoc/25AA160CD-25LC160CD-16-Kbit-SPI-Bus-Serial-EEPROM-20002150C.pdf#page=6), WP governs writes to the nonvolatile status bits when WPEN is set. The optional exposed pad is now visible as terminal 9. Review any existing wiring near this new terminal.
- Microwire uses active-high CS. The B devices use 16-bit words. [93LC56C](https://ww1.microchip.com/downloads/aemDocuments/documents/MPD/ProductDocuments/DataSheets/93AA56X-93LC56X-93C56X-2-Kbit-Microwire-Compatible-Serial-EEPROM-Data-Sheet.pdf#page=14) selects 256 × 8 with ORG low or 128 × 16 with ORG high. Tie ORG to a defined logic level. Both TDFN devices using the CERN C04-129 footprint permit the centre pad to float or connect to VSS.

## CERN AT24 and CAT24 serial memories

- [AT24C01B](https://ww1.microchip.com/downloads/en/DeviceDoc/doc5156.pdf) holds 128 bytes and is marked for replacement by AT24C01C. The [AT24C16C](https://ww1.microchip.com/downloads/en/DeviceDoc/AT24C16C-data-sheet-20006051A.pdf) holds 2048 bytes. Its five-lead package has no address straps. The [CAT24C08](https://www.onsemi.com/download/data-sheet/pdf/cat24c01-d.pdf#page=2) TSSOP has one address strap on lead 3. Leave pins 1 and 2 open.
- [AT24CS32](https://ww1.microchip.com/downloads/aemDocuments/documents/MPD/ProductDocuments/DataSheets/AT24CS32-32Kbit-I2C-Serial-EEPROM-Unique-Serial-Number-DS20006341.pdf) and [AT24MAC402/602](https://ww1.microchip.com/downloads/aemDocuments/documents/MPD/ProductDocuments/DataSheets/I2C-Compatible-%28Two-Wire%29-Serial-EEPROM-with-a-Factory-Programmed-EUI-48-or-EUI-64-Address-Plus-a-Unique-Factory-Programmed-128-Bit-Serial-Number-2-Kbit-%28256x8%29-20006430A.pdf#page=15) have a separate 128-bit serial number. The MAC devices also carry EUI-48 and EUI-64 addresses respectively. These fields are outside the writable array.

## CERN ST serial EEPROMs

- On the [M24128-DF](https://www.st.com/resource/en/datasheet/m24128-df.pdf#page=38), MN specifies SO8 with 1.27 mm pitch. Its lockable 64-byte ID page is separate from the 16K × 8 array. The [M24256-BR](https://www.st.com/resource/en/datasheet/m24256-br.pdf) has 32K × 8 and no ID page. Both use E0 through E2 for selection. A high WC inhibits writes.
- On the DFN8 versions of the [M24C02-R](https://www.st.com/resource/en/datasheet/m24c02-r.pdf#page=32) and [M24M01E-F](https://www.st.com/resource/en/datasheet/m24m01e-f.pdf#page=41), connect pad 9 to VSS or leave it floating. M24M01E-F uses a configurable device address (CDA). Pins 1 through 3 are unconnected. Its lockable ID page holds 256 bytes.
- [M93C46 and M93C66](https://www.st.com/resource/en/datasheet/m93c46-w.pdf) use active-high S. ORG low selects bytes and ORG high selects 16-bit words. Pin 7 (DU) may float or connect to a supply rail. The [older M93C46-MN6P](https://storage.ua.prom.st/1536262_93c46wp.pdf#page=33) requires 4.5 to 5.5 V. The W versions allow 2.5 to 5.5 V.
- The [M95080-W](https://www.st.com/resource/en/datasheet/m95080-w.pdf#page=3) uses active-low S, W and HOLD. On both SPI and Microwire parts, Q goes high impedance when deselected.

## CERN M25 serial flash

- [M25P05-A](https://media.digikey.com/pdf/Data%20Sheets/Micron%20Technology%20Inc%20PDFs/M25P05-A.pdf#page=7) and [M25P80](https://media.digikey.com/pdf/Data%20Sheets/ST%20Microelectronics%20PDFS/M25P80.pdf#page=7) use separate D and Q leads. Q is a three-state output. The [M25PX80](https://media.digikey.com/pdf/Data%20Sheets/Micron%20Technology%20Inc%20PDFs/M25PX80.pdf#page=7) can use both DQ0 and DQ1 in either direction and has a separate 64-byte OTP area. Both CERN layouts describe the same device.
- On the SO16 [M25P32](https://media.digikey.com/pdf/Data%20Sheets/Micron%20Technology%20Inc%20PDFs/M25P32_RevQ_11-21-2014.pdf#page=7) and [M25P128](https://media.digikey.com/pdf/Data%20Sheets/Micron%20Technology%20Inc%20PDFs/M25P128.pdf#page=7), keep DU leads 3 through 6 and 11 through 14 open. The M25P128 VDFPN8 exposed pad is internally pulled to VSS. Only VSS may connect to it. On shared W/VPP leads the overbar applies to W alone.
- The [M25P128 ordering table](https://media.digikey.com/pdf/Data%20Sheets/Micron%20Technology%20Inc%20PDFs/M25P128.pdf#page=45) distinguishes the original multilevel device from the B suffix single-level device. Both VME orders share the same 16M × 8 drawing.

## CERN serial F-RAM

- Pin 7 depends on the exact order. The [CY15B104Q](https://www.infineon.com/assets/row/public/documents/10/49/infineon-cy15b104q-4-mbit-512-k-8-serial-spi-f-ram-datasheet-en.pdf#page=3) has HOLD. The [CY15B104QN](https://www.infineon.com/assets/row/public/documents/10/49/infineon-cy15b104qn-cy15v104qn-4-mb-excelon-lp-ferroelectric-ram-f-ram-serial-spi-512k-8-industrial-datasheet-en.pdf#page=5) allows pin 7 to float or connect to VDD. On the industrial [FM25V20A-DG](https://www.infineon.com/assets/row/public/documents/10/49/infineon-fm25v20a-2-mbit-256k-8-serial-spi-f-ram-serial-spi-256k-8-40-mhz-industrial-datasheet-en.pdf#page=5), tie pin 7 to VDD. Infineon changed HOLD to DNU in revision H. The passive DNU type cannot enforce this connection during electrical rules checking.
- The [FM25L04B-DG](https://www.infineon.com/assets/row/public/documents/10/49/infineon-fm25l04b-4-kbit-512-8-serial-spi-f-ram-datasheet-en.pdf#page=4) and FM25V20A-DG exposed pads must remain unsoldered. Check both stencil and mask openings before applying CERN footprints. On CY15B104Q-LHXI leave pad 9 electrically floating.
- [FM24CL04B](https://www.infineon.com/assets/row/public/documents/10/49/infineon-fm24cl04b-4-kbit-512-8-serial-i2c-f-ram-datasheet-en.pdf#page=3) uses A2 and A1. Pin 1 is NC. [FM24W256](https://www.infineon.com/assets/row/public/documents/10/49/infineon-fm24w256-256-kbit-32k-x-8-serial-i2c-f-ram-datasheet-en.pdf#page=4) also uses A0. Both use a high level on WP to inhibit writes.

## CERN parallel memory

The IEC view gives the array organization and inclusive address range. The 16-bit parts label the upper and lower byte enables with the bits they select. A double arrow and three-state indicator identify each bidirectional data pin.

- [AS6C1008](https://docs.rs-online.com/6fa1/0900766b8139de13.pdf#page=3) needs active-low CE and active-high CE2. A10 on pad 23 is an input. [AS6C2016](https://docs.rs-online.com/5d9e/A700000008209231.pdf#page=3) uses independent byte enables. Both 55 ns orders operate from 2.7 to 5.5 V.
- [FM18W08](https://docs.rs-online.com/6705/A700000010188493.pdf) stores 32K × 8 in ferroelectric memory. Both [FM21L16](https://docs.rs-online.com/b44d/0900766b80f08ef7.pdf#page=3) and [FM22L16](https://static.chipdip.ru/lib/454/DOC011454839.pdf#page=3) have active-low sleep on lead 28. FM21L16 leaves pin 23 unused. FM22L16 uses that lead for A12 and shifts A13 through A17. Cypress 001-86191 Rev. *C marks FM21L16 as unsuitable for new designs.
- Everspin [MR256A08B](https://www.everspin.com/sites/default/files/MR256A08B_Datasheet.pdf#page=5), [MR2A16A](https://www.everspin.com/sites/default/files/MR2A16A_Datasheet.pdf#page=5) and [MR4A16B](https://www.everspin.com/sites/default/files/MR4A16B_Datasheet.pdf#page=3) use the YS (TSOP II) assignments. Leave both NC and DC open. The labels preserve Everspin's distinction between unused and explicitly prohibited connections.

## CERN quad SPI flash

The IEC alternatives show the byte organization and supported SPI bus widths. For single-bit SPI use the default input and three-state output. Select IO0 and IO1 for dual I/O and IO0 through IO3 for quad I/O, named SIO on Macronix parts. Pin choices describe the wiring. Configure the matching mode on the device separately.

- On the ISSI [IS25LP256D-JMLE](https://www.zlgmcu.com/data/upload/file/Utilitymcu/25LP-WP256D.pdf#page=8), pin 3 is unused. On the [IS25LP256E-RMLE](https://www.zlgmcu.com/data/upload/file/powernfc/25LP-WP256E.pdf#page=9), pin 3 is dedicated reset and pin 1 defaults to HOLD. Using pin 1 for reset requires disabling pin 3 via [one-time programmable bit 0](https://www.zlgmcu.com/data/upload/file/powernfc/25LP-WP256E.pdf#page=27), then selecting P7 with quad disabled. Select NC on pin 3 for this configuration.
- On Winbond [W25Q128FV](https://files.waveshare.com/upload/4/46/W25Q128fv.pdf#page=20) IG parts, HOLD and RESET share pin 7 with IO3. [W25Q128JVPIQ](https://s3.amazonaws.com/snapeda/datasheet/W25Q128JVSIQ_Winbond_Electronics.pdf#page=75) and [W25Q64JVSFIQ](https://media.digikey.com/pdf/Data%20Sheets/Winbond%20PDFs/W25Q64JV_RevK_3-10-21.pdf#page=75) fix quad enable high. IO2 and IO3 stay data pins. The latter still has a separate [reset on lead 3](https://media.digikey.com/pdf/Data%20Sheets/Winbond%20PDFs/W25Q64JV_RevK_3-10-21.pdf#page=7).
- On these six WSON variants, CERN numbers the central exposed land 9. Leave it floating or connect it only to device ground. Separate ground leads still require a connection.

## CERN Micron N25Q flash

All seven N25Q orders use the HOLD option. Select DQ2 and DQ3 on the W and HOLD contacts for quad I/O. Select VPP on W only for the enhanced program supply. The two SO16 symbols leave leads 3 through 6 and 11 through 14 unused, including [pin 3 on N25Q256A13ESF40](https://www.part-elec.com/datasheet/micron/N25Q256A13ESF40F.pdf#page=8).

The F8 exposed pad is internally pulled to VSS. Only VSS may connect to pad 9. The [32 Mbit A11](https://media.digikey.com/pdf/Data%20Sheets/Micron%20Technology%20Inc%20PDFs/N25Q032A.pdf#page=79) and [128 Mbit A13](https://media.digikey.com/pdf/Data%20Sheets/Micron%20Technology%20Inc%20PDFs/N25Q128A.pdf#page=79) parts share the 8 × 6 mm outline but require different supplies. Use 1.7 to 2.0 V for A11 and 2.7 to 3.6 V for A13.

## CERN Micron MT25Q flash

**Check existing boards before replacing MT25QxxxxxBx8E12 [alt].** The old alternate used SO16 numbers that could not match the BGA footprint. The new [24-ball map](https://mm.digikey.com/Volume0/opasdata/d220001/medias/docus/6592/PdfFile_112620.pdf#page=11) keeps the nine signal and power endpoints in place. Verify each net by function after updating. A1 is vacant. A2 has no internal connection. Micron recommends leaving the fourteen RFU balls open. Leave all SO16 DNU leads open.

Select DQ2 and DQ3 on W and HOLD for quad transfers. Drive HOLD high or pull it up during single and dual I/O. Option 8 has a separate reset. The [W9](https://media.digikey.com/pdf/Data%20Sheets/Micron%20Technology%20Inc%20PDFs/MT25QL01GBBB.pdf#page=13) orders use option 1 with HOLD only. Their centre pad 9 may float or connect to VSS. Choose the supply by [order code](https://media.digikey.com/pdf/Data%20Sheets/Micron%20Technology%20Inc%20PDFs/MT25QL128ABA_RevK_Apr2019.pdf#page=2). L uses 2.7 to 3.6 V and U uses 1.7 to 2.0 V. BA and BB distinguish die revisions.

## CERN S25 serial flash

Check nets before updating older schematics. All 195 existing wire endpoints stay in place, but the symbols now expose 27 previously absent contacts. The FL064L alternate uses selectable RESET on pin 7, matching its [pin diagram](https://datasheet.octopart.com/S25FL064LABMFM010-Infineon-datasheet-82944264.pdf#page=6). FL116K has HOLD. FL127S can select HOLD or RESET. Use the native SI and SO choices for single SPI. In quad operation select IO2 and IO3 on the two control pins. Changing the drawing does not configure the device registers.

- On [FL-S SO16](https://s3.amazonaws.com/snapeda/datasheet/S25FL128SAGBHI200_Cypress_Semiconductor.pdf#page=141), model 00 reserves both 3 and 14. Do not feed pin 14 on this model. R0 and R1 use RESET and VIO. The [older grade N BGA](https://pdf.voron.ua/files/pdf/ms-prod/cypress___spansion/001-98283_S25FL128S_S25FL256S_128_MBIT_16_MBYTE_25-775474.pdf#page=141) uses the A0 ball map with both RESET and VIO. C1 reserves E4. Leave RFU unused. DNU can float or connect to VSS only. Do not route signals through it.
- WSON EP is footprint pad 9. On FL-L, solder it to a floating land or VSS per [Infineon guidance](https://community.infineon.com/t5/Knowledge-Base-Articles/Exposed-Pad-Connection-in-WSON-Package-of-Cypress-Flash-Devices/ta-p/248461). For [FS512S, note 40](https://img.eecart.com/dev/null/S25FS512SAGNFV010-Cypress%20Semiconductor.pdf#page=39), leave it electrically isolated unless the potential difference to pin 4 is exactly zero. The two 6 × 8 mm packages use different exposed pad sizes.

## CERN AT25, AT26 and AT45 serial memories

[AT25DF321-S3U](https://media.digikey.com/pdf/Data%20Sheets/Atmel%20PDFs/AT25DF321.pdf#page=4) is the original SO16 part. Leave pins 3 through 6 and 11 through 14 open. The [321A in UBGA9](https://s3.amazonaws.com/snapeda/datasheet/AT25DF321A-SH-B_Adesto_Technologies.pdf#page=4) has a different pinout. Use SIO and SOI there for dual operation.

[AT25DF041B-SSHN](https://www.renesas.com/en/document/dst/at25df041b-datasheet?language=en#page=57) runs from 1.65 to 3.6 V. The stocked 041A without the F suffix requires 2.7 V minimum. Select IO0 and IO1 on 041B for dual read and program. On [AT25DN512C](https://www.renesas.com/en/document/dst/at25dn512c-datasheet?r=1608516#page=6) dual mode is read only and IO1 remains a three-state output.

[AT45DB642D-CNU](https://mm.digikey.com/Volume0/opasdata/d220001/medias/docus/4844/DS_1265_AT45DB642D.pdf#page=4) exposes only the serial interface. Its eight CASON contacts include RESET on 3. The standard part ships with 1056-byte pages. [Conversion to 1024-byte pages is permanent](https://mm.digikey.com/Volume0/opasdata/d220001/medias/docus/4844/DS_1265_AT45DB642D.pdf#page=24).

## CERN serial configuration memories

Use the base EPCQ or EPCQ-A key for Active Serial ×1 and the matching _a key for Active Serial ×4. The key selects the wiring. Switching between standard and IEC drawings retains that wiring. In ×1 mode, tie leads 1 and 9 to VCC. In ×4 mode these carry DATA3 and DATA2, and all four data pins work in both directions. Check both nets before changing modes.

On [EPCQ-A](https://media.pneda.com/datasheetfiles/epcq128asi16n.pdf#page=8) pin 3 is an active-low reset with a pull-up. Leave unused reset open or tie it to VCC. Leave all NC leads open. On the [earlier EPCQ](https://datasheet.octopart.com/EPCQ64SI16N-Altera-datasheet-76197368.pdf#page=39) and [EPCS SO16](https://media.digikey.com/PDF/Data%20Sheets/Altera%20PDFs/EPCS1%2C%204%2C%2016%2C%2064.pdf#page=33), pin 3 is NC. Unused NC leads may float or connect to VCC or GND. On EPCS SO8, pin 3 is VCC. EPCS supports only the serial wiring.

## CERN Xilinx configuration PROMs

The seven XC18V and XCF entries in this batch are obsolete. Xilinx ended deliveries for [XCF08PVO48C](https://docs.amd.com/api/khub/documents/K6wO_6F6jNlZXwFNimYMvg/content#page=2) in 2011. The [later discontinuation notice](https://docs.amd.com/api/khub/documents/~DZSxJBcnBPUYm~wCRl7kg/content#page=5) covers the other six orders. Check the package when servicing a board. VO20 is TSSOP, while VO48 and VOG48 are TSOP.

- Use the device's JTAG IDCODE and [DS026 table 5](https://docs.amd.com/api/khub/documents/6MAHUFe3JhpT1bdCspA7mQ/content#page=7) to distinguish XC18V revisions. PCG20 pin 20 and VQG44 pin 38 default to VCCINT. Select NC for the respective 05034093h and 05036093h variants per [table 1, note 3](https://docs.amd.com/api/khub/documents/6MAHUFe3JhpT1bdCspA7mQ/content#page=3). Table 5 allows a variable revision nibble. Confirm the revision before changing the supply connection.
- PCG20 pin 7 defaults to D4. Select CF only for the programmed serial option. OE/RESET is fixed open-drain I/O. CF is an open-drain output on XC18V and XCF04S and open-drain I/O on XCFxxP. KiCad uses bidirectional for pins with both input and open-drain output functions.
- [DS123](https://docs.amd.com/api/khub/documents/HQb82B8SnhXQKyaXRf2qMQ/content#page=27) specifies a 4.7 kΩ pull-up to VCCO on XCFxxP CLKOUT when used. Leave all DNC leads open. Verify the separate core, I/O and JTAG supplies before replacement.

## CERN stacked and SQI flash

Before updating existing schematics, check the following connections and regenerate the PCB netlist.

- [S70FL01GSAGM](https://www.infineon.com/assets/row/public/documents/10/49/infineon-s70fl01gs-1-gbit-128-mbyte-3-0v-spi-flash-datasheet-datasheet-en.pdf#page=5) uses pin 6 for CS2 and pin 2 for VCC. Older symbols assigned both to 2. Verify that the second die select reaches pad 6 and is isolated from VCC. Leave pin 14 reserved. DNU leads may float or connect to VSS. Pin 13 is internally unconnected. Any signal routed through it must stay at or below VCC.
- [SST26VF016BEUI-104I/SN](https://ww1.microchip.com/downloads/aemDocuments/documents/MPD/ProductDocuments/DataSheets/SST26VF016BEUI-Data-Sheet-DS20006153.pdf#page=50) uses the eight-pad SOIC127P600X175-8N footprint. Remove stale pad 9 wiring and replace the old tabbed footprint. Check the paste layer. The [SST26VF064B SM](https://ww1.microchip.com/downloads/aemDocuments/documents/OTH/ProductDocuments/DataSheets/SST26VF064B-SST26VF064BA-2.5V-3.0V-64-Mbit-Serial-Quad-IO-Flash-Memory-Data-Sheet-DS20005119J.pdf#page=57) orders use the wider SOIJ footprint.
- SPI is the default. Select data lines 0 and 1 together for dual I/O and all four for quad. On the SST26 parts, hold the HOLD input high when unused.

## CERN parallel byte memories

Both body styles preserve the original wire positions. The IEC drawing follows DIN EN 60617-12 example 12-51-05 with the data cells on the right. The address bracket gives the word range. G3 selects the memory, G2 is active during a write and overbarred 2 enables reading. P4C1024L requires both CE1 low and CE2 high. Leave its NC lead open.

- [TC554001AF](https://radio-hobby.org/uploads/datasheet/9/tc55/tc554001af-10.pdf#page=2) pin 1 is address input A18. Pin 29 is shown as active-low WE, corresponding to the supplier's R/W signal. A high level selects read. This bus starts at I/O1.
- [MB85R256H](https://fs.gongkong.com/files/technicalData/201204/2012041914333500012.pdf#page=4) writes require OE high. G4 denotes asserted OE. Allow at least 80 ns of precharge between accesses and observe the address latch timing. Matching lead positions alone do not make a drop-in SRAM replacement.
- [71124S15YGI](https://www.renesas.com/en/products/71124/part-details/71124s15ygi) is obsolete. Connect both centre power and ground pairs.
- For IS62C256AL-45UL and IS62LV256AL-45ULI, check board clearance against the 330-mil [SOP drawing](https://resources.ampheo.com/static/datasheets/issi-integrated-silicon-solution-inc/is62lv256al-45tli.pdf#page=13). The maximum body length is 18.62 mm and maximum height is 3.05 mm. The shared CERN footprint's 18.50 mm courtyard does not cover that length.

## CERN serial MRAM and SRAM

The standard and IEC drawings use the single-bit SPI pin functions initially.
Choose alternate functions to match the actual bus. Check net names and
regenerate the netlist when upgrading a schematic.

- [EM004LXQBB and EM004LXQBDH](https://www.everspin.com/sites/default/files/EMxxLXB%20Datasheet%20v1.6_0.pdf#page=8) and [EM008LXQADG](https://www.everspin.com/sites/default/files/EMxxLX%20Datasheet%20v3.2.pdf#page=9) use SI and SO for IO0 and IO1 in single SPI. Select IO0 and IO1 for dual transfers. For quad, also use IO2 and IO3. BGA D4 is always IO3 and A4 remains RESET. Leave RFU open. Drive WP and follow the reset timing on DFN pin 7. Both DFNs expose land 9. Confirm its connection with Everspin before layout. The [S1 discontinuation](https://www.everspin.com/system/files/2026-10/PCN%20-3534%20Everspin_EOL_EMxxxLX_S1.pdf) applies to the three catalogue orders, not every version of these symbols.
- [IS62WVS5128FxLL-xxNL](https://resources.ampheo.com/static/datasheets/issi-integrated-silicon-solution-inc/is62wvs5128fbll-20nli-tr.pdf#page=4) uses SIO0 and SIO1 for SDI and all four lanes for SQI. Leave pin 3 unused except in SQI. End the transfer and address the other die explicitly at the 256 KiB boundary.
- [MR10Q010](https://www.everspin.com/sites/default/files/MR10Q010_Datasheet.pdf#page=10) uses separate VDD and VDDQ rails. For quad operation select IO0 through IO3, including pin 1 in place of HOLD.
- [MR25H40CDF](https://www.everspin.com/sites/default/files/EST00459_MR2xH40_Datasheet_Rev12.6_08092020.pdf#page=27) supports single SPI. Its exposed land 9 may connect to VSS or remain open. Check existing PCB copper on all newly exposed lands.

## CERN CY621xx SRAM

When updating existing schematics, check for renamed nets and regenerate the PCB netlist.
Pin numbers and wire positions are unchanged. The IEC drawing adds 5.08 mm above the body.

- [CY62187G30-55BA](https://www.infineon.cn/assets/row/public/documents/10/49/infineon-cy62187g30-mobl-64-mbit-4m-words--16-bit-static-ram-with-error-correcting-code-ecc-datasheet-en.pdf#page=5) uses **C6 for IO2**. A previous TIARA copy marked this data bit NC. Remove any no-connect flag there and check the IO2 connection. Figure 1 accounts for all 48 balls and shows no separate ERR pin.
- On the 48-lead TSOP I parts, tie BYTE high for 16-bit words. For 8-bit bytes tie BYTE low, select A20 on pin 45 and select NU on IO8 through IO14. These upper data pins are unused in byte mode.
- Both [automotive](https://www.infineon.cn/assets/row/public/documents/10/49/infineon-cy62167ev30-mobl-16-mbit-1m-x-16-2m-x-8-static-ram-datasheet-en.pdf#page=4) and [industrial](https://www.infineon.cn/assets/row/public/documents/10/49/infineon-cy62167ev30-industrial-mobl-16-mbit-1m-x-16-2m-x-8-static-ram-datasheet-en.pdf#page=6) CY62167EV30 grades require valid CMOS levels on BHE and BLE for the specified standby and retention currents, even in byte mode.
- The [CY62167GE30 TSOP I](https://www.infineon.cn/assets/row/public/documents/10/49/infineon-cy62167g30-cy62167ge30-16-mbit-1m-words-x-16-bit-2m-words-x-8-bit-static-ram-with-error-correcting-code-ecc-datasheet-en.pdf#page=6) permits leaving BHE and BLE open in byte mode. Select NU on these pins if unused. The [BVXI ball grid](https://www.infineon.cn/assets/row/public/documents/10/49/infineon-cy62167g30-cy62167ge30-16-mbit-1m-words-x-16-bit-2m-words-x-8-bit-static-ram-with-error-correcting-code-ecc-datasheet-en.pdf#page=5) supports 16-bit words only. It uses two chip enables and has ERR on E3.
- On CY62147GE and CY62167GE30, ERR is a three-state output. High during a read means a single-bit error was corrected. Leave ERR open if unused.

## CERN fast asynchronous SRAM

The two styles keep the existing wire positions. The standard style uses IC.
TIARA uses CFA for new IEC placements. Check clearance above the symbol for
the 5.08 mm header and review net names derived from pin labels.

- On [AS7C34098A](https://docs.rs-online.com/1004/0900766b80ff6c0a.pdf#page=1), LB selects IO1 through IO8 and UB selects IO9 through IO16. The Cypress 16-bit parts start at IO0.
- On [CYRS1049DV33](https://www.infineon.cn/assets/row/public/documents/10/49/infineon-cyrs1049dv33-4-mbit-512k-x-8-static-ram-with-radstop-technology-datasheet-en.pdf#page=5), check the newly visible lead 19 for stray wires and leave it open. It is DNU, distinct from NC 36. Only IO0 through IO7 are bidirectional. Verify the formed leads against the 36-pad footprint before fabrication.
- [CY7C1061AV33](https://media.digikey.com/pdf/Data%20Sheets/Cypress%20PDFs/CY7C1061AV33.pdf#page=2) and [CY7C1069AV33](https://datasheet.octopart.com/CY7C1069AV33-10ZXI-Cypress-Semiconductor-datasheet-10217198.pdf#page=3) allow DNU 40 to float or tie to VSS. KiCad treats that pin as passive. [CY7C1061DV18](https://mm.digikey.com/Volume0/opasdata/d220001/medias/docus/3941/CY7C1061DV18.pdf#page=3) has NC on 40.
- Infineon lists [CY7C1011DV33-10ZSXIT](https://www.infineon.com/part/CY7C1011DV33-10ZSXIT) as discontinued. [PCN153902](https://www.mouser.com/PCN/Cypress_Semiconductor_PCN153902.pdf#page=2) lists CY7C1061AV33-10ZXI, CY7C1061DV18-15ZSXI and CY7C1069AV33-10ZXC as obsolete. It does not establish the status of CY7C1061AV33-12ZXC.

## CERN Renesas parallel SRAM

The standard and IEC styles retain the existing terminal positions. TIARA
uses CFA for new IEC placements. Allow 5.08 mm above the body for the IEC
heading. Review net labels derived from pin names when updating old designs.

- The [R1LV1616RBG](https://www.renesas.com/en/document/dst/r1lv1616r-series?r=507036#page=3) has a fixed 16-bit bus. Its two byte enables select lanes. Ball B1 is DQ15, E3 can connect to VSS or stay open and H6 is NC.
- On the R1LV1616RSA, R1LV1616RSD, [R1WV6416RSA](https://www.renesas.com/en/document/dst/r1wv6416r-datasheet?r=507201#page=5) and [RMLV0816BGSA](https://www.renesas.com/en/document/dst/rmlv0816bgsa-4s2-datasheet#page=4), drive BYTE high for a 16-bit bus. For an 8-bit bus drive it low, select A-1 on DQ15 and select Z on DQ8 through DQ14. DQ0 through DQ7 carry data in both modes.
- A-1 is the least significant address input on pin 47 of the 52-pin package and pin 45 of the 48-pin packages. Z means a high-impedance terminal. The pins remain physically connected to the chip.
- Drive LB and UB low for byte access. [R1LV1616R](https://www.renesas.com/en/document/dst/r1lv1616r-series?r=507036#page=5) and R1WV6416R require it. This also satisfies the RMLV0816BGSA write condition in [note 11](https://www.renesas.com/en/document/dst/rmlv0816bgsa-4s2-datasheet#page=7), though its byte-mode table allows either logic level.
- The [R1RW0416DSB](https://www.renesas.com/en/document/dst/r1rw0416di-series-datasheet#page=2) uses IO1 through IO16 and a single active-low CS. Check the exact order when reading lifecycle notes. Renesas marks [the D0 order](https://www.renesas.com/en/products/r1rw0416d-i/part-details/r1rw0416dsb-0pi-d0) obsolete.

## CERN ISSI parallel SRAM

The two styles retain terminal positions. Standard drawings use IC and new IEC
placements use CFA. Leave room for the IEC title 5.08 mm above the body.
Check any net names derived from the I/O labels when updating existing circuits.

- On 44-lead word-wide TSOP II parts, pin 28 is NC on [IS61LV25616AL](https://datasheet.lcsc.com/datasheet/pdf/c8bb8bb7ffa5076e98a2b4de1c5a6632.pdf?productCode=C427061#page=2) and A18 on [IS61LV51216](https://www.eng.auburn.edu/~nelson/courses/elec5260_6260/61LV51216%20SRAM.pdf#page=2) and [IS61WV51216BLL](https://datasheet.lcsc.com/datasheet/pdf/e932d706fdc9e10724e4fd49ee89aeb9.pdf?productCode=C2065351#page=3). The 44-pin [IS61LV5128AL](https://media.digikey.com/pdf/Data%20Sheets/ISSI%20PDFs/IS61LV5128AL.pdf#page=2) has an eight-bit bus and no byte selects.
- [IS61WV102416BLL](https://datasheet.lcsc.com/datasheet/pdf/3278ac3b12e1c19d123e7e8205622449.pdf?productCode=C2065453#page=18) uses a 9 × 11 mm mini BGA for the MLI order and a 48-lead TSOP I for TLI. On the TSOP, pin 31 is NC. The larger [IS61WV204816BLL](https://datasheet.lcsc.com/datasheet/pdf/6aefa3b693580c615cbd56ec8df4e888.pdf?productCode=C5741494#page=2) uses it for A20.
- **Check the supply on IS61WV204816BLL-10TLI.** The [industrial operating range](https://datasheet.lcsc.com/datasheet/pdf/6aefa3b693580c615cbd56ec8df4e888.pdf?productCode=C5741494#page=5) and [electrical specifications](https://datasheet.lcsc.com/datasheet/pdf/6aefa3b693580c615cbd56ec8df4e888.pdf?productCode=C5741494#page=8) give 2.4–3.6 V. The 1.8 V option belongs to the ALL variant. The ordering heading on page 16 gives a conflicting lower bound of 2.2 V.

## CERN asynchronous memories

These six parts retain terminal positions. Standard drawings use IC and new
IEC placements use CFA. Allow 5.08 mm above the body for the IEC title. Check
any net names derived from I/O labels when updating existing circuits.

- [BS62LV1600EIP55](https://www.farnell.com/datasheets/4490.pdf#page=2) has an address input on pin 16. CE1 is active low and CE2 active high. The [55 ns grade](https://www.farnell.com/datasheets/4490.pdf#page=4) requires 3.0–5.5 V within the wider 2.4–5.5 V operating range.
- [CAT22C10W](https://www.onsemi.com/download/data-sheet/pdf/cat22c10-d.pdf#page=3) transfers all 64 words between SRAM and EEPROM. RECALL takes precedence over STORE. The 16-pin SOIC uses IO1 through IO4. Confirm the body width against the exact order before PCB use. The [order table](https://www.onsemi.com/download/data-sheet/pdf/cat22c10-d.pdf#page=10) gives no outline dimensions.
- [IS66WVE4M16BLL-70BLI](https://media.digikey.com/pdf/Data%20Sheets/ISSI%20PDFs/IS66WVE4M16BLL.pdf#page=6) uses ZZ for deep power-down, partial-array refresh or configuration. LB controls DQ0–7 and UB controls DQ8–15.
- [K6R4016V1D](https://www.olimex.com/Products/_resources/ds_k6r4016v1d_rev40.pdf#page=4) uses IO1–8 and IO9–16 in all three packages. Pin 28 is NC. The SOJ [outline](https://www.olimex.com/Products/_resources/ds_k6r4016v1d_rev40.pdf#page=11) gives inconsistent nominal lengths in millimetres and inches. Verify that dimension before using the SOJ footprint.

## CERN ISSI ECC SRAM

Both 512K × 16 parts use the [pin diagrams with ERR1 and ERR2](https://datasheet.lcsc.com/datasheet/pdf/26a60e7041dc9ba1dd644c3ebfc67087.pdf#page=2).
On the B2 mini BGA these outputs are E3 and G2. On the T2 TSOP I they are
pins 6 and 19. The plain B package lacks the error outputs.

[ERR1 and ERR2](https://datasheet.lcsc.com/datasheet/pdf/26a60e7041dc9ba1dd644c3ebfc67087.pdf#page=4) are active-high tri-state outputs.
ERR1 reports a corrected single-bit error. ERR2 reports a multi-bit error
and invalid read data, including when both flags are asserted. The outputs
enter high impedance during writes and when output is disabled.

Both [8 ns orders](https://datasheet.lcsc.com/datasheet/pdf/26a60e7041dc9ba1dd644c3ebfc67087.pdf#page=16) operate at 2.4–3.6 V. Standard drawings
retain IC and new IEC placements use CFA. Terminal positions are unchanged.
Allow 5.08 mm above the body for the IEC title and check net names derived
from I/O labels when updating existing circuits.

## CERN 32-bit SDRAM

Each IEC drawing shows the row and column counts **per bank**. The rising
clock edge samples commands, addresses and data. A10 also selects auto-precharge.
DQM0 through DQM3 are active-high inputs that mask successive bytes from
DQ0–7 to DQ24–31. The symbols show byte assignments without modeling latency.

- The [Alliance AS4C16M32MS-7BCN](https://www.alliancememory.com/wp-content/uploads/AS4C32M16MS-7BCN_512M-LOW-POWER-SDRAM_AS4C32M16MS-7BCN__AS4C32M16MS-6BIN-rev1.0-June-2016.pdf#page=2) is a 133 MHz, 16M × 32 device. H7 is A13 only in the [reduced-page configuration](https://www.alliancememory.com/wp-content/uploads/AS4C32M16MS-7BCN_512M-LOW-POWER-SDRAM_AS4C32M16MS-7BCN__AS4C32M16MS-6BIN-rev1.0-June-2016.pdf#page=4). K2 is DNU and may float or connect to VSS or VSSQ. [Alliance ended shipments in 2018](https://www.alliancememory.com/wp-content/uploads/20171130-AllianceMemory_PCN20512M-AS4C16M32MS-32M16MS-LPSDRAM_30November2017_v1.0.pdf#page=2). Its replacement has the MSA suffix. The separate CERN MA entry remains unverified.
- Pin 69 is A12 on the [IS42S32160F](https://datasheet.lcsc.com/datasheet/pdf/69b92f7b55b6d6826cdb34801f64d6a4.pdf#page=3) and NC on the [IS42S32800B](https://media.digikey.com/pdf/Data%20Sheets/ISSI%20PDFs/IS42S32800B.pdf#page=4). Both use 512 columns.
- [Micron MT48LC4M32B2TG-6](https://www.rchips.com/_upload/Product/pdf/MT48LC4M32B2.pdf#page=9) uses 256 columns. Pin 70 is NU and must remain unconnected. Its obsolete status comes from CERN.

Standard drawings retain IC and new IEC placements use CFA. Keep 5.08 mm
free above the body for the IEC title. Terminal positions are unchanged.
Review any net names derived from A10, which now shows both functions.

## CERN parallel NAND flash

The five 63-ball SLC parts in `Logic` share a footprint grid. Check the
voltage, G5 assignment and page geometry before substituting a device.
Only I/O0 through I/O7 carry commands and addresses, even on the ×16 part.
The open-drain ready/busy output at C8 needs a pull-up.

| Order and supplier pin diagram | Supply | Data + spare per page | Blocks | G5 |
| --- | --- | --- | --- | --- |
| [MT29F2G08ABAEAH4-IT:E](https://datasheet.octopart.com/MT29F2G08ABAEAWP-IT%3AE-Micron-datasheet-180657179.pdf#page=10) | 2.7–3.6 V | 2048 + 64 bytes | 2048 | DNU |
| [MT29F4G16ABBDAHC:D](https://datasheet.lcsc.com/datasheet/pdf/b26e34462d967221e61e1c1474041e34.pdf?productCode=C401001#page=12) | 1.7–1.95 V | 1024 + 32 words | 4096 | LOCK |
| [MT29F8G08ABBCAH4-IT:C](https://community.nxp.com/pwmxy87654/attachments/pwmxy87654/imx-processors/117855/1/MT29F8G08ABACAH4.pdf#page=10) | 1.7–1.95 V | 4096 + 224 bytes | 4096 | LOCK |
| [MT29F8G08ADBDAH4-IT:D](https://datasheet.lcsc.com/datasheet/pdf/b26e34462d967221e61e1c1474041e34.pdf?productCode=C401001#page=11) | 1.7–1.95 V | 2048 + 64 bytes | 2 × 4096 | LOCK |
| [S34ML02G100BHI000](https://www.skyhighmemory.com/download/dataSheet/002-00676.pdf#page=6) | 2.7–3.6 V | 2048 + 64 bytes | 2048 | NC |

Micron requires G3 and G8 to stay open on all four parts. Its NC balls
may be driven or left open, so KiCad uses `free` for NC and `no_connect`
for DNU. On the Cypress part, leave G3, G5 and G8 open. Remove any
connection made to the old LOCK label at G5. Update existing instances
with care. Check for wires at the seven newly represented DNU balls and
review connections to G4 (VCC). The existing terminals have not moved.

Standard uses IC. New IEC placements use CFA and need 8.89 mm above the
body for the title. Micron lists the [2 Gbit order at end of life](https://in.micron.com/products/storage/nand-flash/slc-nand/part-catalog)
and the [dual-die 8 Gbit order as obsolete](https://www.micron.com/products/obsolete/obsolete-slc-nand/part-catalog/part-detail/mt29f8g08adbdah4-it-d).

## CERN MB85 ReRAM and FRAM

The serial devices use native clock pins. The parallel memories use
asynchronous controls. Standard drawings retain IC and new IEC placements
use CFA. Allow 8.89 mm above the body for the IEC title. All 115 original
terminal positions are preserved.

- [MB85AS8MTPW-G-KBAERE1](https://www.ramxeed.com/assets/images/products/datasheet/ReRAM/MB85AS8MT-DS2v2-E.pdf#page=2) is the 11-ball Type A WLP. Its SPI data line shares B3 for input and output and goes high impedance in standby. Types B and C have separate lines. The supplier shows the underside without ball IDs. The mapping assumes CERN’s top-view numbering. Confirm orientation before assembly. CERN marks this part as not recommended.
- [MB85R1001ANC-GE1](https://www.ramxeed.com/assets/images/products/datasheet/FeRAM/MB85R1001A-DS6v1-E.pdf#page=2) and [MB85R4001ANC-GE1](https://www.mouser.com/datasheet/2/1113/MB85R4001A_DS501_00005_5v1_E-2515466.pdf#page=2) each require CE1 low and CE2 high for selection. Pin 44 is an input. An NC pin may float or connect to VDD or VSS. **On the 4 Mbit part, connect pins 30–32 to VSS.** They now read DNU/VSS. Those same pins are NC on the 1 Mbit part. Check existing nets before substitution.
- [MB85RC64TAPNF-G-BDE1](https://www.ramxeed.com/assets/images/products/datasheet/FeRAM/i1/MB85RC64TA-DS5v0-E.pdf#page=2) uses A0–A2 to select its I²C device address. Strap them to the intended levels. SDA is bidirectional with an open-drain output and needs a pull-up. A high level on WP protects the entire array.

## CERN Microchip I²C DAC and clock

The CERN Logic entries for the MCP4728 and MCP79410 shared a clock
description. The two parts have different roles. Standard drawings use IC.
The IEC headers need 8.89 mm above the body. All 18 pins retain their
connection points.

- **MCP4728 (TFC)** converts digital codes to four buffered analog voltages. [LDAC on pin 4](https://ww1.microchip.com/downloads/en/DeviceDoc/22187E.pdf#page=21) is an active-low Schmitt input. Check any wire that treated it as a power pin. RDY/BSY goes low during EEPROM programming and needs a pull-up if used. The [factory address options](https://ww1.microchip.com/downloads/en/DeviceDoc/22187E.pdf#page=65) are 0x60 for the default and A0 orders, and 0x61 for A1. These seven-bit addresses are reprogrammable.
- **MCP79410 (BKA)** supplies time and calendar data. [Its protected EEPROM ships blank](https://ww1.microchip.com/downloads/en/DeviceDoc/20002266H.pdf#page=1). Connect VBAT to VSS when backup is unused. MFP needs a pull-up if used. Both devices use open-drain SDA.

The DAC uses MSOP-10. CERN’s shared footprint uses 1.50 mm pads
along the lead axis. [Microchip’s UN drawing](https://ww1.microchip.com/downloads/aemDocuments/documents/package-outline-drawings/c04-00021f.pdf#page=6)
recommends at most 1.40 mm. Check the land pattern before fabrication.
The symbol update leaves PCB footprints unchanged.

### CERN Logic eMMC storage

These five two-unit BGA153 symbols keep the original connection points.
The IEC view uses CFA and needs 8.89 mm above the body. Allow room for
the reference and value above both units. Unit A has the 33 functional
contacts. Unit B keeps each of the 120 remaining balls individually visible.

- Check **C2** on existing boards. VDDI is a capacitor node. Never connect it directly to a supply or ground. [Kingston](https://media.digikey.com/pdf/Data%20Sheets/Kingston%20Technology%20PDFs/EMMC16G-TB29-70H01.pdf#page=9) calls for Creg at the internal regulator output. [ISSI](https://issi.com.cn/WW/pdf/IS21_22ES08G.pdf#page=9) specifies at least 0.1 µF to ground and recommends 1 µF.
- **E9** was marked as a supply on four orders. It is VSF on both Kingston devices, NC on IS21ES04G and IS21ES08G, and RFU on IS21ES08GA. Leave reserved and vendor-specific contacts open. VSS at G5 is a ground on all five.
- K5 is active-low reset. M6 is the clock input. H5 is the device-driven HS400 strobe. The command line switches from open-drain to push-pull. For Kingston, check the [I/O supply limits in the high-speed modes](https://media.digikey.com/pdf/Data%20Sheets/Kingston%20Technology%20PDFs/EMMC16G-TB29-70H01.pdf#page=7).
- [EMMC64G-M525-X01U](https://datasheet.octopart.com/EMMC08G-M325-X01U-Kingston-datasheet-180528621.pdf#page=1) is the obsolete eMMC 5.0 order. EMMC16G-TB29-70H01 uses 5.1. The ISSI 5.0 orders contain [32 Gbit for 4 GB](https://www.zlgmcu.com/data/upload/file/powernfc/IS21-22ES04G.pdf#page=39) or [64 Gbit for 8 GB](https://issi.com.cn/WW/pdf/IS21_22ES08G.pdf#page=39).
- Keep exposed copper and solder away from the [IS21ES08GA test pads](https://issi.com.cn/WW/pdf/21ES08GA.pdf#page=37). Both CERN footprints match the ball positions. Confirm land diameter, mask and stencil separately.

### CERN Logic SkyHigh and Swissbit eMMC

Both packages keep CERN’s two units and all 153 connection points. The
Standard view uses IC. The DIN EN 60617 alternative uses CFA. Allow space
for the 8.89 mm header and the reference and value above it. K5 uses a
native inversion bubble and M6 a native clock marker. Check existing wires
on G5 (VSS), E9 (reserved or vendor-specific) and C2 (VDDI).

- **SkyHigh S40FC004C1B2C00000** is the 4 GB, 9.0 × 7.5 mm B2 package. [SkyHigh, pp. 5–6](https://www.skyhighmemory.com/download/eMMC_4GB_SML_PKG_S40FC004_002_01112.pdf#page=5) identifies E9 as RFU. Leave all RFU balls open. C2 takes a capacitor to ground. VCCQ supports 1.7–1.95 V or 2.7–3.6 V. The [C grade](https://www.skyhighmemory.com/download/eMMC_4GB_SML_PKG_S40FC004_002_01112.pdf#page=31) covers −25 to +85 °C.
- **Swissbit SFEM016GB1EA1TO-I-GE-121-STD** is at end of life. [Swissbit PDN26-0053](https://www.farnell.com/datasheets/4772508.pdf#page=3) names this order. The [EM-20 family sheet](https://www.swissbit.com/data/EM-20/EM-20_fact_sheet.pdf#page=3) lists a different suffix. **Confirm the exact pinout before use.** Both drawings preserve CERN’s ball assignments. E9 is labelled VSF. Leave unused and reserved contacts open pending confirmation of the vendor rules. Verify C2 with Swissbit before wiring it.

These symbols use passive for C2 and no-connect for unused contacts.
Neither footprint was changed.

### CERN Logic EPROM, serial EEPROM and parallel NOR

These four parts keep the original connection points. The Standard view
uses IC and the DIN EN 60617 alternative uses CFA. Leave room for the
8.89 mm header and the reference and value above it. Check existing nets
against the revised electrical types before running ERC.

- **M27C4002-12F1** is a windowed 4 Mbit UV EPROM. [ST’s operating modes](https://datasheet.octopart.com/M27C4002-10F1-STMicroelectronics-datasheet-7276758.pdf#page=12) explain why Q0–Q15 are bidirectional. Programming drives data into them. Pin 1 takes the programming supply. E and G are active low.
- **R1EX24002A** is a 2 Kbit (256 × 8), 1.8–5.5 V EEPROM. [Renesas](https://www.renesas.com/en/document/dst/r1ex24002asas0ir1ex24002atas0i-datasheet-two-wire-serial-interface-2k-eeprom-256-word-x-8-bit?r=504006#page=2) lists two SOP packing options. Both are obsolete. Use a pull-up on the open-drain SDA line. High on WP protects the array.
- **SST39VF6401B-70-4C-EKE** uses a 48-lead TSOP. Leave pins 15 and 47 open. WP# protects the bottom boot block. See [Microchip revision D](https://ww1.microchip.com/downloads/aemDocuments/documents/MPD/ProductDocuments/DataSheets/SST39VF6401B-SST39VF6402B-64-Mbit-x16-Multi-Purpose-Flash-Plus-20005008.pdf#page=4) for the pinout and the withdrawal of the earlier design warning on p. 33.
- **PC28F256P30BFA** is an obsolete 256 Mbit parallel NOR. [Micron](https://media.digikey.com/pdf/Data%20Sheets/Micron%20Technology%20Inc%20PDFs/P30-65nm_Parallel_RevD_Sep2015.pdf#page=18) starts the address bus at A1. B6 may float or be driven at this density. Leave all five RFU balls open. WAIT is a three-state output with programmable polarity.

These changes do not modify any footprints.

### CERN Logic GL-P, GL-S and WS-P parallel NOR flash

Both styles keep the same 344 connection points. The Standard view uses
IC and the DIN EN 60617 alternative uses CFA. Allow space for the 8.89 mm
IEC header and the fields above it. Check existing nets after the ERC type
changes. These drawings do not modify any footprint.

- **S29GL128P10TFI010** is [discontinued](https://www.infineon.com/part/S29GL128P10TFI010). In byte mode (BYTE low), pin 51 becomes the low address bit A−1. Pin 16 combines active-low write protection with high-voltage acceleration. Both shared pins offer separate KiCad functions for the [operating modes](https://media.digikey.com/pdf/Data%20Sheets/Cypress%20PDFs/S29GLyyyP_Dec-16-2015.pdf#page=6).
- **S29GL256S10DHIV10** has [64 balls](https://doc.platan.ru/pdf/datasheets/sypress/S29GL01GS_S29GL512S_S29GL256S_S29GL128S_128_MB_256_MB_512_MB_1_GB_GL-S.pdf#page=102), including two VIO contacts. VCC takes 2.7–3.6 V and VIO takes 1.65 V to VCC. Leave E1 open. Low on WP protects the highest sector.
- **S29GL256S10TFI020** has [56 leads](https://doc.platan.ru/pdf/datasheets/sypress/S29GL01GS_S29GL512S_S29GL256S_S29GL128S_128_MB_256_MB_512_MB_1_GB_GL-S.pdf#page=100). VIO equals VCC. Leave pin 28 open. Low on WP protects the lowest sector. On both GL-S parts, NC locations are available for routing. Keep RFU and DNU locations clear.
- On **all three GL devices**, the open-drain ready/busy output needs a pull-up to indicate ready. The bar on BY applies only to busy.
- **S29WS256P and S29WS512P** use [84 balls](https://www.infinite-electronics.net/datasheet/25-S29WS512P0PBFW000.pdf#page=6). G8 is reserved on the 256 Mbit part and A24 on the 512 Mbit part. Ramp all VCC contacts and VCCQ together. RDY has programmable polarity. It releases the bus when chip enable is high. Leave the corner balls and all reserved contacts open. The 512 Mbit drawing is for the single-enable version ([device ID word 0Eh = 223Dh](https://www.infineon.com/assets/row/public/documents/10/49/infineon-s29ws512p-s29ws256p-s29ws128p-512-256-128-mb-32-16-8-m-x-16-bit-1.8-v-simultaneous-read-write-flash-datasheet-en.pdf#page=30)). Verify the device ID before substituting a part. The dual-enable version has a different address bus.

### CERN Logic synchronous and QDR SRAM

These eight parts keep their CERN connections. Unit A carries the address,
data, timing and control pins. Unit B carries supplies, reference inputs
and unused package positions. The Standard view uses IC. The DIN EN 60617
alternative uses CFA. Leave room for the 8.89 mm header and both fields
above the symbol. Check existing nets against the corrected ERC types.

- **CY7C1460AV25, CY7C1470BV25/BV33 and CY7C1472BV33** use a shared read/write bus. CEN, CE1 and CE3 are active low. CE2 is active high. Only the load half of ADV/LD is active low. The [CY7C1470BV25 revision history](https://datasheet.octopart.com/CY7C1472BV25-200AXC-Cypress-Semiconductor-datasheet-14152386.pdf#page=28) lists the exact commercial order CY7C1470BV25-167BZXC as inactive.
- **CY7C1314KV18, CY7C1512KV18, CY7C1543KV18 and CY7C2663KV18** use separate D inputs and three-state Q outputs. Both phases of a clock pair use rising edges. Bars distinguish complementary signals. CQ and its complement are echo outputs. Check the [ZQ termination requirements](https://datasheet.lcsc.com/datasheet/pdf/dbf2f133ac8958dfb9fa4966423af933.pdf#page=6) for the selected order. Keep spare contacts clear for future densities.
- **CY7C2663KV18-550BZI** requires a **15 × 17 mm** body, per [Cypress 51-85195](https://datasheet.lcsc.com/datasheet/pdf/dbf2f133ac8958dfb9fa4966423af933.pdf#page=28). CERN row 195 references a 13 × 15 mm footprint. Check the PCB footprint, courtyard, 3D model and surrounding clearance before use. The larger CERN footprint has identical pad positions but needs an extra 1 mm on each side. The symbol update cannot migrate an existing board.

### CERN Logic Micron MT40A DDR4 SDRAM

The 13 standard symbols (IC) and IEC alternatives (CFA) share 1,158
connection points. The IEC headers need 8.89 mm of extra space above
the body. Check saved nets and run ERC again after updating a design.

- **MT40A512M8RH** has **VDD on A1**. Check any connection to VDDQ against
  [Micron's 4 Gbit ball map](https://www.mouser.com/datasheet/2/671/4gb_ddr4_dram-1649488.pdf#page=24).
  The [TwinDie MT40A2G8NRE](https://www.micron-electronic.com/pdf-78/mt40a4g4fse-083e-a.pdf#page=4) uses VSSQ on A9 and
  CKE1, CS1 and ODT1 for the second rank. Leave G2, G8 and F2 open on
  the single-rank x8 parts. Leave NF/NC contacts open.
- Each address bracket shows the row bits implemented by that organisation.
  Shared pins offer individual KiCad functions. The clock pair uses native
  clock graphics. The complementary input is CK_c. DM is an input and DBI
  can also drive the bus. The normal ALERT output is open drain and needs
  a pull-up when used. In connectivity test mode ALERT becomes an input.
  See [Micron TN-40-40](https://www.mouser.com/pdfDocs/Micron_DDR4_Design_Guide.pdf#page=30).
- Review the [PM body drawing](https://atta.szlcsc.com/upload/public/pdf/source/20210802/C2064663_E13195151825724263E16CB4BD6FDC49.pdf#page=29) before board
  release. The nominal length is 13.2 mm and the CERN fabrication outline
  uses the 13.3 mm maximum. Check the PCB lands separately, particularly
  when moving between TB and TD. The 7.5 × 13.5 mm LY and 7.5 × 13 mm TD
  also differ in body size. The symbols do not change PCB footprints.

### CERN Logic Micron MT41J and MT41K DDR3 SDRAM

The seven standard symbols (IC) and IEC alternatives (CFA) keep the same
654 connection points. Allow an extra 8.89 mm above the body for the IEC
header. Rerun ERC on existing sheets after the pin-type corrections.

- **MT41K512M16HA-125:E** retains the CERN lookup key. The 8 Gbit
  [Micron HA ordering table](https://media.digikey.com/pdf/Data%20Sheets/Micron%20Technology%20Inc%20PDFs/MT41K_2G4%2C1G8%2C512M16_8Gb_DDR3L.pdf#page=2) lists die revision
  A. The E in the document footer identifies the document revision.
  Confirm the actual order and die revision before procurement or layout.
  The drawing represents the 8 Gbit HA ball map.
- **MT41J128M16JT** has a [1.20 mm maximum height](https://np.ic-components.com/files/92/MT41J128M16HA-125-D.pdf#page=25).
  The CERN footprint name ends in X145. Check the 3D model, land pattern
  and assembly clearances. TIARA does not update existing boards.
- **MT41K256M16HA** uses T7 as an address input in both grades.
  On **MT41K512M8DA**, J2 and K8 are bank inputs. B7 selects DM or
  termination under MR1 bit 11. A7 is unused with termination disabled.
  [Micron describes TDQS](https://media.digikey.com/pdf/Data%20Sheets/Micron%20Technology%20Inc%20PDFs/MT41K_DDR3L_4Gb_Rev.Q_Dec2017_DS.pdf#page=146) as a termination
  function. The output type in the pin table does not imply a driven
  data strobe. The overbar on CK and the strobes denotes the complementary
  signal. Leave NC balls open.
- MT41J uses 1.5 V. The [MT41K256M16TW-107:P catalogue](https://in.micron.com/products/memory/dram-components/ddr3-sdram/part-catalog/part-detail/mt41k256m16tw-107-p)
  specifies 1.35 V. MT41K also supports 1.5 V operation.

### CERN Logic Micron MT46V DDR and MT47H DDR2 SDRAM

**Check existing MT47H256M8EB designs before updating.** CERN had DQ7
and VSSQ exchanged. [Micron's x8 top view](https://media.digikey.com/pdf/Data%20Sheets/Micron%20Technology%20Inc%20PDFs/MT47H512M4_256M8_128M16_RevJ_2018.pdf#page=15)
places **VSSQ on B8 and DQ7 on B9**. The correction keeps the wire
ends in place by signal. Compare the updated netlist with the PCB,
verify both balls and rerun ERC and DRC before fabrication. TIARA does
not migrate saved designs. The CERN order ends in :A, but the
[ordering table](https://media.digikey.com/pdf/Data%20Sheets/Micron%20Technology%20Inc%20PDFs/MT47H512M4_256M8_128M16_RevJ_2018.pdf#page=1) lists EB as :C. Confirm the
actual device and revision before use. The x8 figure puts the optional
complementary strobes on A2 and A8. E2 and E8 carry VREF and CK.

- **MT47H128M16RT** needs a [9 × 12.5 mm body](https://media.digikey.com/pdf/Data%20Sheets/Micron%20Technology%20Inc%20PDFs/MT47H512M4_256M8_128M16_RevJ_2018.pdf#page=20).
  The shared CERN footprint fits the 8 mm HR body. Check fabrication,
  silkscreen, courtyard and 3D geometry before assigning a footprint.
  On [MT47H64M16HR](https://www.allelcoelec.es/datasheets.d6/MT47H64M16HR-187E-H.pdf#page=19), keep the exposed pad
  at the unpopulated M1 position clear of exposed board copper.
- Both styles share 462 terminals across six symbols. The standard
  reference is IC. The IEC reference is CFA. Allow 8.89 mm above the
  standard body for the IEC header. The overbar on CK and the strobes
  marks complementary signals. Clock markers and active-low bubbles use
  KiCad pin styles. DM/RDQS on B3 of the x8 device offers separate mask
  input and read-strobe output modes. Leave unused and reserved pins open.

### CERN Logic Alliance, Samsung and Infineon memory

**Replace and rewire any existing S27KS0642GABHV02 [alt] manually.**
The old alternate was a 16-pin serial flash symbol. None of its pin
numbers matches the [24-ball HyperRAM package](https://www.infineon.com/assets/row/public/documents/10/49/infineon-s27kl0642-s27ks0642-3.0-v-1.8-v-64-mb-8-mb-hyperram-self-refresh-dram-datasheet-en.pdf#page=49).
Identify the intended chip before changing the sheet. For HyperRAM,
place the corrected symbol, reconnect by function and check the PCB
netlist, ERC and DRC. For serial flash, select the actual flash part.
TIARA does not migrate those nets. Both HyperRAM layouts now share
the same ball map and 1 mm pitch. The alternate puts data on the right.
The CERN order stem omits the final [packing digit](https://www.infineon.com/assets/row/public/documents/10/49/infineon-s27kl0642-s27ks0642-3.0-v-1.8-v-64-mb-8-mb-hyperram-self-refresh-dram-datasheet-en.pdf#page=56).

- **AS4C16M32MA** retains its CERN key. The available
  [Alliance drawing](https://www.alliancememory.com/wp-content/uploads/20171206_AllianceMemory_512M_LPSDRAM_AS4C16M32MSA-6BINTR_rev1.0_Dec2017.pdf#page=4) is for AS4C16M32MSA-6BIN.
  Its 90 balls match. Confirm the MA order and ratings before use.
- **AS4C512M16D4B** stores 8 Gbit. The [x16 addressing table](https://www.alliancememory.com/wp-content/uploads/AllianceMemory_AS4C512M16D4B_AS4C1G8D4B_8Gb_DDR4_Datasheet_Rev1.0_Sep2024.pdf#page=2)
  uses A0 through A15. L8 retains its shared A16/RAS name from the
  [ball map](https://www.alliancememory.com/wp-content/uploads/AllianceMemory_AS4C512M16D4B_AS4C1G8D4B_8Gb_DDR4_Datasheet_Rev1.0_Sep2024.pdf#page=22). Use the 2.5 V VPP supply in
  addition to 1.2 V VDD and VDDQ.
- **K4B2G0446B** uses A14 on N7, as shown by the
  [Samsung x4 diagram](https://datasheet.octopart.com/K4B2G0846B-HCH9-Samsung-datasheet-17924874.pdf#page=6) and
  [address table](https://datasheet.octopart.com/K4B2G0846B-HCH9-Samsung-datasheet-17924874.pdf#page=12). Its body is rectangular.

All five symbols use IC for the standard style and CFA for the IEC
alternative. Allow 8.89 mm above the body for the IEC header. The
styles share the same terminals within each symbol. Rerun ERC after
updating existing sheets to pick up the corrected electrical types.

### CERN Logic Microchip PIC12 and PIC16 controllers

The twelve standard and DIN EN 60617 layouts preserve 229 pin numbers
and connection points. Standard uses IC. The IEC control unit uses KEB.
Allow 8.89 mm above the body for the IEC header. The arrows show the
default capabilities of each port bit. A pin shared with GPIO keeps a
plain line. Select the corresponding KiCad alternate for a clock marker
or an active-low reset bubble. Changing the schematic function does
not program peripheral routing or configuration bits.

- **PIC12F683-E/SN** pin 7 is [GP0](https://ww1.microchip.com/downloads/aemDocuments/documents/MCU08/ProductDocuments/DataSheets/41211D_.pdf#page=4), including
  ICSPDAT. Check designs using the old RA5 label. Pin 4 is input-only.
  The device has 2048 program words.
- **PIC16F1615** RC3 supports both directions per
  [TRISC3](https://ww1.microchip.com/downloads/en/DeviceDoc/40001770D.pdf#page=173). RC4 and RC5 default to GPIO.
  **PIC16F18855-I/SS** uses RA6 and RA7 as GPIO or oscillator pins.
  Pin 1 also supports RE3 input. Verify the firmware's peripheral pin
  selections against the [1615](https://ww1.microchip.com/downloads/en/DeviceDoc/40001770D.pdf#page=182) and
  [18855](https://ww1.microchip.com/downloads/en/DeviceDoc/PIC16%28L%29F18855-75-Data-Sheet-40001802H.pdf#page=234) routing tables.
- **PIC16F628A** RA4 has an open-drain output. On the ML package,
  CERN uses 29 for the [exposed pad](https://ww1.microchip.com/downloads/aemDocuments/documents/MCU08/ProductDocuments/DataSheets/40044G.pdf#page=168).
  Microchip lists 28 perimeter terminals. The drawing does not assign
  the pad a net. Confirm the connection before use. The passive type
  leaves that decision to the designer.
- **PIC16F690** uses bits 4 through 7 on port B. Check the I²C pull-ups
  when using RB4 and RB6 for SDA and SCL.

Rerun ERC on existing designs. No PCB footprint changes are included.
Review the shared QFN28, SOIC20 and SSOP20 land patterns against
the manufacturer's recommendations before fabrication.

### CERN Logic PIC16F727 and PIC16F87xA

The standard and DIN EN 60617 layouts preserve 240 electrical terminals
on six controllers and the 44 labels of a four-unit plug-in drawing.
IC is the standard reference. KEB identifies the IEC control unit.
Leave 8.89 mm above the original body for the IEC header.

- [PIC16F727](https://ww1.microchip.com/downloads/en/DeviceDoc/40001341F.pdf#page=8) has an input-only RE3 on
  pin 18. The default locations of SS and CCP2 are RA5 and RC1.
  Select RA0 and RB3 respectively through APFCON. Configure one
  [VCAP pin](https://ww1.microchip.com/downloads/en/DeviceDoc/40001341F.pdf#page=49) for the regulator capacitor.
  Do not power an external load from it.
- [PIC16F876A](https://www.microchip.com/en-us/product/pic16f876a)
  is not recommended for new designs. It and the PIC16F877A have
  an [open-drain RA4 output](https://ww1.microchip.com/downloads/aemDocuments/documents/MCU08/ProductDocuments/DataSheets/39582C.pdf#page=43).
  Check pull-ups and rerun ERC after selecting functions. The PLCC
  timer input on pin 16 is [T1CKI](https://ww1.microchip.com/downloads/aemDocuments/documents/MCU08/ProductDocuments/DataSheets/39582C.pdf#page=12).
- The PIC16F877A PLCC has three CERN stock records. Pick the
  connection method before placing it. Only one component should
  supply electrical contacts and PCB lands.

| Logic stock key | Where to connect wires | PCB lands |
| --- | --- | --- |
| PIC16F877A-I/L | Controller pins | Soldered PLCC |
| PIC16F877A-I/L_a | Separate PLCCS44_a socket pins | Through-hole socket |
| PIC16F877A-I/L_b | Controller pins | Through-hole socket |

**PIC16F877A-I/L_a is a drawing only.** Its four groups of eleven
dashed lines align with PLCCS44_a at a common symbol origin. Match
unit and pin numbers before wiring. Its labels cannot carry nets.
The socket pairing follows the matching geometry in the CERN files.
Verify the assembly and bill of materials with the board owner.
The _b stock key uses the same electrical symbol as the soldered
version. Its 23.50 mm square socket needs more space than the chip.
No footprint or assembly height was changed.

### CERN Logic PIC18 and PIC24 controllers

**Review existing PIC24FJ1024GB610-I/PT nets before reuse.** The CERN
symbol mixed in assignments from the non-USB GA610. Microchip's
[GB610 table](https://ww1.microchip.com/downloads/aemDocuments/documents/MCU16/ProductDocuments/DataSheets/PIC24FJ1024GA610-GB610-Family-Data-Sheet-DS30010074G.pdf#page=11) and
[connection requirements](https://ww1.microchip.com/downloads/aemDocuments/documents/MCU16/ProductDocuments/DataSheets/PIC24FJ1024GA610-GB610-Family-Data-Sheet-DS30010074G.pdf#page=41) apply to this
100-pin TQFP. The symbol update preserves wire coordinates and cannot
reassign an existing net. Review the PCB as well as the schematic.

| Pins | Check on the GB610 |
| --- | --- |
| 54 | VBUS sense or RF7, depending on configuration |
| 55 | Supply VUSB3V3 even when USB is unused. Remove any INT0 or RF6 signal. |
| 56 and 57 | D−/RG3 and D+/RG2 respectively |
| 66 and 67 | SCL1 and SDA1 respectively |
| 72 | INT0 on RD0 |

Microchip lists [PIC24FJ1024GB610](https://www.microchip.com/en-us/product/pic24fj1024gb610)
as not recommended for new designs. The PIC24FJ256GB110 has its
own [pinout](https://ww1.microchip.com/downloads/en/DeviceDoc/39897c.pdf#page=7). Check regulator mode when
selecting VCAP or VDDCORE on pin 85.

- On the PIC24F08KA101 and PIC24F16KA102, use the [UART
  correction](https://ww1.microchip.com/downloads/en/DeviceDoc/80473e.pdf#page=9). The baud clocks share RTS.
  Check U2BCLK and U1BCLK on pins 9 and 13 of the SOIC20 or 11 and
  18 of the SSOP28. Pins 5 and 6 retain the receive functions.
  RA5 is input-only. For the SSOP28, PMD2 on pin 21 is a printed
  alias whose direction is unconfirmed. Its passive selection makes
  no drive claim. Confirm the pin mode before relying on it.
- PIC18F6527 has [48 KiB of flash](https://ww1.microchip.com/downloads/aemDocuments/documents/OTH/ProductDocuments/DataSheets/39646c.pdf#page=11).
  Confirm the exact ordering suffix. Both PIC18 parts have input-only
  RG5. Check the PIC18F67K40 [routing tables](https://ww1.microchip.com/downloads/aemDocuments/documents/MCU08/ProductDocuments/DataSheets/PIC18%28L%29F67K40-Data-Sheet-DS400001841.pdf#page=309)
  before configuring firmware.
- The IEC drawings use KEB and group GPIO by port. The arrows show
  the digital port capability. The standard drawings use IC.
  Leave 8.89 mm above the body for the IEC header. Pin menus include
  functions omitted from long labels and use native clock and
  inversion styles. Selecting functions does not program the chip.
  Match both routes of a bidirectional peripheral and rerun ERC.
- Check the shared [SOIC20](https://ww1.microchip.com/downloads/en/DeviceDoc/39927c.pdf#page=261) and
  [SSOP28](https://ww1.microchip.com/downloads/en/DeviceDoc/39927c.pdf#page=258) lands against the recommended
  pad lengths and row spacing before fabrication. No footprints changed.

### CERN Logic PIC32CZ8110CA90208

The [208-ball TFBGA](https://ww1.microchip.com/downloads/aemDocuments/documents/MCU32/ProductDocuments/DataSheets/PIC32CZ-CA80-CA90-Family-Data-Sheet-DS60001749.pdf#page=47) uses three units.
Place A for ports A through D, B for ports E through G and C for
reset, both USB interfaces and all supplies. Choose IC for the standard
style or KEB for the IEC style. Allow 8.89 mm above the body for the
IEC header. The seven PD23–PD29 terminals retain CERN's half-step
positions. Use a 1.27 mm grid for those wires.

- Select a pin function to set its name, electrical type and graphic
  style. Port B's RTC tamper signals and both supply controller outputs
  remain accessible in the menu. Configure firmware separately.
- Check [USB wiring](https://ww1.microchip.com/downloads/aemDocuments/documents/MCU32/ProductDocuments/DataSheets/PIC32CZ-CA80-CA90-Family-Data-Sheet-DS60001749.pdf#page=1342) before reusing a board.
  USB0 D+ is B17 and D− is B18. The package table and the
  [Microchip device pack](https://packs.download.microchip.com/Microchip.PIC32CZ-CA90_DFP.1.9.239.atpack)
  agree on these balls. The signal names in table 6-9 conflict with
  that table's descriptions. USBID and VBUS are inputs. USBRBIAS
  connects to an external resistor.
- Confirm the [order suffix](https://ww1.microchip.com/downloads/aemDocuments/documents/MCU32/ProductDocuments/DataSheets/PIC32CZ-CA80-CA90-Family-Data-Sheet-DS60001749.pdf#page=29) before purchase.
  Compare the CERN footprint's 0.40 mm copper pads with Microchip's
  [0.35 mm maximum recommendation](https://ww1.microchip.com/downloads/aemDocuments/documents/MCU32/ProductDocuments/DataSheets/PIC32CZ-CA80-CA90-Family-Data-Sheet-DS60001749.pdf#page=2161) before
  fabrication. This symbol update leaves the footprint unchanged.

### CERN Logic Ka-Ro modules

Choose the footprint before placing the module. Each style keeps all
100 perimeter contacts and ground pad 101 at their original coordinates.
Both 3.3 V VIN contacts need power. The standard style uses IC and the
IEC control unit uses KEB. The `_a` symbols omit the five JTAG lands.
On the full symbols, leave the debug contacts unconnected in normal use,
as Ka-Ro specifies.

- [QS93-5210](https://www.karo-electronics.de/fileadmin/download/Datasheets/QS93.pdf#page=5) uses the i.MX 9352. Keep pins
  15, 18 and 77 low during reset. Pin 52 controls the boot strap on
  pin 90 through 10 kΩ. High selects serial download.
- [QSMP-1530](https://static.chipdip.ru/lib/304/DOC038304408.pdf#page=2) here is the STM32MP153A
  module with 256 MB DDR3L and 4 GB eMMC. Use parallel RGB. Pin 43
  and pins 83–88 are unavailable. Pin 46 senses VBUS. Pin 51 combines
  reset input with power enable output. On this model, high on pin 52
  selects flash boot.
- SPI defaults to host operation. Select the corresponding target
  function to receive a clock. NSS is active low. The generic
  [NXP LPSPI chip selects](https://mcuxpresso.nxp.com/api_doc/dev/1620/a00147.html)
  allow programmable polarity. Check the firmware configuration for
  shared pads before routing. Choosing a pin label does not configure
  the module.
- Check land sizes with the PCB assembler. The CERN perimeter copper
  matches the dimensions of the [QSMP mask openings](https://static.chipdip.ru/lib/304/DOC038304408.pdf#page=4).
  Those are larger than the recommended QSMP copper lands. This
  symbol revision does not change board geometry.

### CERN Logic Renesas RX610

R5F56108VNFP is a 144-pin LQFP. R5F56108WNBG is a 176-ball LFBGA.
Both are [32-bit RX microcontrollers](https://www.renesas.com/en/document/dst/rx610-group-datasheet-rev120#page=5).
Place all three units. Unit A includes the external bus and clock
pins, B includes the analog channels and debug signals, and C carries
power, references and VCL. The standard style uses IC and the IEC
control unit uses KEB. Both preserve the original wire endpoints.

- Select a pin function to see its direction and graphic style.
  P53 accepts input only as a port. BCLK drives the external bus clock
  on the same pin. PC4 can read or drive a signal and A20 is an output.
  Configure the peripheral and port registers separately.
- Connect VCL to VSS through a [0.1 µF capacitor](https://www.renesas.com/en/document/dst/rx610-group-datasheet-rev120#page=22)
  close to the pin. The CAP section separates VCL from the supply pins.
  Provide power and ground to AVCC and AVSS even when the converters
  are idle. Follow the [reference supply guidance](https://www.renesas.com/en/document/dst/rx610-group-datasheet-rev120#page=26).
- For external clock input, use [EXTAL](https://www.renesas.com/en/document/mah/rx610-group-users-manual-hardware-rev120#page=165).
  The [P81 port description](https://www.renesas.com/en/document/mah/rx610-group-users-manual-hardware-rev120#page=417) and
  [debug connection guide](https://www.renesas.com/en/document/apn/rx610-rx62n-rx621-group-quick-design-guide-rev140#page=28) identify TRSYNC#
  as active low. The alternate function uses a native inversion bubble.
- Check availability before starting a new design. Renesas lists
  [VNFP#V0](https://www.renesas.com/en/products/rx610/part-details/r5f56108vnfp-v0) and [WNBG#U0](https://www.renesas.com/en/products/rx610/part-details/r5f56108wnbg-u0) as
  not recommended for new designs. CERN stores the base part numbers.

### CERN Logic Renesas R7S721020VLFP

Use the [176-pin QFP drawing](https://www.renesas.com/en/document/dst/rza1l-group-rza1lu-group-rza1lc-group-datasheet#page=28) for this
RZ/A1L. Place all ten units. A through H cover ports P0 through P7.
Unit I includes oscillators, USB signals and debug. Unit J contains
supplies and references. The standard style uses IC and the IEC style
uses KEB.

- P0 and P1_8 through P1_15 are input-only. P1_0 through P1_7
  support bidirectional signals with open-drain outputs. See the
  [port table](https://www.renesas.com/en/document/dst/rza1l-group-rza1lu-group-rza1lc-group-datasheet#page=18). Select the alternate
  pin function to see its direction and graphic style. RD_nWR denotes
  the combined read/write output on pin 134, with low for write.
- On unit I select [SWDCLK and SWDIO](https://www.renesas.com/en/document/mah/rza1l-group-rza1lu-group-rza1lc-group-users-manual-hardware#page=2268)
  for serial wire debug. JP0_1 is an input in port mode and drives
  TDO in JTAG mode.
- Check [power requirements](https://www.renesas.com/en/document/dst/rza1l-group-rza1lu-group-rza1lc-group-datasheet#page=7) for each domain.
  The QFP needs a [5.6 kΩ ±1% resistor](https://www.renesas.com/en/document/dst/rza1l-group-rza1lu-group-rza1lc-group-datasheet#page=17)
  between REFRIN (155) and USBAPVSS (156).
- Renesas lists the [#AA1 order](https://www.renesas.com/en/products/rz-a1l/part-details/r7s721020vlfp-aa1) as
  not recommended for new designs. CERN stores the base part number.

### CERN Logic RC32312A

The [RC32312A000GN1](https://clocks.sitime.com/support/resource-library/datasheets/rc32312rc32308-datasheet) has four reference pairs
and twelve output pairs. IC is the standard reference and GFB identifies
the IEC signal generator. The _P and _N suffixes indicate pair polarity.
The MR input and SPI chip select use the native inversion style.

Select the four serial pin functions together according to
[Table 1](https://clocks.sitime.com/sites/default/files/gated/REN_RC32312-RC32308_DST_20260508.pdf#page=8).

| Interface | 6 | 7 | 17 | 18 |
| --- | --- | --- | --- | --- |
| I²C | A0 | A1 | SCL | SDA |
| Three-wire SPI | CS | UNUSED | SCLK | SDIO |
| Four-wire SPI | CS | SDO | SCLK | SDI |

Ground the exposed pad (65). Power VDDO0 for master reset and
[VDDO10_FOD2 for any fractional output divider](https://clocks.sitime.com/sites/default/files/gated/REN_RC32312-RC32308_DST_20260508.pdf#page=9).
CERN uses an IPC medium-density footprint. Check it against the
[NLG64P2 land pattern](https://clocks.sitime.com/sites/default/files/products/packages/NLG64/REN_PSC-4147-02-en_PSC_20180221.pdf) before layout.

### CERN Logic NXP SC18 serial bridges

NXP has discontinued both the [SC18IM700IPW](https://www.nxp.com/part/SC18IM700IPW)
and the [SC18IS602BIPW](https://www.nxp.com/part/SC18IS602BIPW). Both use a TSSOP16.
Use IC for the standard drawing and TFC for the IEC signal converter.

- The [SC18IM700](https://www.nxp.com/docs/en/data-sheet/SC18IM700.pdf#page=3) drives SCL and TX.
  SDA is bidirectional. Connect a 1 kΩ pull-up to VDD on WAKEUP.
  All eight GPIOs support the four modes in
  [Table 6](https://www.nxp.com/docs/en/data-sheet/SC18IM700.pdf#page=10), including GPIO4 and GPIO7.
  Choose the input-only function to represent the reset state
  (PortConf1 and PortConf2 both 0x55).
- The [SC18IS602B](https://www.nxp.com/docs/en/data-sheet/SC18IS602B.pdf#page=3) receives SCL and drives
  SPICLK. Set A0 through A2 before reset. INT is active-low and
  open-drain. Each SS pin can instead be a GPIO. Enabling GPIO with
  [F6h](https://www.nxp.com/docs/en/data-sheet/SC18IS602B.pdf#page=9) selects quasi-bidirectional mode.
  Use F7h to configure each enabled GPIO.

Choose GPIOx for quasi-bidirectional, GPIOx_IN for input-only,
GPIOx_PP for push-pull or GPIOx_OD for open-drain. The pin function
controls the drawing and electrical checks. Configure the hardware
separately.

### CERN Logic TI RM48L950DPGET

Place all five units for the [144-pin PGE package](https://www.ti.com/lit/ds/symlink/rm48l950.pdf#page=9).
A groups ADC inputs and references. B covers the timer and multiplexed
signals. C groups GPIOs and communications. D contains debug, reset and
clock pins. E contains power and flash test pads. IC is the standard
reference and KEB identifies the IEC control unit.

- Choose the pin function for the current hardware configuration.
  _HOST and _DEV distinguish [SPI controller and peripheral
  directions](https://www.ti.com/lit/ug/spnu503c/spnu503c.pdf#page=1120). _IO denotes general-purpose
  use through the selected peripheral. The [MII clocks](https://www.ti.com/lit/ug/spnu503c/spnu503c.pdf#page=1414)
  come from the PHY. The AVCLK4 choices drive clocks out.
- Pin 142 is the default GIOB[2] input path. [PINMMR29 bit 16](https://www.ti.com/lit/ug/spnu503c/spnu503c.pdf#page=231)
  selects the alternative input on pin 55. That path has a
  [fixed pull-up and no output](https://www.ti.com/lit/ds/symlink/rm48l950.pdf#page=14).
  N2HET1 and N2HET2 disable inputs use 14 and 55 respectively.
- Ground [TEST at 34](https://www.ti.com/lit/ds/symlink/rm48l950.pdf#page=20) directly or through a
  pull-down. Keep the oscillator Kelvin return distinct from VSS. Leave
  [FLTP1 and FLTP2](https://www.ti.com/lit/ds/symlink/rm48l950.pdf#page=21) unconnected or route them
  only to test pads. Use the 1.2 V core and 3.3 V I/O and pump supplies.

### CERN Logic Si533xx clock buffers

IC is the standard reference. The IEC drawing uses KFC. On the
[Si53301 and Si53302](https://www.skyworksinc.com/-/media/SkyWorks/SL/documents/public/data-sheets/si5330x-datasheet.pdf#page=2), CLK_SEL selects the
source for both banks. Low selects CLK0. The [Si53308](https://www.skyworksinc.com/-/media/SkyWorks/SL/documents/public/data-sheets/si5330x-datasheet.pdf#page=35)
has two independent paths. CLK0 drives bank A and CLK1 drives bank B.
On the [Si53340](https://www.skyworksinc.com/-/media/SkyWorks/SL/documents/public/data-sheets/Si5334x-datasheet.pdf#page=22) a single mux feeds four LVDS
pairs. Leave pin 8 disconnected and ground the exposed pad at 17.

- For single-ended input choose CLKx_SE and BIASx together. Apply the
  [required bias](https://www.skyworksinc.com/-/media/SkyWorks/SL/documents/public/data-sheets/si5330x-datasheet.pdf#page=9) to the unused clock leg.
- For LVCMOS output on Si53301, Si53302 or Si53308, select _SE1 and
  _SE2 on every pair in the configured bank. These outputs are
  [in phase](https://www.skyworksinc.com/-/media/SkyWorks/SL/documents/public/data-sheets/si5330x-datasheet.pdf#page=26). The default differential
  drawing marks the complementary pins with native inversion bubbles.
  OEA and OEB are active-high inputs. LOS indicates a missing clock.
- When updating older schematics, reconnect Q1b on Si53301, Si53302
  and Si53308 if necessary. Its endpoint moved by 0.254 mm on each
  axis to meet the 2.54 mm grid. Check the existing 32-pin footprint
  against [Table 7.2](https://www.skyworksinc.com/-/media/SkyWorks/SL/documents/public/data-sheets/si5330x-datasheet.pdf#page=63) before board layout.

### CERN Logic Si53xx jitter attenuators

Standard drawings retain IC. The IEC reference is RF for the
[Si5317](https://www.skyworksinc.com/-/media/Skyworks/SL/documents/public/data-sheets/Si5317.pdf#page=1) 1:1 jitter cleaner and TFC for the
[Si5324](https://www.skyworksinc.com/-/media/Skyworks/SL/documents/public/data-sheets/Si5324.pdf#page=1), [Si5326](https://www.skyworksinc.com/-/media/Skyworks/SL/documents/public/data-sheets/Si5326.pdf#page=1)
and [Si5328](https://www.skyworksinc.com/-/media/Skyworks/SL/documents/public/data-sheets/Si5328.pdf#page=1) clock multipliers.
Connect pad 37 to ground on all four parts.

- Pins 19 and 20 are DEC and INC on Si5317 and Si5326. Si5317 specifies
  [rising edges](https://www.skyworksinc.com/-/media/Skyworks/SL/documents/public/data-sheets/Si5317.pdf#page=15). Si5326 supports a separate
  [both-high mode](https://www.skyworksinc.com/-/media/Skyworks/SL/documents/public/data-sheets/Si5326.pdf#page=60). Ground both pins on
  [Si5324](https://www.skyworksinc.com/-/media/Skyworks/SL/documents/public/data-sheets/Si5324.pdf#page=61). Leave both floating on
  [Si5328](https://www.skyworksinc.com/-/media/Skyworks/SL/documents/public/data-sheets/Si5328.pdf#page=58).
- On the multipliers, strap CMODE low for I²C or high for SPI.
  For I²C select A2 and SDA with SCL. SDI is ignored. For SPI select
  SS, SDO and SCLK with SDI. A0 and A1 are ignored. Only SS inverts
  the shared A2 pin. Select CS or CA and INT or C1B independently.
- For CMOS select both _SE1 and _SE2 on the same pair. See
  [Si5317 §4.2](https://www.skyworksinc.com/-/media/Skyworks/SL/documents/public/data-sheets/Si5317.pdf#page=27) and
  [the family manual §6.9](https://www.skyworksinc.com/-/media/SkyWorks/SL/documents/public/reference-manuals/si53xx-reference-manual.pdf#page=83)
  for in-phase drive and loading. Disabled multiplier outputs retain a
  200 Ω path across the pair.
- The shared CERN footprint has a larger pad span and ground land than
  the [recommended pattern](https://www.skyworksinc.com/-/media/Skyworks/SL/documents/public/data-sheets/Si5317.pdf#page=43). Review the PCB
  lands and stencil before fabrication.

### CERN Logic Si5338A and Si5338N clock generators

Standard references use IC. The IEC drawing uses GFB for a wired signal
generator. The [device option](https://www.skyworksinc.com/-/media/Skyworks/SL/documents/public/data-sheets/Si5338.pdf#page=37) determines pin 4.
Si5338A selects the I²C address. Si5338N accepts single-ended feedback
or an additional clock. The letter after the first hyphen identifies
the silicon revision. [PCN 1301151](https://www.mouser.com/PCN/Silicon_Laboratories_1301151.pdf#page=3) ended orders
for revision A on 15 August 2013.

- Select XTAL1 and XTAL2 together for a crystal on pins 1 and 2.
  Pins 5 and 6 can serve as REF and REFB with internal feedback.
  On the N option, REF_SE selects the [additional input](https://www.skyworksinc.com/-/media/Skyworks/SL/documents/public/reference-manuals/Si5338-RM.pdf#page=14).
- Keep the default pair for differential drive. Use _REV on both legs
  to reverse the pair. For CMOS, SSTL or HSTL select _SE for each
  normal leg and _SEI for each inverted leg. The [driver controls](https://www.skyworksinc.com/-/media/Skyworks/SL/documents/public/reference-manuals/Si5338-RM.pdf#page=25)
  operate independently for each channel.
- INTR is active high and open drain. Use an external pull-up. Ground
  both pin 23 and pad 25 and connect unused VDDO supplies to VDD.
  Review the [recommended centre land and vias](https://www.skyworksinc.com/-/media/Skyworks/SL/documents/public/data-sheets/Si5338.pdf#page=40)
  before layout. CERN uses a 2.65 mm square land, 0.05 mm over the
  recommended maximum.

### CERN Logic Si5395A clock multiplier

The [Si5395A-A-GM](https://www.skyworksinc.com/-/media/Skyworks/SL/documents/public/data-sheets/si5395-94-92-a-datasheet.pdf#page=5) uses an external reference
and a 64-pin QFN with a ground pad. IC is the standard reference.
The IEC drawing uses TFC. Leave reserved pin 5 open and connect the
ground pad at 65. The following pin choices describe the hardware
configuration. They do not program the chip.

- For a crystal, connect X1 and X2 to the crystal shields and isolate
  them from PCB ground. For [external clock drive](https://www.skyworksinc.com/-/media/Skyworks/SL/documents/public/data-sheets/si5395-94-92-a-datasheet.pdf#page=13)
  choose NC on X1 and X2. Figure 5 routes the differential complement
  REFCLKb to XA and REFCLK to XB. Single-ended drive uses REF_SE on
  XA and REF_ACG on XB. Skyworks recommends the crystal configuration.
- Each IN pair defaults to differential. For an [AC-coupled single-ended
  input](https://www.skyworksinc.com/-/media/Skyworks/SL/documents/public/reference-manuals/si5395-94-92-family.pdf#page=21), select _SE and _ACG. The latter requires a
  capacitor to ground. For DC-coupled CMOS use _DC and _NC to leave
  the negative leg open. In zero-delay mode select the FB functions
  on pins 61 and 62. IN3 then leaves the input selector. Always
  [AC-couple and terminate feedback](https://www.skyworksinc.com/-/media/Skyworks/SL/documents/public/reference-manuals/si5395-94-92-family.pdf#page=48). A differential
  connection gives the best performance.
- For I²C choose A1, SDA and A0 on pins 17 to 19. For four-wire SPI
  choose SDO, SDI and CS. For three-wire SPI choose UNUSED, SDIO and
  CS. Only CS adds an inversion bubble on pin 19.
- For [LVCMOS](https://www.skyworksinc.com/-/media/Skyworks/SL/documents/public/reference-manuals/si5395-94-92-family.pdf#page=43), select _SE for each normal output
  and _SEI for each inverted output. OUT0A and OUT0 share VDDO0.
  OUT9A and OUT9 share VDDO9. Each driver has its own output settings.
