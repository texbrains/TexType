// The module layer every window is built on: what a module is, where each one is (its layout), checking a stored
// layout against the window's modules, and moving a module. No React and no DOM here (ModuleLayout.tsx draws it).

/** An edge of the window. Modules on the top and bottom edges form a row, on the left and right a column. */
export type Edge = "top" | "bottom" | "left" | "right";
export const EDGES: readonly Edge[] = ["top", "bottom", "left", "right"];

/** Modules on an edge are packed from its start (left or top) or from its end (right or bottom). */
export type Half = "start" | "end";

export interface ModuleSpec {
  id: string;
  /**
   * tool: a group of controls; panel: a large module (the symbol panel), between the edge's tools and the window's
   * edge. Both go on any edge, at most one panel per edge.
   */
  kind: "tool" | "panel";
  /** False for what the window cannot work without (Insert, the layout button): it cannot be put in the tray. */
  removable: boolean;
  /** Its default place; the modules of one edge's half are ordered by `order`. */
  place: { edge: Edge; half: Half; order: number };
}

export interface EdgeModules {
  start: string[];
  end: string[];
}

/** Where every module is: on an edge (in order) or removed. Kept in the settings file (core/settings `layouts`). */
export interface WindowLayout {
  top: EdgeModules;
  bottom: EdgeModules;
  left: EdgeModules;
  right: EdgeModules;
  removed: string[];
}

/** Where a dragged module goes: before a module of an edge's half (null: at the half's end), or into the tray. */
export type LayoutTarget = { edge: Edge; half: Half; before: string | null } | { removed: true };

export const horizontalEdge = (edge: Edge) => edge === "top" || edge === "bottom";

const emptyLayout = (): WindowLayout => ({
  top: { start: [], end: [] },
  bottom: { start: [], end: [] },
  left: { start: [], end: [] },
  right: { start: [], end: [] },
  removed: [],
});

/** Puts a module at its default place, after the modules there that come before it by default. */
function placeAtDefault(layout: WindowLayout, spec: ModuleSpec, specs: readonly ModuleSpec[]) {
  const list = layout[spec.place.edge][spec.place.half];
  const orderOf = (id: string) => {
    const other = specs.find((s) => s.id === id);
    return other && other.place.edge === spec.place.edge && other.place.half === spec.place.half
      ? other.place.order
      : Number.NEGATIVE_INFINITY;
  };
  const index = list.findIndex((id) => orderOf(id) > spec.place.order);
  list.splice(index < 0 ? list.length : index, 0, spec.id);
}

export function defaultLayout(specs: readonly ModuleSpec[]): WindowLayout {
  const layout = emptyLayout();
  for (const spec of specs) placeAtDefault(layout, spec, specs);
  return layout;
}

const ids = (value: unknown): string[] =>
  Array.isArray(value) ? value.filter((id): id is string => typeof id === "string") : [];

/**
 * A stored layout made to fit the window's modules: ids the window does not know, repeated ids and modules on an edge
 * they cannot be on are dropped; a module that cannot be removed but is, and a module the layout does not name (new
 * since it was stored), go to their default place. Anything unreadable is the default layout.
 */
export function normalizeLayout(stored: unknown, specs: readonly ModuleSpec[]): WindowLayout {
  if (!stored || typeof stored !== "object") return defaultLayout(specs);
  const source = stored as Record<string, unknown>;
  const layout = emptyLayout();
  const seen = new Set<string>();
  const specOf = new Map(specs.map((spec) => [spec.id, spec]));
  const take = (id: string, allowed: (spec: ModuleSpec) => boolean) => {
    const spec = specOf.get(id);
    if (!spec || seen.has(id) || !allowed(spec)) return false;
    seen.add(id);
    return true;
  };
  const hasPanel = (edge: Edge) =>
    [...layout[edge].start, ...layout[edge].end].some((id) => specOf.get(id)?.kind === "panel");
  for (const edge of EDGES) {
    const modules = (source[edge] ?? {}) as Record<string, unknown>;
    for (const half of ["start", "end"] as const) {
      for (const id of ids(modules?.[half])) {
        if (take(id, (spec) => spec.kind === "tool" || !hasPanel(edge))) layout[edge][half].push(id);
      }
    }
  }
  layout.removed = ids(source.removed).filter((id) => take(id, (spec) => spec.removable));
  for (const spec of specs) if (!seen.has(spec.id)) placeAtDefault(layout, spec, specs);
  return layout;
}

/** Where a module is now: its edge and half, or removed. */
export function placeOf(layout: WindowLayout, id: string): { edge: Edge; half: Half } | "removed" | null {
  if (layout.removed.includes(id)) return "removed";
  for (const edge of EDGES) {
    for (const half of ["start", "end"] as const) if (layout[edge][half].includes(id)) return { edge, half };
  }
  return null;
}

/** The panel on an edge, if any. */
export function panelOn(layout: WindowLayout, specs: readonly ModuleSpec[], edge: Edge): string | null {
  const isPanel = (id: string) => specs.find((spec) => spec.id === id)?.kind === "panel";
  return [...layout[edge].start, ...layout[edge].end].find(isPanel) ?? null;
}

/** The layout with one module moved; the same layout when the move is not allowed. */
export function moveModule(
  layout: WindowLayout,
  specs: readonly ModuleSpec[],
  id: string,
  target: LayoutTarget,
): WindowLayout {
  const spec = specs.find((s) => s.id === id);
  if (!spec) return layout;
  if ("removed" in target) {
    if (!spec.removable) return layout;
  } else if (spec.kind === "panel") {
    const there = panelOn(layout, specs, target.edge);
    if (there && there !== id) return layout;
  }
  const next: WindowLayout = {
    top: { start: [...layout.top.start], end: [...layout.top.end] },
    bottom: { start: [...layout.bottom.start], end: [...layout.bottom.end] },
    left: { start: [...layout.left.start], end: [...layout.left.end] },
    right: { start: [...layout.right.start], end: [...layout.right.end] },
    removed: layout.removed.filter((other) => other !== id),
  };
  for (const edge of EDGES) {
    next[edge].start = next[edge].start.filter((other) => other !== id);
    next[edge].end = next[edge].end.filter((other) => other !== id);
  }
  if ("removed" in target) {
    next.removed.push(id);
    return next;
  }
  const list = next[target.edge][target.half];
  const index = target.before === null ? -1 : list.indexOf(target.before);
  list.splice(index < 0 ? list.length : index, 0, id);
  return next;
}

export const sameLayout = (a: WindowLayout, b: WindowLayout) => JSON.stringify(a) === JSON.stringify(b);
