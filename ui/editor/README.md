# The formula editor

**Owns**

- the editor as the user sees it: toolbar, symbol and template panels, source view, style controls
- languages and the shared controls (`src/controls`: Button, Box, MenuItem and the one icon family)
- its look, in layers (rules S12, S13): `src/styles/tokens.css` (the palette, then the roles components read),
  `src/styles/base.css` (elements), the shared controls, and one `*.module.css` beside each component
- one editor for both uses: inside the main window and opened for one formula of an add-in
- the module layer every window is built on (`src/layout`): each control a module the user can move to any edge,
  remove and bring back; the layout is kept through the app in the settings file

**Limits**

- no document logic: it returns a formula, the add-in decides what to do with it
- uses `kernel` only

First version of this code: see `docs/SOURCES.md`.
