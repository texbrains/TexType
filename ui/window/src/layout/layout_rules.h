// The module layer every window is built on (docs/DECISIONS.md, 2026-12-02): what a module is, where each one is (the
// window's layout), a stored layout checked against the window's modules, and moving a module. No widgets here
// (module_layout.h draws it). Ported from ui/editor/src/layout/layoutRules.ts; the layout's JSON is today's
// (core/settings `layouts`).
#pragma once

#include <QJsonValue>
#include <QList>
#include <QString>
#include <QStringList>
#include <array>
#include <optional>

namespace layout {

// An edge of the window. Modules on the top and bottom edges form a row, on the left and right a column.
enum class Edge { Top, Bottom, Left, Right };
inline constexpr std::array<Edge, 4> Edges = {Edge::Top, Edge::Bottom, Edge::Left, Edge::Right};
inline bool horizontal(Edge edge) { return edge == Edge::Top || edge == Edge::Bottom; }

// Modules on an edge are packed from its start (left or top) or from its end (right or bottom).
enum class Half { Start, End };

struct ModuleSpec {
    QString id;
    // a tool: a group of controls; a panel: a large module (the symbol panel) between the edge's tools and the
    // window's edge. Both go on any edge, at most one panel per edge.
    bool panel = false;
    // false for what the window cannot work without (Insert, the layout button): it cannot go into the tray
    bool removable = true;
    // its default place; the modules of one edge's half are ordered by `order`
    Edge edge = Edge::Bottom;
    Half half = Half::Start;
    int order = 0;
};

struct EdgeModules {
    QStringList start;
    QStringList end;
    QStringList &at(Half half) { return half == Half::Start ? start : end; }
    const QStringList &at(Half half) const { return half == Half::Start ? start : end; }
    bool operator==(const EdgeModules &) const = default;
};

// Where every module is: on an edge (in order) or removed.
struct WindowLayout {
    EdgeModules top, bottom, left, right;
    QStringList removed;
    EdgeModules &at(Edge edge);
    const EdgeModules &at(Edge edge) const;
    bool operator==(const WindowLayout &) const = default;
    // today's JSON: {"top": {"start": [...], "end": [...]}, ..., "removed": [...]}
    QJsonValue toJson() const;
};

// Where a dragged module goes: before a module of an edge's half (empty: at the half's end), or into the tray.
struct Target {
    bool removed = false;
    Edge edge = Edge::Bottom;
    Half half = Half::Start;
    QString before;
};

// Where a module is now.
struct Place {
    bool removed = false;
    Edge edge = Edge::Bottom;
    Half half = Half::Start;
};

WindowLayout defaultLayout(const QList<ModuleSpec> &specs);
// A stored layout made to fit the window's modules: ids the window does not know, repeated ids and a second panel on
// an edge are dropped; a module that cannot be removed but is, and a module the layout does not name (new since it
// was stored), go to their default place. Anything unreadable is the default layout.
WindowLayout normalizeLayout(const QJsonValue &stored, const QList<ModuleSpec> &specs);
std::optional<Place> placeOf(const WindowLayout &layout, const QString &id);
// The panel on an edge, if any.
QString panelOn(const WindowLayout &layout, const QList<ModuleSpec> &specs, Edge edge);
// The layout with one module moved; the same layout when the move is not allowed.
WindowLayout moveModule(const WindowLayout &layout, const QList<ModuleSpec> &specs, const QString &id, const Target &target);

} // namespace layout
