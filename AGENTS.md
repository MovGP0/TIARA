# Agent Instructions

This project uses **bd** (beads) for issue tracking. Run `bd prime` for full workflow context.

> **Architecture in one line:** Issues live in a local Dolt database
> (`.beads/dolt/`); cross-machine sync uses `bd dolt push/pull` (a
> git-compatible protocol), stored under `refs/dolt/data` on your git
> remote — separate from `refs/heads/*` where your code lives.
> `.beads/issues.jsonl` is a passive export, not the wire protocol.
>
> See [sync-concepts](https://github.com/gastownhall/beads/blob/main/docs/core-concepts/sync-concepts.md)
> for the one-screen overview and anti-patterns (don't treat JSONL as the
> source of truth; don't `bd import` during normal operation; don't
> reach for third-party Dolt hosting before trying the default).

## Quick Reference

```bash
bd ready              # Find available work
bd show <id>          # View issue details
bd update <id> --claim  # Claim work atomically
bd close <id>         # Complete work
bd dolt push          # Push beads data to remote
```

## Non-Interactive Shell Commands

**ALWAYS use non-interactive flags** with file operations to avoid hanging on confirmation prompts.

Shell commands like `cp`, `mv`, and `rm` may be aliased to include `-i` (interactive) mode on some systems, causing the agent to hang indefinitely waiting for y/n input.

**Use these forms instead:**
```bash
# Force overwrite without prompting
cp -f source dest           # NOT: cp source dest
mv -f source dest           # NOT: mv source dest
rm -f file                  # NOT: rm file

# For recursive operations
rm -rf directory            # NOT: rm -r directory
cp -rf source dest          # NOT: cp -r source dest
```

**Other commands that may prompt:**
- `scp` - use `-o BatchMode=yes` for non-interactive
- `ssh` - use `-o BatchMode=yes` to fail instead of prompting
- `apt-get` - use `-y` flag
- `brew` - use `HOMEBREW_NO_AUTO_UPDATE=1` env var

## Project Dependencies

TIARA is a Cargo workspace. The Tauri application lives in
`apps/tiara-desktop`. Start it there with `npm run desktop` after `npm ci`.
Shared Rust code is split by responsibility.

```
tiara-desktop     Tauri commands and native service adapters
tiara-core        application services and compatible module re-exports
tiara-circuit     documents, native circuit files, connectivity and symbols
tiara-simulation  solvers, external simulator adapter, results and SPICE export
tiara-text        equation parsing, TEQ files, styles and font metadata
tiara-formats     interchange codecs, numeric text and shared file output
tiara-runtime     recovered Delphi object, variant and collection behavior
```

The domain crates have no UI dependency. Simulation depends on circuit;
circuit depends on text and formats. Text, formats and runtime do not depend
on core. Keep this direction; do not add reverse dependencies to retain a test.
Document/parser integration tests belong in circuit, and document/solver tests
belong in simulation. Existing `tiara_core::module` paths remain re-exports.
Build and test from this checkout alone. Use original synthetic
inputs in `tests/fixtures` for regression tests. Keep installation files,
private repositories and extracted resources out of builds and CI.

Workspace-wide: **edition 2024, rust-version 1.100.1, MIT**. Versions are
pinned once in the root `Cargo.toml` under `[workspace.dependencies]` and
referred to as `foo.workspace = true`; add a version in one place only.

### Crates

| Crate | Used by | What for |
| --- | --- | --- |
| `tauri` 2.10.1 | tiara-desktop | Desktop shell, IPC and window coordination. |
| `rfd` 0.17.2 | tiara-desktop | Native open/save dialogs. |
| `csv` 1.4.0 | tiara-format-csv | CSV interchange. |
| `walkdir` 2.5.0 | tiara-core | Walking a model folder. |
| `xmltree` 0.12.0 | tiara-core | Converter catalogue XML. |
| `serde` + `serde_json` 1.0 | both | `.tsm`, preferences, and structured interchange. Native `.tsc` files are binary OBSS circuit containers, not JSON. |
| `glob` 0.3.3 | tiara-core | Finding circuit files. |
| `num-traits` 0.2.19 | tiara-formats | Sample arithmetic in the WAV reader. |

### Simulation engines

The MIT-licensed Rust solver derived from SpiceSharp lives in `crates/tiara-spice`.
See [the library guide](crates/tiara-spice/README.md) for supported analyses,
attribution and cross-checks. Keep it independent of the UI.
`tiara-simulation/src/linear.rs` adapts parsed TIARA circuits to `tiara-spice`
for linear DC, AC and transient analysis. Keep card parsing, report grids,
instrument schedules and result column conventions in `tiara-simulation`.

TIARA's built-in solvers run without an external program. For additional
analyses, `crates/tiara-simulation/src/simulator.rs` can write a SPICE
netlist, run a separately installed compatible CLI and read its output.
Set `TIARA_SPICE` to an executable or its containing folder. The adapter
also checks the application directory and PATH for `rspice`.

Keep RSpice outside TIARA's source tree and packages. Do not add
`rspice-core` as a dependency. Users of a separate executable must check
its terms for their intended use.

### PyO3

[PyO3](https://pyo3.rs/v0.29.2/) is not a dependency.

TIARA would want PyO3 only to gain Python scripting **of its own** — an
interpreter inside the application, which the original has in its macro and
interpreter commands. If that is taken up, it belongs in a crate of its own
rather than in `tiara-core`, which must stay free of a Python runtime.

### How a circuit gets solved

The port solves circuits itself and hands anything beyond its own solvers to
an external simulator. Both paths end in the same `simulator::Table`, so
whatever draws one draws the other.

```
schematic_document   a sheet: parts, wires, and each part's pins
  netlist            what is joined to what, per pin
    spice_netlist    the circuit as SPICE reads it, plus a directive
      dc_solver      .OP, .TRAN, .DC - and diodes and transistors by search
      ac_solver      .AC, in complex admittances
      symbolic       the transfer function in s, and its poles and zeros
      algebra        the same with the component names left standing
      optimizer      one part changed until a node reaches a goal
      simulator      an external engine, for anything the above refuse
  digital_solver     gates settled by logic rather than voltages
  rules_check        the recovered ERC, fed from the netlist
    run_results      a run's table turned into curves to draw
```

Two rules hold throughout and are worth keeping:

- **Anything a solver cannot do is refused by name** — `D1 is beyond the
  built-in solver`, `a transistor`, `TEMP` — and falls through to the
  external simulator. A wrong answer is worse than no answer.
- **Tests work the expected value out rather than recording it.** A divider
  is checked against `1000 * 2.5 / (10 - 2.5)`, a transistor against
  `FORWARD_GAIN` itself, a diode by substituting the answer back into the
  diode equation. Numbers copied from a first run only prove the code still
  does what it did.

### What is read from an installation and never committed

The original's data files are proprietary and stay outside the repository
and outside the crates. The application reads them from the install path at
run time; tests that need them look for `TIARA_TINA_HOME` and skip quietly
when it is unset, so a clean checkout still passes.

```bash
export TIARA_TINA_HOME="C:\Program Files\DesignSoft\Tina 16 - Demo"
cargo test --workspace     # now the library-backed tests run too
```

| File | Read by | For |
| --- | --- | --- |
| every `.DDB` in the install folder (eleven here) | `ddb_device.rs`, `obss.rs`, `symbol_library.rs` | Device symbols and their pins. Find them by scanning for the extension — a hand-written list of them was wrong for a while. **Never commit or embed these.** |
| `Spicelib/*.tld` | `device_catalogue.rs` | The part catalogue. |
| `converters.xml`, optional `converters.ext.xml` | `converter_catalogue.rs` | SMPS converter catalogue and example paths. Read at runtime; never embed or commit installation data. |
| `compregy.tcr` | `component_registry.rs` | Component bar entries. Its icons use TIARA SVGs, not installation bitmaps. |
| `COMPREGE.BMP` | `icon_strip.rs` | Analysis and format tests only; never a runtime UI icon. |
| `TINA*.CHM` | `schematic_editor/help.rs` | Help, which is opened rather than replaced. |
| `Spicelib/*.lib` | `model_library.rs` | SPICE models. **408 of the 674 are encrypted** (`<Encrypted Library>`); those are refused by name, never decrypted. |

Set `TIARA_SPICE` to an external simulator or its directory for optional
external analyses. `TIARA_EXAMPLES` controls the user's example directory
at runtime. Cargo points `TIARA_TEST_FIXTURES` to the public fixtures during
tests. Never substitute installed or extracted resources for those fixtures.

### Fast development builds

Run Cargo from the workspace root. Run frontend scripts in
`apps/tiara-desktop` with Bun when available. The existing npm scripts
and lockfile remain usable. Reuse installed dependencies between edits.

| Purpose | Command | Cargo profile |
| --- | --- | --- |
| Iterate on Rust views | `bun run build:rsx` or `bun run dev` | `dev-inc` inherits incremental dev builds and omits debug info |
| Debug Rust in the browser | `bun run build:rsx:debug` or `bun run dev:debug` | `dev` retains symbols and DWARF through wasm-bindgen |
| Build for distribution | `bun run build` | `release` uses size optimization and LTO |

- Keep the same profile, target directory, toolchain, features and flags
  throughout a batch. Each profile warms its own cache. All three write
  `rsx/pkg/`, so run only one binding generator at a time. Vite reloads
  frontend edits. Rebuild bindings after Rust changes.
- Preserve `target/`, Cargo registry and Git caches, and installed frontend
  dependencies. Avoid routine `cargo clean` and lockfile rewrites. With
  sccache installed, use `export RUSTC_WRAPPER=sccache` in the build shell
  and check `sccache --show-stats`. It can reuse eligible dependency builds.
  Incremental crates and final cdylib linking still rely on Cargo and rustc.
- Use `cargo build --timings` with the relevant package, target and profile
  to find expensive crates. Compare warm builds with one realistic edit.
  Measure linking separately before changing linkers. Keep the WASM linker
  for wasm32. Trial mold only for supported native targets with target-specific
  flags. On macOS, compare experimental Mach-O support against Apple's linker
  and run the resulting tests. Avoid global linker flags across targets.

### Splitting crates to reduce rebuilds

- Extract a cohesive, independently changing control or related control
  family once rendering and behavior have moved to Rust. Check for remaining
  TypeScript controllers, validation, calculations and state transitions.
  A thin host adapter can remain. A Rust view alone does not finish a port.
- Prefer a small public API and one-way dependencies. Group code that changes
  together. Avoid a crate per helper, cross-crate source includes, cycles,
  and broad shared dependencies that invalidate unrelated views.
- Follow `apps/tiara-desktop/rsx/text_options` for a standalone control.
  Register the package in the root workspace and workspace dependencies.
  Inherit workspace metadata and lints. Declare only required dependencies
  and gate browser dependencies on wasm32. Keep host-testable logic accessible
  to native tests and domain crates independent of the UI.
- Depend on `tiara-rsx-bridge` for the shared mount contract. Move the
  existing module registration out of `tiara-rsx`. Add the leaf dependency
  and a retention import in `rsx/bundle`. Keep that final cdylib small.
  Preserve the JS exports, Serde message shapes, slots and event behavior.
- Build twice in the same profile with one leaf edit between runs. Confirm
  that Cargo rebuilds the leaf and the bundle while reusing independent
  controls and the workbench. Check exported bindings and affected UI flows.
  For reference, a warm macOS arm64 `dev-inc` build after editing text color
  conversion compiled only `tiara-rsx-text-options` and `tiara-rsx-bundle`.
  Cargo took 2.71 s and `bun run build:rsx` took 6.45 s including bindings.
  Use the rebuilt package list as the portable check. Timings vary by host.

### Batch changes and validation

For parallel ports, follow `apps/tiara-desktop/AGENTS.md`. Assign disjoint
component folders and give each owner the conversion checklist. The coordinator
owns shared manifests, registrations, bindings and verification. Collect
handoffs before formatting, then integrate and verify the batch together.
Avoid competing Cargo builds in the same target directory.

Use focused package checks during implementation. For a webview batch run
`cargo test -p tiara-rsx` and
`cargo clippy -p 'tiara-rsx*' --target wasm32-unknown-unknown --release -- -D warnings`.
Host checks alone skip wasm32 code. Reuse one fresh binding build across
TypeScript, domain and affected browser tests. Account for prebuild hooks
that regenerate bindings. Group fixes by owner and rerun affected cases
plus any tests interrupted by a failure limit. Record gaps in Beads.

### Quality gates

Run all four gates once for each integrated batch before committing.

```bash
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

During implementation, first use package and test-name filters and run Clippy
for the affected package. Run the full gates once the item is ready to commit.
A cached build does not skip test execution: `cargo test --workspace` still
runs every workspace test. Use `cargo test -p tiara-text` for text-only checks.

Clippy runs with `pedantic`, `nursery`, `unwrap_used` and `expect_used`
enabled workspace-wide, denied as errors.

<!-- BEGIN BEADS INTEGRATION v:1 profile:minimal hash:46cd31e7 -->
## Beads Issue Tracker

This project uses **bd (beads)** for issue tracking. Run `bd prime` to see full workflow context and commands.

### Quick Reference

```bash
bd ready              # Find available work
bd show <id>          # View issue details
bd update <id> --claim  # Claim work
bd close <id>         # Complete work
```

### Rules

- Use `bd` for ALL task tracking — do NOT use TodoWrite, TaskCreate, or markdown TODO lists
- Run `bd prime` for detailed command reference and session close protocol
- Use `bd remember` for persistent knowledge — do NOT use MEMORY.md files

**Architecture in one line:** issues live in a local Dolt DB; sync uses `refs/dolt/data` on your git remote; `.beads/issues.jsonl` is a passive export. See https://github.com/gastownhall/beads/blob/main/docs/core-concepts/sync-concepts.md for details and anti-patterns.

## Agent Context Profiles

The managed Beads block is task-tracking guidance, not permission to override repository, user, or orchestrator instructions.

- **Conservative (default)**: Use `bd` for task tracking. Do not run git commits, git pushes, or Dolt remote sync unless explicitly asked. At handoff, report changed files, validation, and suggested next commands.
- **Minimal**: Keep tool instruction files as pointers to `bd prime`; use the same conservative git policy unless active instructions say otherwise.
- **Team-maintainer**: Only when the repository explicitly opts in, agents may close beads, run quality gates, commit, and push as part of session close. A current "do not commit" or "do not push" instruction still wins.

## Session Completion

This protocol applies when ending a Beads implementation workflow. It is subordinate to explicit user, repository, and orchestrator instructions.

1. **File issues for remaining work** - Create beads for anything that needs follow-up
2. **Run quality gates** (if code changed) - Tests, linters, builds
3. **Update issue status** - Close finished work, update in-progress items
4. **Handle git/sync by active profile**:
   ```bash
   # Conservative/minimal/default: report status and proposed commands; wait for approval.
   git status

   # Team-maintainer opt-in only, unless current instructions forbid it:
   git pull --rebase
   bd dolt push
   git push
   git status
   ```
5. **Hand off** - Summarize changes, validation, issue status, and any blocked sync/commit/push step

**Critical rules:**
- Explicit user or orchestrator instructions override this Beads block.
- Do not commit or push without clear authority from the active profile or the current user request.
- If a required sync or push is blocked, stop and report the exact command and error.
<!-- END BEADS INTEGRATION -->


<!-- BEGIN BEADS CODEX SETUP: generated by bd setup codex -->
## Beads Issue Tracker

Use Beads (`bd`) for durable task tracking in repositories that include it. Use the `beads` skill at `.agents/skills/beads/SKILL.md` (project install) or `~/.agents/skills/beads/SKILL.md` (global install) for Beads workflow guidance, then use the `bd` CLI for issue operations.

### Quick Reference

```bash
bd ready                # Find available work
bd show <id>            # View issue details
bd update <id> --claim  # Claim work
bd close <id>           # Complete work
bd prime                # Refresh Beads context
```

### Rules

- Use `bd` for all task tracking; do not create markdown TODO lists.
- Run `bd prime` when Beads context is missing or stale. Codex 0.129.0+ can load Beads context automatically through native hooks; use `/hooks` to inspect or toggle them.
- Keep persistent project memory in Beads via `bd remember`; do not create ad hoc memory files.

**Architecture in one line:** issues live in a local Dolt DB; sync uses `refs/dolt/data` on your git remote; `.beads/issues.jsonl` is a passive export. See https://github.com/gastownhall/beads/blob/main/docs/core-concepts/sync-concepts.md for details and anti-patterns.
<!-- END BEADS CODEX SETUP -->
