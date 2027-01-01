---
name: dioxus
license: MIT
description: Build, review, or troubleshoot Dioxus Rust UIs, RSX components, signals, and renderer integration. Use for TSX-to-RSX migration and Dioxus WebAssembly integration with TIARA's Tauri shell.
---

# Dioxus in TIARA

Start with the [Dioxus agent guide](references/guide.md) for concepts and examples.
Paths under `packages/` in these references belong to the upstream Dioxus workspace.
Check the target crate's version and enabled features before applying examples from main.

Start with [overview](references/00-OVERVIEW.md) for the framework structure. Load individual notes as needed.

- For components and reactive state, use [core](references/01-CORE.md), [rsx](references/03-RSX.md), and [signals](references/04-SIGNALS.md).
- For rendering inside a Tauri webview, use [renderers](references/06-RENDERERS.md). Check [cli](references/02-CLI.md), [hotreload](references/07-HOTRELOAD.md), [assets](references/08-ASSETS.md), and [wasm split](references/10-WASM-SPLIT.md) when changing the build.
- For server functions and navigation, use [fullstack](references/05-FULLSTACK.md) and [router](references/09-ROUTER.md).
- For platform extensions and packaging, use [native plugin ffi](references/11-NATIVE-PLUGIN-FFI.md) and [manifest system](references/12-MANIFEST-SYSTEM.md).

When porting a TIARA view, trace its input props, state lifetime, and outbound commands before writing RSX. Reuse shared Serde contracts where available. Keep native services behind the existing bridge. Assign each DOM subtree to one renderer and release subscriptions when its view unmounts. For dockable views, verify state and focus after moving the selected tab between windows.

The bundled guide and architecture notes come from [DioxusLabs/dioxus at c785df4](https://github.com/DioxusLabs/dioxus/tree/c785df4e865c97eaee915e3862eb4de0875ebd01) under the [MIT license](references/LICENSE-MIT).
