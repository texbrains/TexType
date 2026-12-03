// The module layer drawn: a window's modules on its four edges around the centre, the layout button, and editing the
// layout. On each edge, from the centre outward: the divider that sizes the edge's panel (when it has one), the edge's
// tools (a row on the top and bottom, a narrow column on the left and right) and its panel; tools and panel on one
// edge form one dock. The layout button turns editing on and off (Escape also ends it); while editing, every module
// is dragged as a whole to any place on any edge, into the tray to remove it and out of the tray to bring it back;
// the tray's reset button restores the default layout.
// The rules (defaults, checking a stored layout, moves) are layoutRules.ts; the layout is kept through `store`.
import {
  useEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type PointerEvent as ReactPointerEvent,
  type ReactNode,
} from "react";
import { Button } from "../controls/Button";
import { Box, boxClassName } from "../controls/Box";
import { LayoutIcon, ResetIcon, TrashIcon } from "../controls/icons";
import {
  EDGES,
  defaultLayout,
  horizontalEdge,
  moveModule,
  normalizeLayout,
  panelOn,
  sameLayout,
  type Edge,
  type LayoutTarget,
  type ModuleSpec,
  type WindowLayout,
} from "./layoutRules";
import styles from "./ModuleLayout.module.css";

export type Orientation = "horizontal" | "vertical";

export interface LayoutModule {
  spec: ModuleSpec;
  /** Its name: it labels the module, and the tray shows it for a removed panel. */
  label: string;
  /** The module in a row (top and bottom edges, the tray) or a column (left and right edges). */
  render(orientation: Orientation): ReactNode;
}

/** Where the window's layout is kept (the settings file, through the app); null is the default layout. */
export interface LayoutStore {
  read(): Promise<unknown>;
  write(layout: WindowLayout | null): Promise<void>;
}

export const LAYOUT_BUTTON = "layout";

/** A window's layout: read from its store, fitted to its modules (the layout button included), saved on change. */
export function useWindowLayout(
  modules: readonly LayoutModule[],
  layoutButtonPlace: ModuleSpec["place"],
  store?: LayoutStore,
) {
  const specs = useMemo<ModuleSpec[]>(
    () => [{ id: LAYOUT_BUTTON, kind: "tool", removable: false, place: layoutButtonPlace }, ...modules.map((m) => m.spec)],
    [modules, layoutButtonPlace],
  );
  const specKey = specs.map((spec) => `${spec.id}:${spec.kind}`).join(" ");
  const [stored, setStored] = useState<WindowLayout | null>(null);
  const layout = useMemo(() => normalizeLayout(stored, specs), [stored, specKey]); // eslint-disable-line react-hooks/exhaustive-deps
  const latest = useRef({ specs, layout });
  latest.current = { specs, layout };

  useEffect(() => {
    if (!store) return;
    let current = true;
    store
      .read()
      .then((value) => {
        if (current && value) setStored(normalizeLayout(value, latest.current.specs));
      })
      .catch(() => {
        // an unreadable layout leaves the default one
      });
    return () => {
      current = false;
    };
  }, [store]);

  const save = (next: WindowLayout) => {
    if (sameLayout(next, latest.current.layout)) return;
    setStored(next);
    const isDefault = sameLayout(next, defaultLayout(latest.current.specs));
    store?.write(isDefault ? null : next).catch(() => {
      // not kept: the layout holds until the window closes
    });
  };

  const edgeOf = (id: string): Edge | null =>
    EDGES.find((edge) => layout[edge].start.includes(id) || layout[edge].end.includes(id)) ?? null;

  return { specs, layout, save, edgeOf, latest };
}

export type WindowLayoutState = ReturnType<typeof useWindowLayout>;

/**
 * A panel shown for a while on one edge, not a module (the LaTeX source): in the edge's panel place, in place of the
 * edge's panel at that panel's size, else at a size of its own. Not shown while the layout is edited.
 */
export interface TransientPanel {
  edge: Edge;
  id: string;
  label: string;
  node: ReactNode;
  /** its size when it has a place of its own, across the edge (height on the top and bottom, width on the sides) */
  initialSize: Record<Orientation, number>;
}

