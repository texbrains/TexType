# mathcraft

TexType's OCR engine: the MathCraft OCR models (MathCraft-Models v2.0.0, int8) on ONNX Runtime, with the pipeline
ported from `mathcraft_ocr` 0.3.4 (commit 046063f) and its own rules, plus the `service` layer the app uses. It is
VisualTeX's engine (`apps/shared/visualtex-ocr` at 7a7a5d43, 2026-12-04), kept as written there (`rustfmt.toml`, the
lint list in `src/lib.rs`) so fixes can be carried both ways. Changed for TexType: the names, the model pack's name, and
the download (below). One algorithm for every capture: the mixed reading (`Engine::recognize_mixed`).

## Modules

The mixed reading is `src/pipeline/`, one module per stage, run in order by `pipeline/mod.rs`:

| Stage | Module |
|---|---|
| 1 prepare (two polarities in one capture, image preparation, cut-off edge text cleared); 2 detect formulas; 7 layout | `pipeline/mod.rs` |
| 3 one display formula or a page; display lines | `pipeline/display.rs` |
| 4 a one-display capture read whole, its equation number as `\tag{..}` | `pipeline/whole.rs` |
| 5 the page's formula boxes, Chinese runs inside them as `\text{}` | `pipeline/formulas.rs`, `pipeline/chinese.rs` |
| 6 text lines around the formulas | `pipeline/text.rs` |
| 7 the page as paragraphs and rows | `page.rs` |

Algorithms the stages call: `rows`, `formula_lines`, `cjk`, `equation_numbers`, `rules`, `layout`, `latex`. Models:
`formula_det`, `formula_rec`, `text_det`, `text_rec`, `tokenizer`; `models` (manifest, verification), `runtime` (ORT
environment and sessions), `resize`, `image_io`, `imgops`, `polarity`, `ink`.

## Features

The app uses `load-dynamic`, `service`, `download`, and on Windows `directml` (the Mac runs on the CPU: Core ML reads
the int8 recognisers wrongly and slower, measured 2026-11-30). `download-binaries` is for development only. ort is
pinned to `=2.0.0-rc.15`; the package ships Microsoft's ONNX Runtime 1.24.4, DirectML build (`tools/package.mjs`).

## Models

Not in the installer. `service::download_models` fetches the four model zips of the MathCraft-Models v2.0.0 release
(each pinned by size and SHA-256 in `models.rs`) and installs them; `service::install_pack` installs a model pack file
(`TexType-OCR-MathCraft-int8-v1.zip`: `pack.json` and the four model folders). Both check every file against the
manifest. The app keeps them in `<local app data>/<identifier>/ocr-models/mathcraft-int8` (app/src/recognition.rs).

## Tests

`cargo test -p mathcraft`: the unit tests and the stored results of the golden set (`tests/data/golden-mixed`). The
quality benches stay in VisualTeX's OCR bench workspace.
