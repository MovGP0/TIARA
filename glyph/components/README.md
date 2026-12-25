# Component icons

These 253 SVG files are original TIARA artwork under the repository's MIT
license. They cover all 270 button entries in the checked TINA 16 Demo registry.
Each SVG keeps its SPDX MIT comment and declares the Dublin Core license
attribute `dct:license="https://github.com/MovGP0/TIARA/blob/main/LICENSE"`
with `xmlns:dct="http://purl.org/dc/terms/"`.
Repeated buttons use the same file. The bitmap strip has 252 tiles; the number
of tiles is not the number of registry IDs.

The drawings use conventional circuit symbols, simple device outlines, and
short labels for integrated circuits. They are drawn on a 32-unit grid with
rounded 1.6-unit strokes. Letters are paths, so the icons need no fonts. There
are no embedded bitmaps, external resources, or installation files. The SVG
background is transparent. The editor applies the theme text color to the
icons so they remain visible in light, dark, and custom themes.

Open [index.html](index.html) to search the complete set and inspect each icon
at its 29-pixel toolbar size on light and dark backgrounds.

## Editing

Edit the SVG files directly. Keep the 32-unit view box, transparent background,
license metadata and stroke style. Check the preview on both backgrounds.
When adding an icon, update its entry in the manifest and preview.

`manifest.json` maps each registry ID to its filename and design family. Normal
registry IDs are unchanged. Other characters use uppercase UTF-8 percent
encoding, for example `EEPROM/ROM` maps to `EEPROM%2FROM.svg`. Spaces remain
spaces. This keeps each icon in one file on Windows.

## Use and package

The Tauri [component browser](../../apps/tiara-desktop/src/ComponentBrowser.tsx)
imports the SVGs by registry ID at build time. Keep this folder in place and
run `npm run build` from `apps/tiara-desktop` to rebuild packaged assets.
Check the icons on both supported backgrounds after editing.
