# Regression fixtures

These small, original cases are part of TIARA. They exercise the public
codecs, solvers, schematic editor and desktop adapter. They do not require
an installed component library. Cargo sets `TIARA_TEST_FIXTURES` relative to
the repository root. The application's `TIARA_EXAMPLES` setting is independent.

The checked-in binary circuits are ordinary Git files. Python is only needed
to regenerate them. Run these commands from the repository root.

```sh
python -B tests/fixtures/analog/build.py
python -B tests/fixtures/notes/build.py
python -B tests/fixtures/images/build.py
python -B tests/fixtures/digital/generate.py
python -B tests/fixtures/measurements/build.py
python -B tests/fixtures/meters/generate.py
git diff --exit-code -- tests/fixtures
```

The generators describe component values, connectivity, record versions,
and saved analysis settings. The test-only symbol tables supply geometry
for circuits that need additional terminal layouts. Keep these records
small enough to review alongside the assertions. Use the original generators
or author new cases from the public formats. Keep vendor examples, extracted
images and installed libraries outside this directory.

Run `cargo test --locked --workspace` for the default suite and
`cargo test --locked -p tiara-desktop --features ipc-tests` for the desktop
integration tests. The latter requires the Tauri build prerequisites.
