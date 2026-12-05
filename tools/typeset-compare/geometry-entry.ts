// What tools/typeset-compare/editor-geometry.mjs and editing-record.mjs use of the kernel (bundled for Node by Vite): the app's layout
// engine and editing core, the parser and the atom class.
export { installTexLayout, formulaLayoutReady, withFormulaLayoutFonts } from "../../ui/kernel/src/render/layout-runtime.ts";
export { kernelLayoutEngine } from "../../ui/kernel/src/kernel/editor-mathfield/kernel-hooks.ts";
export { parseLatex } from "../../ui/kernel/src/kernel/core/parser.ts";
export { Atom } from "../../ui/kernel/src/kernel/core/atom-class.ts";
// (the kernel's modes and commands register themselves when this module loads)
export { convertLatexToSvg } from "../../ui/kernel/src/kernel/public/mathlive-ssr.ts";
// the editing model and the editing core, for tools/typeset-compare/editing-record.mjs
export { _Model } from "../../ui/kernel/src/kernel/editor-model/model-private.ts";
export { kernelEditingCore } from "../../ui/kernel/src/render/layout-runtime.ts";
export { rectHitTest } from "../../ui/kernel/src/rectHit.ts";
export { itemAt } from "../../ui/kernel/src/pointer.ts";
export { selectItem, selectSlot } from "../../ui/kernel/src/selection.ts";
