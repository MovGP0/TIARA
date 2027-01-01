# TypeScript to Dioxus migration checklist

For parallel migration batches, the coordinator gives each agent a queue of
related components and this checklist. Each component has one owner. Convert
one component at a time, continuing through the queue without waiting for
verification. The coordinator verifies the whole batch together. Root
repository guidance still applies.

## Conversion agent

- [ ] Edit only assigned components and their thin TypeScript adapters. Keep
  instruments in `rsx/instruments/<instrument>/`. Request shared changes from
  the coordinator, including registrations in `rsx/src/lib.rs`.
- [ ] Move rendering, derived values and local interaction state into Rust.
  Remove replaced TS logic. Keep browser and native calls in the adapter
  where required. Never edit generated bindings in `rsx/pkg`.
- [ ] Match the adapter's field names, optional values, units and enum tags
  with Serde. Wire each nested view and event handler to its parent. Use
  typed messages ending in Command, Event, Query or Response.
  Remember that JSON.stringify omits undefined fields. Preserve defaults
  for partial snapshots such as an absent help flag or an empty search.
- [ ] Preserve labels, selectors, slots, disabled states and keyboard behavior.
  Use quoted SVG attributes such as `"aria-hidden"` where required. Keep
  focus available during asynchronous mounting. Keep browser-only futures
  local and DOM types behind the WASM boundary.
- [ ] Keep drafts stable across updates. Reset them when the edited item
  changes. Preserve pending edits until the corresponding acknowledgement.
- [ ] Split long renderers into helpers before 100 lines. Group related
  arguments before exceeding seven. Put multiple parameters, arguments
  and RSX attributes on separate lines. Choose descriptive names and
  enums for mutually exclusive states.
- [ ] Borrow instead of cloning unnecessarily. Use narrow visibility,
  const helpers where possible, Option combinators and numeric methods
  like midpoint or mul_add where their rounding suits the calculation.
  Preserve existing wire names with Serde when renaming fields.
  Pass slices directly instead of borrowing temporary vectors. Qualify
  local enum imports when a Dioxus prelude name could collide.
- [ ] Use a specific enum name such as `MonitorCommand` with variants like
  `ConnectCommand` to avoid repeating the full enum name. Keep field names
  distinct from type names. Avoid deriving unnecessary generic bounds.
- [ ] Preserve numeric rounding at halfway values. Reuse shared quantity
  formatting for instrument readings. Space assignments like `open = !open`
  inside RSX, where rustfmt does not format event handlers.
- [ ] Hand off changed paths, registrations needed and any behavior gaps.
  Do not run builds, tests, lint, formatting, diff checks, binding generation
  or other verification. Do not change tracking status or commit.

## Coordinator

- [ ] Wait for agent handoffs before formatting or compiling. A module file
  may exist while its owner is still writing it. Integrate shared
  registrations and host test modules. Format the batch
  before building. Regenerate WASM bindings before checking TypeScript.
- [ ] Run repository gates, host RSX tests, strict WASM Clippy, domain tests
  and affected browser suites centrally. Share build outputs across suites.
- [ ] Route component fixes to their owners with diagnostics. Batch rechecks
  and record outcomes in Beads, separating existing failures from regressions.
