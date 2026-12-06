# Symbol and template catalogues

**Owns**

- the symbol library and formula templates as data, one catalogue for the main app and the add-in editor
- `command-catalogue.json`: every command the editor's toolbar shows and inserts, the candidates offer and the LaTeX
  source view completes and colours, with its toolbar tab (`category`), template (`latex`), preview and names;
  generated from the command table's rows (`core/typeset/src/commands/catalogue/`, `TYPESET_CATALOGUE_WRITE=1 cargo
  test -p typeset --test catalogue`), never edited by hand
- `toolbar-tabs.json`: what each toolbar tab shows, in its order (ids of catalogue rows)
- `command-frequency.json` (how often a command is used, for ranking) and `completion-previews.json` (the sample
  formula of a bare command in the candidate list)

**Limits**

- data only, no code; how completion ranks is `core/editing`'s (and `ui/kernel`'s until the editor moves)

First version of this code: see `docs/SOURCES.md`.
