# `.wskin` requirements (recorded in Phase 1, implemented in Phase 5)

The skin system is a core feature. These are the requirements the architecture must not block. Nothing here is implemented yet.

## 1. Package
- ZIP archive, extension `.wskin`, with a versioned `manifest.json` (`schemaVersion`, name, author, license, minimum app version,
  `requires` list of optional features). An unknown newer `schemaVersion` or an unsupported `requires` entry is refused with a clear message, never half-loaded.
- Plain-text JSON for manifest, theme and layouts (diffable, no binary formats), plus assets. Proposed structure is in the project specification.
- One package skins all three windows; switching skins never recreates windows and never interrupts playback.

## 2. Content
- **Images:** PNG with full alpha, and SVG. **High resolution:** `name.png` plus `name@2x.png` (and optionally `@3x`); the renderer picks by device pixel ratio. SVG is resolution independent.
- **Fonts** bundled in the package (WOFF2 preferred) with declared fallback stacks. **Colors, gradients, textures** defined in `theme.json` and referenced by name.
- **Window frame and title bar** are skin content (the windows are undecorated), including drag regions, close/minimize buttons and, for the Playlist, resize grips.
- **Buttons** with states: normal, hover, pressed, disabled, active/toggled, focused. State art can be separate images or one sprite sheet.
- **Sliders and progress bars** (seek, volume, EQ bands, preamp): track, fill, thumb, optional notches; horizontal or vertical.
- **Typography** for title, artist, time, status, playlist rows (font, size, color, alignment, overflow behavior including scrolling marquee).
- **Visualizations:** spectrum analyzer and oscilloscope as parameterized components (position, size, bar width/gap, colors, gradients, peak caps). Skins supply parameters, never code.
- Shadows and other effects limited to a safe set of declared properties.

## 3. Layout
- Main and Equalizer: fixed 480x180 logical, coordinate-based (x, y, width, height per element).
- Playlist: **resizable**, so absolute coordinates are not enough. Needs anchors (left/right/top/bottom), stretch and tile regions, 9-slice frames and
  backgrounds, a flexible list region whose row template repeats and scrolls, and declared minimum sizes (not below the application minimum of 320x160).
- Skins cannot change window dimensions of the fixed windows, and cannot make the desktop window transparent or non-rectangular.

## 4. Safety (non-negotiable)
- A skin is data. No scripts, no raw CSS, no system commands, no network access. The player turns declared properties into styles through a controlled component set.
- SVG is used only as an image (`<img>`/background), never inlined; the validator rejects scripts, event handlers, external references and `foreignObject`.
- ZIP hardening: reject path traversal and absolute paths, symlinks, duplicate names, and enforce limits on file count, per-file size, total uncompressed size and compression ratio.
- Assets are served from a dedicated custom URI scheme backed by the validated package, with a strict content-security policy. (The current policy, `style-src 'self'`,
  will be extended with exactly that scheme.)
- Strict schema validation with precise error messages (file, path in JSON). Invalid skins are never partially applied; the previous skin or the default stays active.
- Usability guarantees: the validator requires a draggable region and a close control; focus indication and keyboard operation are provided by the host.

## 5. Management
Install, switch, preview, remove, and return to the default skin. The default skin is the reference implementation and exercises every feature.

## 6. Future Skin Editor (not in the initial release)
Decisions to take now so the editor is possible later:
- The JSON schema is the single source of truth and is published as machine-readable JSON Schema, used by both the validator and the editor.
- The skin renderer is a standalone TypeScript module with no dependency on Tauri APIs, so the same code renders in the editor, in previews and in the app.
- The renderer can run from fixture state (fake track, time, spectrum data), so a skin can be previewed without playing audio.
- Reserved, ignored-by-player `editor` metadata in the manifest (grid, guides, tool version).
- A single package writer/reader used by the player and the editor, with identical limits.
- Hot reload hook in the renderer.

## 7. What Phase 1 already respects
Undecorated opaque windows; `data-nodrag` convention for interactive regions; strict CSP; shared frontend modules; a backend that holds all state so a skin switch is purely a view change.
