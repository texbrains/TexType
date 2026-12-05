// Sessions recorded from the TypeScript editing core on every formula of the picture corpus, for the Rust port's replay
// (core/editing, tests/replay.rs): Right and Left walks, Tab and Shift+Tab walks, Home/End and Up/Down from every stop,
// Shift+Right and Shift+Left walks, and clicks, double clicks and triple clicks on a grid of points over the formula.
// After every step the selection (anchor, position) and the caret's level. The kernel's own editing model is driven, as
// the editor's field drives it. Run from the repository root (after editor-geometry.mjs built the kernel bundle):
//   node tools/typeset-compare/editing-record.mjs  ->  target/typeset-compare/editing.jsonl
// Only for the move of the editor to Rust; removed with the TypeScript editor.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath, pathToFileURL } from "node:url";

const root = fileURLToPath(new URL("../../", import.meta.url));
// the kernel's editor element is defined when its module loads; Node has no DOM, so a bare class stands in
globalThis.HTMLElement ??= class {};
const kernel = await import(pathToFileURL(`${root}node_modules/.cache/typeset-compare/geometry.mjs`).href);
kernel.installTexLayout();
const core = kernel.kernelEditingCore;
await kernel.formulaLayoutReady("katex");

const TEN_PT = 10 * 65536;
const FONT_PX = 24;
const SCALE = 1.5;
const GRID = [12, 6];

function fieldOf(source) {
  const body = kernel.parseLatex(source);
  const rootAtom = body.length === 1 && body[0].isRoot ? body[0] : new kernel.Atom({ type: "root", mode: "math", body });
  const field = {
    contentEditable: true, userSelect: "text", dirty: false, hasEditablePrompts: false, host: null,
    options: { defaultMode: "math" }, onSelectionDidChange() {}, stopCoalescingUndo() {}, switchMode(mode) { field.model.mode = mode; },
  };
  field.model = new kernel._Model(field, "math", rootAtom);
  field.model.announce = () => {};
  kernel.kernelLayoutEngine.renderMathfield(field);
  return field;
}

const state = (field) => {
  const m = field.model;
  const held = field.kernelCaretLevel;
  return [m.anchor, m.position, held && held.offset === m.position ? held.level : 0];
};

/** Press a key until the state stops changing (at most `limit` presses); the states after each press. */
function walk(field, press, limit) {
  const out = [];
  let last = JSON.stringify(state(field));
  for (let i = 0; i < limit; i++) {
    press();
    const s = state(field);
    const key = JSON.stringify(s);
    if (key === last) break;
    out.push(s);
    last = key;
  }
  return out;
}

const sources = readFileSync(`${root}testing/corpus/tex-layout/svg-extra-cm.jsonl`, "utf8")
  .trim().split("\n").map((l) => JSON.parse(l)).filter((r) => r.source).map((r) => r.source);
const lines = [];
for (const source of [...new Set(sources)]) {
  kernel.withFormulaLayoutFonts({ letter: "katex", chinese: "system" }, () => {
    let field;
    try {
      field = fieldOf(source);
    } catch (error) {
      return;
    }
    const m = field.model;
    const g = field.kernelGeometry;
    const stops = core.allowedStops(m);
    if (!stops.length) return;
    const limit = 4 * (m.lastOffset + 2);
    const start = () => core.goToStop(m, stops[0]);
    const end = () => core.goToStop(m, stops[stops.length - 1]);
    const record = { source, offsets: m.lastOffset + 1, stops };
    start();
    record.right = walk(field, () => core.moveHorizontal(m, 1), limit);
    end();
    record.left = walk(field, () => core.moveHorizontal(m, -1), limit);
    start();
    record.tab = walk(field, () => core.tab(m, 1, "numerator-denominator", { addRowAfter: () => false }), limit);
    end();
    record.shiftTab = walk(field, () => core.tab(m, -1, "numerator-denominator", { addRowAfter: () => false }), limit);
    start();
    record.extendRight = walk(field, () => core.extend(m, 1), limit);
    end();
    record.extendLeft = walk(field, () => core.extend(m, -1), limit);
    record.from = stops.map((stop) => {
      const at = (f) => {
        core.goToStop(m, stop);
        f();
        return state(field);
      };
      return {
        stop,
        up: at(() => core.vertical(m, -1, "numerator-denominator")),
        down: at(() => core.vertical(m, 1, "numerator-denominator")),
        home: at(() => core.moveToSlotEdge(m, -1, true)),
        end: at(() => core.moveToSlotEdge(m, 1, true)),
        shiftUp: at(() => core.vertical(m, -1, "numerator-denominator", true)),
        shiftDown: at(() => core.vertical(m, 1, "numerator-denominator", true)),
      };
    });
    // the formula in page pixels: its reference point at (0, height), the row its box
    const px = FONT_PX / TEN_PT;
    const frame = { left: 0, baselineTop: g.height * px, pxPerSp: px, bandTop: 0, bandBottom: (g.height + g.depth) * px, scale: SCALE, fontPx: FONT_PX };
    const view = {
      model: m, geometry: g, band: { top: frame.bandTop, bottom: frame.bandBottom }, scale: SCALE, fontPx: FONT_PX,
      toPage: (b) => ({ left: b.x0 * px, right: b.x1 * px, top: frame.baselineTop + b.y0 * px, bottom: frame.baselineTop + b.y1 * px }),
    };
    const width = (g.width + g.right) * px;
    const height = frame.bandBottom;
    record.frame = frame;
    record.clicks = [];
    for (let i = 0; i <= GRID[0]; i++) {
      for (let j = 0; j <= GRID[1]; j++) {
        const x = -4 + ((width + 8) * i) / GRID[0];
        const y = -2 + ((height + 4) * j) / GRID[1];
        const stop = kernel.rectHitTest(view, x, y);
        const point = { x: x / px, y: (y - frame.baselineTop) / px };
        core.goToStop(m, stops[0]);
        const item = kernel.itemAt(m, g, point);
        let double = null;
        if (item) {
          kernel.selectItem(m, item);
          double = state(field);
        }
        let triple = null;
        if (stop !== null) {
          core.goToStop(m, stops[0]);
          kernel.selectSlot(m, stop);
          triple = state(field);
        }
        record.clicks.push([x, y, stop, double, triple]);
      }
    }
    lines.push(JSON.stringify(record));
  });
}
mkdirSync(`${root}target/typeset-compare`, { recursive: true });
writeFileSync(`${root}target/typeset-compare/editing.jsonl`, lines.join("\n") + "\n");
console.log(`${lines.length} formulas recorded`);
