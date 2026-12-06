#include "layout_rules.h"

#include <QJsonArray>
#include <QJsonObject>
#include <QSet>
#include <limits>

namespace layout {

namespace {

const char *edgeName(Edge edge)
{
    switch (edge) {
    case Edge::Top: return "top";
    case Edge::Bottom: return "bottom";
    case Edge::Left: return "left";
    case Edge::Right: return "right";
    }
    return "bottom";
}

const ModuleSpec *specOf(const QList<ModuleSpec> &specs, const QString &id)
{
    for (const ModuleSpec &spec : specs)
        if (spec.id == id) return &spec;
    return nullptr;
}

// Puts a module at its default place, after the modules there that come before it by default.
void placeAtDefault(WindowLayout &layout, const ModuleSpec &spec, const QList<ModuleSpec> &specs)
{
    QStringList &list = layout.at(spec.edge).at(spec.half);
    const auto orderOf = [&](const QString &id) {
        const ModuleSpec *other = specOf(specs, id);
        return other && other->edge == spec.edge && other->half == spec.half ? other->order : std::numeric_limits<int>::min();
    };
    qsizetype index = 0;
    while (index < list.size() && orderOf(list[index]) <= spec.order) ++index;
    list.insert(index, spec.id);
}

QStringList ids(const QJsonValue &value)
{
    QStringList out;
    for (const QJsonValue &id : value.toArray())
        if (id.isString()) out.append(id.toString());
    return out;
}

} // namespace

EdgeModules &WindowLayout::at(Edge edge)
{
    switch (edge) {
    case Edge::Top: return top;
    case Edge::Bottom: return bottom;
    case Edge::Left: return left;
    case Edge::Right: return right;
    }
    return bottom;
}

const EdgeModules &WindowLayout::at(Edge edge) const
{
    return const_cast<WindowLayout *>(this)->at(edge);
}

QJsonValue WindowLayout::toJson() const
{
    QJsonObject object;
    for (Edge edge : Edges)
        object[QLatin1String(edgeName(edge))] = QJsonObject{{QStringLiteral("start"), QJsonArray::fromStringList(at(edge).start)},
                                                            {QStringLiteral("end"), QJsonArray::fromStringList(at(edge).end)}};
    object[QStringLiteral("removed")] = QJsonArray::fromStringList(removed);
    return object;
}

WindowLayout defaultLayout(const QList<ModuleSpec> &specs)
{
    WindowLayout layout;
    for (const ModuleSpec &spec : specs) placeAtDefault(layout, spec, specs);
    return layout;
}

WindowLayout normalizeLayout(const QJsonValue &stored, const QList<ModuleSpec> &specs)
{
    if (!stored.isObject()) return defaultLayout(specs);
    const QJsonObject source = stored.toObject();
    WindowLayout layout;
    QSet<QString> seen;
    const auto take = [&](const QString &id, auto allowed) {
        const ModuleSpec *spec = specOf(specs, id);
        if (!spec || seen.contains(id) || !allowed(*spec)) return false;
        seen.insert(id);
        return true;
    };
    for (Edge edge : Edges) {
        const QJsonObject modules = source.value(QLatin1String(edgeName(edge))).toObject();
        for (Half half : {Half::Start, Half::End}) {
            for (const QString &id : ids(modules.value(half == Half::Start ? QStringLiteral("start") : QStringLiteral("end")))) {
                const bool edgeHasPanel = !panelOn(layout, specs, edge).isEmpty();
                if (take(id, [&](const ModuleSpec &spec) { return !spec.panel || !edgeHasPanel; }))
                    layout.at(edge).at(half).append(id);
            }
        }
    }
    for (const QString &id : ids(source.value(QStringLiteral("removed"))))
        if (take(id, [](const ModuleSpec &spec) { return spec.removable; })) layout.removed.append(id);
    for (const ModuleSpec &spec : specs)
        if (!seen.contains(spec.id)) placeAtDefault(layout, spec, specs);
    return layout;
}

std::optional<Place> placeOf(const WindowLayout &layout, const QString &id)
{
    if (layout.removed.contains(id)) return Place{true};
    for (Edge edge : Edges)
        for (Half half : {Half::Start, Half::End})
            if (layout.at(edge).at(half).contains(id)) return Place{false, edge, half};
    return std::nullopt;
}

QString panelOn(const WindowLayout &layout, const QList<ModuleSpec> &specs, Edge edge)
{
    for (const QString &id : layout.at(edge).start + layout.at(edge).end) {
        const ModuleSpec *spec = specOf(specs, id);
        if (spec && spec->panel) return id;
    }
    return {};
}

WindowLayout moveModule(const WindowLayout &layout, const QList<ModuleSpec> &specs, const QString &id, const Target &target)
{
    const ModuleSpec *spec = specOf(specs, id);
    if (!spec) return layout;
    if (target.removed) {
        if (!spec->removable) return layout;
    } else if (spec->panel) {
        const QString there = panelOn(layout, specs, target.edge);
        if (!there.isEmpty() && there != id) return layout;
    }
    WindowLayout next = layout;
    next.removed.removeAll(id);
    for (Edge edge : Edges) {
        next.at(edge).start.removeAll(id);
        next.at(edge).end.removeAll(id);
    }
    if (target.removed) {
        next.removed.append(id);
        return next;
    }
    QStringList &list = next.at(target.edge).at(target.half);
    const qsizetype index = target.before.isEmpty() ? -1 : list.indexOf(target.before);
    list.insert(index < 0 ? list.size() : index, id);
    return next;
}

} // namespace layout
