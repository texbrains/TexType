// The module layer drawn (ui/editor/src/layout/ModuleLayout.tsx): a window's modules on its four edges around the
// centre. On each edge, from the centre outward: the divider that sizes the edge's panel (when it has one), the edge's
// tools (a row on the top and bottom, a narrow column on the left and right) and its panel; tools and panel on one
// edge form one dock. The layout button turns editing on and off (Escape also ends it); while editing, every module is
// dragged as a whole to any place on any edge, into the tray to remove it and out of the tray to bring it back; the
// tray's reset button restores the default layout. The rules are layout_rules.h.
#pragma once

#include "layout_rules.h"

#include <QHash>
#include <QPointer>
#include <QWidget>
#include <functional>

namespace controls {
class Button;
class FloatingBox;
} // namespace controls

namespace layout {

class Dock;
class Frame;
class Marks;

// A module: its place and rules, its name, and how it is made in a row (top and bottom edges, the tray) or a column
// (left and right edges). A module keeps no state of its own: it is made again whenever the layout changes.
struct Module {
    ModuleSpec spec;
    QString label;
    std::function<QWidget *(Qt::Orientation)> make;
};

class ModuleLayout : public QWidget {
    Q_OBJECT

public:
    // The layout button's id.
    static inline const QString LayoutButton = QStringLiteral("layout");

    // The window's modules, where the layout button goes by default, and the centre (the formula rows).
    ModuleLayout(const QList<Module> &modules, const ModuleSpec &layoutButton, QWidget *centre, QWidget *parent = nullptr);
    ~ModuleLayout() override;

    // A layout read from the settings, fitted to the modules (null: the default).
    void setStored(const QJsonValue &stored);
    const WindowLayout &windowLayout() const { return layout_; }
    QList<ModuleSpec> specs() const { return specs_; }
    bool editing() const { return editing_; }
    void setEditing(bool editing);
    // The window's state changed (a size chosen, an alignment): every module made again to show it.
    void remake() { rebuild(); }

    // A panel shown for a while on one edge, not a module (the LaTeX source): in the edge's panel place, in place of
    // the edge's panel at that panel's size, else at a size of its own (across the edge: its height on the top and
    // bottom, its width on the sides). Not shown while the layout is edited. The layer keeps the widget (hidden when
    // not shown) until it is replaced.
    void showTransient(QWidget *panel, const QString &id, Edge edge, QSize initial);
    void hideTransient();
    // The edge a module is on (none: removed).
    std::optional<Edge> edgeOf(const QString &id) const;

    // A module where it shows now (null when it is removed and the tray is closed); the tray while editing.
    QWidget *moduleWidget(const QString &id) const;
    QWidget *tray() const;

signals:
    // The user changed the layout: its JSON for the settings, null for the default layout.
    void layoutChanged(const QJsonValue &layout);

protected:
    bool eventFilter(QObject *watched, QEvent *event) override;
    void resizeEvent(QResizeEvent *event) override;

private:
    friend class Frame;
    friend class Dock;
    friend class Marks;

    struct Aim {
        std::optional<Target> target;
        QRect zone;
        QRect line;
    };

    void rebuild();
    void save(const WindowLayout &next);
    const Module *moduleOf(const QString &id) const;
    Frame *frameFor(const QString &id, Qt::Orientation orientation, std::optional<Half> half, bool label = false);
    void placeTray();

    // dragging a module (a press on its frame while editing)
    void press(Frame *frame, QPoint global);
    void move(QPoint global);
    void release(bool land);
    Aim aim(const QString &id, QPoint at) const;

    // a panel's size across its edge, and dragging its divider
    int panelSize(const QString &id, Edge edge) const;
    void setPanelSize(const QString &id, Edge edge, int size);

    QList<Module> modules_;
    QList<ModuleSpec> specs_;
    WindowLayout layout_;
    bool editing_ = false;
    QWidget *centre_;
    std::array<Dock *, 4> docks_{};
    QList<Frame *> frames_;
    QPointer<controls::FloatingBox> tray_;
    controls::Button *layoutButton_ = nullptr;
    Marks *marks_ = nullptr;
    QHash<QString, int> panelSizes_;

    struct Transient {
        QPointer<QWidget> panel;
        QString id;
        Edge edge = Edge::Bottom;
        QSize initial;
        bool shown = false;
    };
    Transient transient_;

    struct Drag {
        QString id;
        QPoint origin;
        QPoint grab;
        QPointer<Frame> frame;
        QPointer<QWidget> ghost;
        Aim aimed;
    };
    std::optional<Drag> drag_;
};

} // namespace layout
