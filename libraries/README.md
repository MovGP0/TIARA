# TIARA symbol libraries

Open either [KiCad](kicad/sym-lib-table) or [CERN](cern/sym-lib-table) in the Parts Library and load a library by name. Each table uses `${KIPRJMOD}` relative to its own directory. You can also open a single `.kicad_sym` file. Footprints, 3D assets, database plugins and external simulation models are separate resources.

These data files retain their upstream licences independently of the TIARA application. TIARA maintains these copies. Upstream projects have not reviewed or endorsed the changes.

| Source | Revision | Contents and attribution |
| --- | --- | --- |
| [KiCad Libraries contributors](https://gitlab.com/kicad/libraries/kicad-symbols/-/tree/63659d9742145fe38f5a04081971d3ca3944c313) | 10.0.9 | 22,937 symbols in 223 libraries and `Simulation_SPICE.sp`, [CC BY-SA 4.0 with KiCad design exception](kicad/LICENSE.md) |
| [CERN KiCad libraries](https://gitlab.com/ohwr/cern-kicad-libs/-/tree/4195920508ceb0670d11939a9a8e62dadd9b35bd) | 41959205 | 8,377 symbols in 29 libraries, [© 2024–2025 CERN](cern/.reuse/dep5), [CERN-OHL-P-2.0](cern/LICENSES/CERN-OHL-P-2.0.txt) |

## Changes by TIARA

On 2026-12-23 TIARA packed the KiCad libraries with the upstream `tools/kicad_lib_pack.py` using the repository as input and its `sym-lib-table` for the table. TIARA made both tables portable, omitted the CERN database entry and made the CERN symbol libraries visible. The CERN symbol source comes from `SchLib`. The two trees keep separate namespaces so that identical part names can coexist.

The [IEC 60617 database](https://webstore.iec.ch/en/publication/2723) is the reference for the symbol review under Beads epic `TIARA-thzb`. The review is in progress. Inclusion in this collection does not imply conformance.

### Operational amplifiers

On 2026-12-23 TIARA modified `cern/SchLib/Operational Amplifiers.kicad_sym` and `kicad/Amplifier_Operational.kicad_sym`. The first two reviews covered 53 CERN designs, 30 KiCad base designs and 183 KiCad derivatives. TIARA redrew the amplifier bodies with rectangular outlines and vector gain qualifiers using [IEC 60617 S01782](https://library.iec.ch/grasymb/grasymb.nsf/5FDC3327D03AD13DC125846A00501C93/%24FILE/IEC60617_Snapshot_2019-03-05.pdf#page=1504) as the reference. Reference, value and supply label positions were adjusted for clearance. Pin numbers, polarity, connection coordinates, unit membership, variants and field values were retained. No IEC artwork is included.

These modifications retain the corresponding licences above. The original symbols can be compared at TIARA commit `3ea57e5173f87249eee65c663def814ccf38a99f`.
