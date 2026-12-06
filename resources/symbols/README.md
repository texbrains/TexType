# Symbol and template catalogues

**Owns**

- the symbol library and formula templates as data, one catalogue for the main app and the add-in editor
- `toolbar-tabs.json`: what each tab of the symbol panel shows, in its order (ids of the command table's catalogue
  rows, `core/typeset/src/commands/catalogue/`)
- `command-frequency.json` (how often a command is used, for ranking) and `completion-previews.json` (the sample
  formula of a bare command in the candidate list)

**Limits**

- data only, no code; how completion ranks is `core/editing`'s

First version of this code: see `docs/SOURCES.md`.