interface Props {
  modules: readonly LayoutModule[];
  state: WindowLayoutState;
  transient?: TransientPanel | null;
  isEn: boolean;
  /** The window's centre (the formula rows). */
  children: ReactNode;
}

// how far a module is pulled before it is dragged (less is a click: on the layout button, it ends editing)
const DRAG_THRESHOLD = 4;
// a panel's size across its edge: its width on the left and right, its height on the top and bottom
const PANEL_SIZE = {
  vertical: { initial: 252, min: 200, centreReserve: 300 },
  horizontal: { initial: 170, min: 80, centreReserve: 140 },
} as const;
// an empty edge's band while dragging, and a strip's thickness
const BAND = 40;

type Rect = { left: number; top: number; width: number; height: number };
/** While a module is dragged: where it would go, and what shows it (a highlighted area and an insertion line). */
interface Drag {
  id: string;
  target: LayoutTarget | null;
  zone: Rect | null;
  line: Rect | null;
}

const inside = (rect: DOMRect, x: number, y: number) =>
  rect.width > 0 && rect.height > 0 && x >= rect.left && x <= rect.right && y >= rect.top && y <= rect.bottom;

export function ModuleLayout({ modules, state, transient = null, isEn, children }: Props) {
  const { specs, layout, save, latest } = state;
  const [editing, setEditing] = useState(false);
  const [drag, setDrag] = useState<Drag | null>(null);
  // the panels' sizes, by panel and orientation (a panel moved to another edge keeps each size)
  const [panelSizes, setPanelSizes] = useState<Record<string, number>>({});
  const rootRef = useRef<HTMLDivElement>(null);
  const centreRef = useRef<HTMLDivElement>(null);
  const trayRef = useRef<HTMLDivElement>(null);
  const dockRefs = useRef<Partial<Record<Edge, HTMLDivElement | null>>>({});
  const stripRefs = useRef<Partial<Record<Edge, HTMLDivElement | null>>>({});
  const panelRefs = useRef<Partial<Record<Edge, HTMLDivElement | null>>>({});
  const cleanupRef = useRef<(() => void) | null>(null);
  const sizesRef = useRef(panelSizes);
  sizesRef.current = panelSizes;

  const entryOf = useMemo(() => new Map(modules.map((m) => [m.spec.id, m])), [modules]);
  const specOf = (id: string) => specs.find((spec) => spec.id === id);
  const isDefault = sameLayout(layout, defaultLayout(specs));

  useEffect(() => () => cleanupRef.current?.(), []);

  // Escape ends editing (a drag in progress takes it first)
  useEffect(() => {
    if (!editing) return;
    const end = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || cleanupRef.current) return;
      event.preventDefault();
      event.stopPropagation();
      setEditing(false);
    };
    document.addEventListener("keydown", end, true);
    return () => document.removeEventListener("keydown", end, true);
  }, [editing]);

  const orientationOf = (edge: Edge): Orientation => (horizontalEdge(edge) ? "horizontal" : "vertical");
  const sizeKey = (id: string, edge: Edge) => `${id}:${orientationOf(edge)}`;
  const panelSize = (id: string, edge: Edge) =>
    sizesRef.current[sizeKey(id, edge)] ??
    (id === transient?.id ? transient.initialSize[orientationOf(edge)] : PANEL_SIZE[orientationOf(edge)].initial);
  const panelLimit = (edge: Edge) => {
    const root = rootRef.current?.getBoundingClientRect();
    const size = PANEL_SIZE[orientationOf(edge)];
    const total = horizontalEdge(edge) ? root?.height ?? 600 : root?.width ?? 1200;
    return Math.max(size.min, total - size.centreReserve);
  };
  const setPanelSize = (id: string, edge: Edge, value: number) => {
    const size = Math.min(panelLimit(edge), Math.max(PANEL_SIZE[orientationOf(edge)].min, value));
    setPanelSizes((sizes) => ({ ...sizes, [sizeKey(id, edge)]: size }));
  };

  /** The edge a point is on: the dock it is over, else the nearest window edge. */
  const edgeAt = (root: DOMRect, x: number, y: number): Edge => {
    const over = EDGES.find((edge) => {
      const dock = dockRefs.current[edge]?.getBoundingClientRect();
      return dock && inside(dock, x, y);
    });
    if (over) return over;
    const distance: Record<Edge, number> = {
      top: y - root.top,
      bottom: root.bottom - y,
      left: x - root.left,
      right: root.right - x,
    };
    return EDGES.reduce((best, edge) => (distance[edge] < distance[best] ? edge : best), "bottom");
  };

  /** Where a module dragged to a point would go, and how that is shown. */
  const aim = (id: string, x: number, y: number): Omit<Drag, "id"> => {
    const root = rootRef.current?.getBoundingClientRect();
    const spec = specOf(id);
    const none = { target: null, zone: null, line: null };
    if (!root || !spec) return none;
    const local = (rect: DOMRect | Rect): Rect => ({
      left: rect.left - root.left,
      top: rect.top - root.top,
      width: rect.width,
      height: rect.height,
    });
    const tray = trayRef.current?.getBoundingClientRect();
    if (tray && spec.removable && inside(tray, x, y)) return { target: { removed: true }, zone: local(tray), line: null };

    const edge = edgeAt(root, x, y);
    const horizontal = horizontalEdge(edge);
    const { layout: current, specs: currentSpecs } = latest.current;
    const dock = dockRefs.current[edge]?.getBoundingClientRect();
    const dockShown = Boolean(dock && dock.width > 0 && dock.height > 0);

    // a band at the window's edge, `thickness` deep
    const edgeBand = (thickness: number): Rect =>
      horizontal
        ? { left: 0, top: edge === "top" ? 0 : root.height - thickness, width: root.width, height: thickness }
        : { left: edge === "left" ? 0 : root.width - thickness, top: 0, width: thickness, height: root.height };

    if (spec.kind === "panel") {
      const there = panelOn(current, currentSpecs, edge);
      if (there && there !== id) return none;
      const slot = panelRefs.current[edge]?.getBoundingClientRect();
      const zone = there && slot ? local(slot) : edgeBand(Math.min(panelSize(id, edge), horizontal ? root.height / 2 : root.width / 2));
      return { target: { edge, half: "start", before: null }, zone, line: null };
    }

    const strip = stripRefs.current[edge];
    const stripRect = strip?.getBoundingClientRect();
    const stripShown = Boolean(stripRect && stripRect.width > 0 && stripRect.height > 0);
    // an edge without tools: where its strip would be (next to the centre in a dock with a panel)
    let band: Rect;
    if (stripShown && stripRect) band = local(stripRect);
    else if (dockShown && dock) {
      const d = local(dock);
      band = horizontal
        ? { left: d.left, top: edge === "bottom" ? d.top : d.top + d.height - BAND, width: d.width, height: BAND }
        : { left: edge === "right" ? d.left : d.left + d.width - BAND, top: d.top, width: BAND, height: d.height };
    } else band = edgeBand(BAND);

    const items = [...(strip?.querySelectorAll<HTMLElement>(":scope > [data-module]") ?? [])]
      .filter((element) => element.dataset.module !== id)
      .map((element) => ({ id: element.dataset.module ?? "", half: element.dataset.half, rect: element.getBoundingClientRect() }));
    const near = (rect: DOMRect) => (horizontal ? rect.left : rect.top);
    const far = (rect: DOMRect) => (horizontal ? rect.right : rect.bottom);
    const middle = (rect: DOMRect) => (near(rect) + far(rect)) / 2;
    const p = horizontal ? x : y;
    const low = horizontal ? root.left + band.left : root.top + band.top;
    const high = low + (horizontal ? band.width : band.height);
    const startItems = items.filter((item) => item.half === "start");
    const endItems = items.filter((item) => item.half === "end");
    const startEdge = startItems.length ? far(startItems[startItems.length - 1].rect) : low;
    const endEdge = endItems.length ? near(endItems[0].rect) : high;
    let target: LayoutTarget;
    let at: number;
    if (startItems.length && p <= startEdge) {
      const before = startItems.find((item) => middle(item.rect) > p);
      target = { edge, half: "start", before: before?.id ?? null };
      at = before ? near(before.rect) : startEdge;
    } else if (endItems.length && p >= endEdge) {
      const before = endItems.find((item) => middle(item.rect) > p);
      target = { edge, half: "end", before: before?.id ?? null };
      at = before ? near(before.rect) : far(endItems[endItems.length - 1].rect);
    } else if (p - startEdge <= endEdge - p) {
      target = { edge, half: "start", before: null };
      at = startEdge;
    } else {
      target = { edge, half: "end", before: endItems[0]?.id ?? null };
      at = endEdge;
    }
    const line: Rect = horizontal
      ? { left: at - root.left - 1, top: band.top + 4, width: 2, height: band.height - 8 }
      : { left: band.left + 4, top: at - root.top - 1, width: band.width - 8, height: 2 };
    return { target, zone: band, line };
  };

  const startDrag = (event: ReactPointerEvent<HTMLDivElement>, id: string) => {
    if (event.button !== 0) return;
    event.preventDefault();
    event.stopPropagation();
    cleanupRef.current?.();
    const element = event.currentTarget;
    const pointerId = event.pointerId;
    const origin = { x: event.clientX, y: event.clientY };
    const box = element.getBoundingClientRect();
    const panel = specOf(id)?.kind === "panel";
    const grab = panel ? { x: 12, y: 12 } : { x: origin.x - box.left, y: origin.y - box.top };
    let ghost: HTMLElement | null = null;
    let target: LayoutTarget | null = null;

    const move = (pointerEvent: PointerEvent) => {
      if (pointerEvent.pointerId !== pointerId) return;
      if (!ghost) {
        if (Math.hypot(pointerEvent.clientX - origin.x, pointerEvent.clientY - origin.y) < DRAG_THRESHOLD) return;
        // what follows the pointer: the module itself, or a panel's name
        if (panel) {
          ghost = document.createElement("div");
          ghost.textContent = entryOf.get(id)?.label ?? id;
        } else {
          ghost = element.cloneNode(true) as HTMLElement;
          ghost.style.width = `${box.width}px`;
          ghost.style.height = `${box.height}px`;
        }
        // a box (the box look) following the pointer
        ghost.className = `${boxClassName} ${styles.ghost}${panel ? ` ${styles.ghostLabel}` : ""}`;
        ghost.setAttribute("aria-hidden", "true");
        document.body.appendChild(ghost);
      }
      ghost.style.transform = `translate(${pointerEvent.clientX - grab.x}px, ${pointerEvent.clientY - grab.y}px)`;
      const aimed = aim(id, pointerEvent.clientX, pointerEvent.clientY);
      target = aimed.target;
      setDrag({ id, ...aimed });
    };
    const finish = (land: boolean) => {
      document.removeEventListener("pointermove", move);
      document.removeEventListener("pointerup", drop);
      document.removeEventListener("pointercancel", cancel);
      document.removeEventListener("keydown", escape, true);
      if (element.hasPointerCapture(pointerId)) element.releasePointerCapture(pointerId);
      cleanupRef.current = null;
      setDrag(null);
      if (!ghost) {
        // a click: the layout button ends editing
        if (land && id === LAYOUT_BUTTON) setEditing(false);
        return;
      }
      ghost.remove();
      if (land && target) save(moveModule(latest.current.layout, latest.current.specs, id, target));
    };
    const drop = () => finish(true);
    const cancel = () => finish(false);
    const escape = (keyEvent: KeyboardEvent) => {
      if (keyEvent.key !== "Escape") return;
      keyEvent.preventDefault();
      keyEvent.stopPropagation();
      finish(false);
    };
    element.setPointerCapture(pointerId);
    document.addEventListener("pointermove", move);
    document.addEventListener("pointerup", drop);
    document.addEventListener("pointercancel", cancel);
    document.addEventListener("keydown", escape, true);
    cleanupRef.current = () => finish(false);
  };

  // A panel's size is set by dragging the divider between the centre and its dock.
  const startPanelResize = (event: ReactPointerEvent<HTMLDivElement>, id: string, edge: Edge) => {
    if (event.button !== 0) return;
    event.preventDefault();
    event.stopPropagation();
    cleanupRef.current?.();
    const handle = event.currentTarget;
    const pointerId = event.pointerId;
    const horizontal = horizontalEdge(edge);
    const origin = horizontal ? event.clientY : event.clientX;
    const startSize = panelSize(id, edge);
    // dragging towards the window's edge makes the panel smaller
    const sign = edge === "bottom" || edge === "right" ? -1 : 1;
    let frame: number | null = null;
    let latestValue = startSize;
    const move = (pointerEvent: PointerEvent) => {
      if (pointerEvent.pointerId !== pointerId) return;
      latestValue = startSize + sign * ((horizontal ? pointerEvent.clientY : pointerEvent.clientX) - origin);
      if (frame === null) {
        frame = window.requestAnimationFrame(() => {
          frame = null;
          setPanelSize(id, edge, latestValue);
        });
      }
      pointerEvent.preventDefault();
    };
    const finish = () => {
      document.removeEventListener("pointermove", move);
      document.removeEventListener("pointerup", finish);
      document.removeEventListener("pointercancel", finish);
      window.removeEventListener("blur", finish);
      if (frame !== null) window.cancelAnimationFrame(frame);
      setPanelSize(id, edge, latestValue);
      if (handle.hasPointerCapture(pointerId)) handle.releasePointerCapture(pointerId);
      cleanupRef.current = null;
    };
    handle.setPointerCapture(pointerId);
    document.addEventListener("pointermove", move, { passive: false });
    document.addEventListener("pointerup", finish);
    document.addEventListener("pointercancel", finish);
    window.addEventListener("blur", finish);
    cleanupRef.current = finish;
  };

  const layoutButton = (
    <Button
      kind="icon"
      active={editing}
      aria-pressed={editing}
      aria-label={isEn ? "Edit layout" : "编辑布局"}
      title={isEn ? "Edit layout" : "编辑布局"}
      data-layout-edit
      onClick={() => setEditing(!editing)}
    >
      <LayoutIcon />
    </Button>
  );

  const moduleView = (id: string, orientation: Orientation, half?: "start" | "end", content?: ReactNode) => {
    const entry = entryOf.get(id);
    return (
      <div
        key={id}
        className={styles.module}
        data-module={id}
        data-half={half}
        data-orientation={orientation}
        data-dragging={drag?.id === id || undefined}
        role="group"
        aria-label={id === LAYOUT_BUTTON ? (isEn ? "Layout" : "布局") : entry?.label}
        onPointerDown={editing ? (event) => startDrag(event, id) : undefined}
      >
        {content ?? (id === LAYOUT_BUTTON ? layoutButton : entry?.render(orientation))}
      </div>
    );
  };

  /** One edge: the panel's divider, the tools, the panel, from the centre outward. */
  const dock = (edge: Edge) => {
    const orientation = orientationOf(edge);
    const tools = (half: "start" | "end") => layout[edge][half].filter((id) => specOf(id)?.kind === "tool");
    const start = tools("start");
    const end = tools("end");
    const own = panelOn(layout, specs, edge);
    const shown = !editing && transient?.edge === edge ? transient : null;
    // the panel place's size belongs to the edge's panel, else to the transient panel
    const panel = own ?? shown?.id ?? null;
    const size = panel ? panelSize(panel, edge) : 0;
    const horizontal = horizontalEdge(edge);
    const strip = (
      <div
        key="strip"
        ref={(element) => {
          stripRefs.current[edge] = element;
        }}
        className={styles.strip}
        data-module-strip={edge}
        data-orientation={orientation}
        data-empty={(!start.length && !end.length) || undefined}
      >
        {start.map((id) => moduleView(id, orientation, "start"))}
        <span className={styles.spring} aria-hidden="true" />
        {end.map((id) => moduleView(id, orientation, "end"))}
      </div>
    );
    const panelSlot = panel && (
      <div
        key="panel"
        ref={(element) => {
          panelRefs.current[edge] = element;
        }}
        className={styles.panel}
        data-panel-slot={edge}
        style={{ "--local-panel-size": `${size}px` } as CSSProperties}
      >
        {shown ? (
          <div className={styles.transient} data-transient-panel={shown.id} role="region" aria-label={shown.label}>
            {shown.node}
          </div>
        ) : (
          own && moduleView(own, orientation)
        )}
      </div>
    );
    const resizer = panel && (
      <div
        key="resizer"
        className={styles.resizer}
        data-panel-resizer={edge}
        role="separator"
        tabIndex={0}
        aria-orientation={horizontal ? "horizontal" : "vertical"}
        aria-valuemin={PANEL_SIZE[orientation].min}
        aria-valuemax={Math.round(panelLimit(edge))}
        aria-valuenow={Math.round(size)}
        aria-label={isEn ? "Resize the panel" : "调整面板大小"}
        title={isEn ? "Resize" : "调整大小"}
        onPointerDown={(event) => startPanelResize(event, panel, edge)}
        onDoubleClick={() => setPanelSize(panel, edge, PANEL_SIZE[orientation].initial)}
        onKeyDown={(event) => {
          // the arrow towards the centre makes the panel larger
          const grow = { top: "ArrowDown", bottom: "ArrowUp", left: "ArrowRight", right: "ArrowLeft" }[edge];
          const shrink = { top: "ArrowUp", bottom: "ArrowDown", left: "ArrowLeft", right: "ArrowRight" }[edge];
          if (event.key !== grow && event.key !== shrink) return;
          event.preventDefault();
          setPanelSize(panel, edge, size + (event.key === grow ? 16 : -16));
        }}
      />
    );
    // from the window's edge inward for top and left, from the centre outward for bottom and right
    const parts = edge === "top" || edge === "left" ? [panelSlot, strip, resizer] : [resizer, strip, panelSlot];
    return (
      <div
        key={edge}
        ref={(element) => {
          dockRefs.current[edge] = element;
        }}
        className={styles.dock}
        data-edge-dock={edge}
        data-orientation={orientation}
        data-panel={panel ? "" : undefined}
        data-empty={(!start.length && !end.length && !panel) || undefined}
      >
        {parts}
      </div>
    );
  };

  const tray = editing && (
    <Box
      inline
      ref={trayRef}
      style={{ left: "50%", top: 10, transform: "translateX(-50%)", maxWidth: "calc(100% - 20px)" }}
      data-layout-tray
      role="group"
      aria-label={isEn ? "Removed modules" : "已移除的模块"}
    >
      <div className={styles.tray}>
      {layout.removed.length ? (
        layout.removed.map((id) =>
          specOf(id)?.kind === "panel"
            ? moduleView(id, "horizontal", undefined, <span className={styles.trayLabel}>{entryOf.get(id)?.label}</span>)
            : moduleView(id, "horizontal"),
        )
      ) : (
        <span className={styles.trayEmpty} data-tray-empty aria-hidden="true">
          <TrashIcon />
        </span>
      )}
      <span className={styles.trayDivider} aria-hidden="true" />
      <Button
        kind="icon"
        aria-label={isEn ? "Default layout" : "恢复默认布局"}
        title={isEn ? "Default layout" : "恢复默认布局"}
        data-layout-reset
        disabled={isDefault}
        onClick={() => save(defaultLayout(specs))}
      >
        <ResetIcon />
      </Button>
      </div>
    </Box>
  );

  const draggedKind = drag ? specOf(drag.id)?.kind : null;
  return (
    <div ref={rootRef} className={styles.layout} data-editing={editing || undefined} data-dragging={drag ? "" : undefined}>
      {EDGES.map(dock)}
      <div ref={centreRef} className={styles.centre}>
        {children}
        {tray}
      </div>
      {drag && (
        <div className={styles.marks} aria-hidden="true">
          {draggedKind === "tool" && EDGES.map((edge) => <span key={edge} className={styles.band} data-edge={edge} />)}
          {drag.zone && <span className={styles.zone} style={drag.zone} />}
          {drag.line && <span className={styles.line} style={drag.line} />}
        </div>
      )}
    </div>
  );
}
