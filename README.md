# TIARA

[Wiki](https://github.com/MovGP0/TIARA/wiki) · [Source code](https://github.com/MovGP0/TIARA) · [MIT license](https://github.com/MovGP0/TIARA/blob/main/LICENSE) · [Downloads](https://movgp0.github.io/TIARA/)

TIARA is a circuit editor and simulator. Use the
[desktop guide](apps/tiara-desktop/README.md) to start the Tauri workbench.
With Node.js 22.12 or later and the Tauri prerequisites installed, start
from the repository root. Install the frontend dependencies once, then use
`cargo run` whenever you want to open the workbench.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.132 --locked
npm ci --prefix apps/tiara-desktop --ignore-scripts
cargo run
```

Start with the [schematic editor](https://github.com/MovGP0/TIARA/wiki/Main-editor).
[Build and measure a voltage divider](https://github.com/MovGP0/TIARA/wiki/Voltage-divider)
or [download the wired circuit](https://raw.githubusercontent.com/wiki/MovGP0/TIARA/tutorials/voltage-divider/Voltage-divider.tsm)
to compare ideal and realistic voltmeter inputs.

See the [simulation guide](crates/tiara-spice/README.md) for supported analyses.
The [virtual instrument guides](https://github.com/MovGP0/TIARA/wiki/Virtual-instruments)
cover all 17 devices, from taking a voltage reading to
[capturing a waveform](https://github.com/MovGP0/TIARA/wiki/Oscilloscope)
and [measuring network response](https://github.com/MovGP0/TIARA/wiki/Network-analyzer).

## Run a SPICE netlist without the desktop

Run the [headless netlist tool](https://github.com/MovGP0/TIARA/wiki/Netlist-command-line)
from the repository root with Rust alone. This example reports the 12 V
input and 4 V output of a resistive divider as JSON.

```sh
cargo run --locked -q -p tiara-simulation --bin tiara-netlist -- op crates/tiara-simulation/tests/fixtures/divider.cir
```

Use `-` for standard input. Run `tiara-netlist --help` for the supported
analyses and exit codes.

## Build and test

Clone this repository with Git LFS and install Rust 1.101.0 or later.
The root package is the development launcher. Use `--workspace` to check
and test all crates from the repository root.

```sh
git lfs pull
cargo check --locked --workspace
cargo test --locked --workspace
```

For changes to the recovered routine tables, run
`cargo test --locked -p tiara-routines`. The table sources keep their
original paths under `crates/tiara-core/src` for the address mappings.
Only `tiara-routines` compiles them. `tiara-core` re-exports the modules so
application code can keep its imports and reuse the compiled tables.

The [test fixtures](tests/fixtures/) include generators for the synthetic
circuits. Builds and regression tests need only this checkout and public
dependencies. Use original inputs for new tests.

An installed TINA library (`TIARA_TINA_HOME`) and external SPICE simulator
(`TIARA_SPICE`) are optional. Keep installed resources outside the repository
and application packages.
