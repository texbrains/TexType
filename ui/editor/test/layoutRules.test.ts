// The module layer's layout rules: the default layout, a stored layout checked against the window's modules, moves.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defaultLayout, moveModule, normalizeLayout, type ModuleSpec } from "../src/layout/layoutRules.ts";

const specs: ModuleSpec[] = [
  { id: "layout", kind: "tool", removable: false, place: { edge: "bottom", half: "start", order: 0 } },
  { id: "size", kind: "tool", removable: true, place: { edge: "bottom", half: "start", order: 10 } },
  { id: "format", kind: "tool", removable: true, place: { edge: "bottom", half: "start", order: 30 } },
  { id: "history", kind: "tool", removable: true, place: { edge: "bottom", half: "end", order: 10 } },
  { id: "actions", kind: "tool", removable: false, place: { edge: "bottom", half: "end", order: 20 } },
  { id: "symbols", kind: "panel", removable: true, place: { edge: "right", half: "start", order: 0 } },
];

test("the default layout follows each module's place and order", () => {
  const layout = defaultLayout(specs);
  assert.deepEqual(layout.bottom, { start: ["layout", "size", "format"], end: ["history", "actions"] });
  assert.deepEqual(layout.right, { start: ["symbols"], end: [] });
  assert.deepEqual(layout.removed, []);
});

test("a stored layout drops what the window does not know and places what it lacks", () => {
  const layout = normalizeLayout(
    {
      left: { start: ["format", "gone", "format", "symbols"], end: ["history"] },
      top: { start: ["symbols"] },
      removed: ["actions", "size"],
    },
    specs,
  );
  // a repeated id: its first place wins (edges are read top, bottom, left, right)
  assert.deepEqual(layout.left, { start: ["format"], end: ["history"] });
  assert.deepEqual(layout.top, { start: ["symbols"], end: [] });
  assert.deepEqual(layout.removed, ["size"]);
  // the layout button was not named and Insert cannot be removed: both are back at their default place
  assert.deepEqual(layout.bottom, { start: ["layout"], end: ["actions"] });
  assert.deepEqual(normalizeLayout("damaged", specs), defaultLayout(specs));
});

test("a module moves to an edge's half, before a module or at its end, or into the tray", () => {
  const start = defaultLayout(specs);
  const left = moveModule(start, specs, "format", { edge: "left", half: "start", before: null });
  assert.deepEqual(left.left.start, ["format"]);
  assert.deepEqual(left.bottom.start, ["layout", "size"]);
  const before = moveModule(left, specs, "history", { edge: "left", half: "start", before: "format" });
  assert.deepEqual(before.left.start, ["history", "format"]);
  const removed = moveModule(before, specs, "size", { removed: true });
  assert.deepEqual(removed.removed, ["size"]);
  const back = moveModule(removed, specs, "size", { edge: "bottom", half: "end", before: "actions" });
  assert.deepEqual(back.bottom.end, ["size", "actions"]);
  assert.deepEqual(back.removed, []);
});

test("a panel goes on any edge, one panel per edge", () => {
  const start = defaultLayout(specs);
  const bottom = moveModule(start, specs, "symbols", { edge: "bottom", half: "start", before: null });
  assert.deepEqual(bottom.bottom.start, ["layout", "size", "format", "symbols"]);
  assert.deepEqual(bottom.right.start, []);
  const twoPanels: ModuleSpec[] = [
    ...specs,
    { id: "tiles", kind: "panel", removable: true, place: { edge: "left", half: "start", order: 0 } },
  ];
  const both = defaultLayout(twoPanels);
  assert.equal(moveModule(both, twoPanels, "tiles", { edge: "right", half: "start", before: null }), both);
  // a stored layout with two panels on one edge keeps the first; the other goes to its default place
  const stored = normalizeLayout({ right: { start: ["symbols", "tiles"] } }, twoPanels);
  assert.deepEqual(stored.right.start, ["symbols"]);
  assert.deepEqual(stored.left.start, ["tiles"]);
});

test("moves a module cannot make are refused", () => {
  const start = defaultLayout(specs);
  assert.equal(moveModule(start, specs, "actions", { removed: true }), start);
  assert.equal(moveModule(start, specs, "unknown", { removed: true }), start);
});
