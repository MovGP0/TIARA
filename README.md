# TIARA

TIARA is a circuit editor and simulator. Use the
[desktop guide](apps/tiara-desktop/README.md) to start the Tauri workbench.
With Node.js and the Tauri prerequisites installed, run

```sh
cd apps/tiara-desktop
npm ci
npm run desktop
```

See the [simulation guide](crates/spicesharp/README.md) for supported analyses.

## Build and test

Clone this repository with Git LFS and install Rust 1.100.1 or later.
From the repository root, run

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
