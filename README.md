# TIARA

TIARA is a circuit editor and simulator. Use the
[desktop guide](apps/tiara-desktop/README.md) to start the Tauri workbench.
With Node.js 22.12 or later and the Tauri prerequisites installed, start
from the repository root. Install the frontend dependencies once, then use
`cargo run` whenever you want to open the workbench.

```sh
npm ci --prefix apps/tiara-desktop --ignore-scripts
cargo run
```

See the [simulation guide](crates/spicesharp/README.md) for supported analyses.
The [oscilloscope guide](https://github.com/MovGP0/TIARA/wiki/Oscilloscope)
shows how to capture, measure and export simulated signals.

## Build and test

Clone this repository with Git LFS and install Rust 1.100.1 or later.
The root package is the development launcher. Use `--workspace` to check
and test all crates from the repository root.

```sh
git lfs pull
cargo check --locked --workspace
cargo test --locked --workspace
```

The [test fixtures](tests/fixtures/) include generators for the synthetic
circuits. Builds and regression tests need only this checkout and public
dependencies. Use original inputs for new tests.

An installed TINA library (`TIARA_TINA_HOME`) and external SPICE simulator
(`TIARA_SPICE`) are optional. Keep installed resources outside the repository
and application packages.
