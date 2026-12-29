# PCB starter templates

Download a `.tiaratemplate` file, then choose **Tools → PCB Tools → PCB Design… → Start new project → Use board template → Browse…**. Each example starts with an 80 × 50 mm outline, automatic placement and manual routing. Change the dimensions in the wizard. Press **F4** on the board to edit routing rules.

| Template | Copper layers | Grid | Clearance | Default track |
| --- | --- | --- | --- | --- |
| [Single-sided](front-mil.tiaratemplate) | Front | 25 mil | 12.5 mil | 12.5 mil |
| [Double-sided](two-layer-mil.tiaratemplate) | Front and back | 25 mil | 12.5 mil | 12.5 mil |
| [Fine pitch](two-layer-fine-mil.tiaratemplate) | Front and back | 8⅓ mil | 8⅓ mil | 8⅓ mil |
| [Metric](two-layer-metric.tiaratemplate) | Front and back | 0.1 mm | 0.2 mm | 0.25 mm |
| [Four layers](four-layer-metric.tiaratemplate) | Two outer and two inner | 0.1 mm | 0.15 mm | 0.2 mm |

These are TIARA examples. The layer counts, grid and spacing follow the examples in the [TINA PCB Design Manual, pages 8–10](https://www.tina.com/docs/v12/TINAv12_PCB_design_manual.pdf#page=8). The outline, startup choices and default widths are editable starting points. Check them against the requirements of your board and fabrication process.

The [sensor divider tutorial](https://github.com/MovGP0/TIARA/wiki/Editor-pcb-net-editor) uses a smaller [50.8 × 25.4 mm example](Sensor.tiaratemplate) with a 0.5 mm grid.

All examples include a **Power** class with 25 mil (0.635 mm) tracks. Select the supply and return nets in the Net Editor and assign the class to one of the checked rows. Use **Apply**, then **Save** for the project or **Save template…** for new defaults. Net assignments, placed parts and tracks stay in the project.

TIARA routes on the outer faces. Plated through holes connect them. A four-layer setup includes the two inner layers in KiCad export. Assigning and filling internal planes requires further work in the PCB tool. Native TINA `.tpt` files are not supported.
