# TIARA

See the [Tauri implementation status and gaps](https://github.com/MovGP0/TIARA2/blob/main/TIARA/docs/implementation-status.md) for supported workflows, virtual instruments and the reference menu comparison.

Keep [TIARA2](https://github.com/MovGP0/TIARA2) beside the TIARA source
checkout. Its `TIARA/` directory contains the [documentation](../TIARA2/TIARA/README.md),
the patched Iced renderer used by Cargo, and the circuit fixtures used by
Rust and desktop tests. This layout is required for a workspace build.

```text
GitHub/
  TIARA/          application, tests, active glyphs
  TIARA2/
    TIARA/        reference data, analysis tools, examples, documentation, vendor
    SPICE/        separate RSpice guide and graph
```

From TIARA, after checking out both repositories with Git LFS installed, run

```powershell
git -C ../TIARA2 lfs pull
cargo check --locked --workspace
```

Run the [analysis scripts](../TIARA2/TIARA/analysis/) from the source checkout.
See the [desktop guide](apps/tiara-desktop/README.md) for development and
the [workspace checks](../TIARA2/TIARA/docs/rust-workspace.md) for testing.
The original TINA installation and any external simulator are configured
separately. Do not copy installed resources into the application.
