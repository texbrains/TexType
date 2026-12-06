#include "module_layout.h"

#include "../controls/button.h"
#include "../controls/floating_box.h"
#include "../controls/icons.h"
#include "../controls/shade.h"
#include "../texts.h"
#include "../theme/roles.h"

#include <QBoxLayout>
#include <QGraphicsOpacityEffect>
#include <QGridLayout>
#include <QKeyEvent>
#include <QLabel>
#include <QMouseEvent>
#include <QPainter>

namespace layout {

using namespace theme;

namespace {

// how far a module is pulled before it is dragged (less is a click: on the layout button, it ends editing)
constexpr int DragThreshold = 4;
// a panel's size across its edge (its width on the left and right, its height on the top and bottom): at first, at
// least, and the room it leaves the centre
struct PanelSize {
    int initial, min, centreReserve;
};
constexpr PanelSize VerticalPanel{252, 200, 300};
constexpr PanelSize HorizontalPanel{170, 80, 140};
// an empty edge's band while dragging
constexpr int Band = 40;
// a strip's padding (along, across) and the gap between its modules, a rule in its middle
constexpr int RowPadding[2] = {8, 4};
constexpr int ColumnPadding[2] = {6, 4};
constexpr int ModuleGap = 7;
constexpr int ResizerWidth = 5;

Qt::Orientation orientationOf(Edge edge)
{
    return horizontal(edge) ? Qt::Horizontal : Qt::Vertical;
}

const PanelSize &panelSizeOf(Edge edge)
{
    return horizontal(edge) ? HorizontalPanel : VerticalPanel;
}

// An icon drawn in the muted ink (the empty tray's bin).
class Mark : public QWidget {
public:
    Mark(controls::Icon icon, QWidget *parent) : QWidget(parent), icon_(icon) { setFixedSize(IconButtonSize, IconButtonSize); }

protected:
    void paintEvent(QPaintEvent *) override
    {
        QPainter painter(this);
        controls::paintIcon(painter, rect(), icon_, roles().textMuted);
    }

private:
    controls::Icon icon_;
};

// A short upright hairline (between the tray's modules and its reset button).
class Divider : public QWidget {
public:
    explicit Divider(QWidget *parent) : QWidget(parent) { setFixedSize(1, 20); }

protected:
    void paintEvent(QPaintEvent *) override { QPainter(this).fillRect(rect(), roles().line); }
};

} // namespace

// One module where it shows: its widget, outlined while editing, when a press on it drags it.
class Frame : public QWidget {
public:
    Frame(ModuleLayout *owner, const QString &id, QWidget *content, Qt::Orientation orientation, std::optional<Half> half)
        : QWidget(nullptr), owner_(owner), id_(id), half_(half)
    {
        auto *box = new QBoxLayout(orientation == Qt::Horizontal ? QBoxLayout::LeftToRight : QBoxLayout::TopToBottom, this);
        box->setContentsMargins(2, 2, 2, 2);
        box->setSpacing(0);
        box->addWidget(content);
        cover_ = new QWidget(this);
        cover_->installEventFilter(this);
        cover_->setCursor(Qt::OpenHandCursor);
        cover_->setVisible(owner_->editing_);
    }

    QString id() const { return id_; }
    std::optional<Half> half() const { return half_; }

    void setDragged(bool dragged)
    {
        if (!dragged) return setGraphicsEffect(nullptr);
        auto *fade = new QGraphicsOpacityEffect(this);
        fade->setOpacity(0.35);
        setGraphicsEffect(fade);
    }

protected:
    void resizeEvent(QResizeEvent *) override
    {
        cover_->setGeometry(rect());
        cover_->raise();
    }

    void paintEvent(QPaintEvent *) override
    {
        if (!owner_->editing_) return;
        QPainter painter(this);
        QPen pen(roles().mark, 1, Qt::DashLine);
        painter.setPen(pen);
        painter.drawRect(QRectF(rect()).adjusted(0.5, 0.5, -0.5, -0.5));
    }

    bool eventFilter(QObject *, QEvent *event) override
    {
        switch (event->type()) {
        case QEvent::MouseButtonPress: {
            auto *mouse = static_cast<QMouseEvent *>(event);
            if (mouse->button() == Qt::LeftButton) owner_->press(this, mouse->globalPosition().toPoint());
            return true;
        }
        case QEvent::MouseMove:
            owner_->move(static_cast<QMouseEvent *>(event)->globalPosition().toPoint());
            return true;
        case QEvent::MouseButtonRelease:
            if (static_cast<QMouseEvent *>(event)->button() == Qt::LeftButton) owner_->release(true);
            return true;
        default:
            return false;
        }
    }

private:
    ModuleLayout *owner_;
    QString id_;
    std::optional<Half> half_;
    QWidget *cover_;
};

namespace {

// The divider between the centre and a dock with a panel: its hairline in the middle, a band wide enough to take;
// dragging it sizes the panel, a double click gives it its first size.
class Resizer : public QWidget {
public:
    Resizer(Edge edge, std::function<int()> size, std::function<void(int)> setSize, QWidget *parent)
        : QWidget(parent), edge_(edge), size_(std::move(size)), setSize_(std::move(setSize))
    {
        setAttribute(Qt::WA_Hover);
        setToolTip(Texts::resize());
        setAccessibleName(Texts::resizePanel());
        if (horizontal(edge)) {
            setFixedHeight(ResizerWidth);
            setCursor(Qt::SizeVerCursor);
        } else {
            setFixedWidth(ResizerWidth);
            setCursor(Qt::SizeHorCursor);
        }
    }

protected:
    void paintEvent(QPaintEvent *) override
    {
        QPainter painter(this);
        if (underMouse()) controls::paintShade(painter, rect(), controls::Shade::Dots);
        if (horizontal(edge_)) painter.fillRect(QRect(0, 2, width(), 1), roles().line);
        else painter.fillRect(QRect(2, 0, 1, height()), roles().line);
    }

    void mousePressEvent(QMouseEvent *event) override
    {
        origin_ = across(event->globalPosition().toPoint());
        start_ = size_();
    }

    void mouseMoveEvent(QMouseEvent *event) override
    {
        if (!(event->buttons() & Qt::LeftButton)) return;
        // dragging towards the window's edge makes the panel smaller
        const int sign = edge_ == Edge::Bottom || edge_ == Edge::Right ? -1 : 1;
        setSize_(start_ + sign * (across(event->globalPosition().toPoint()) - origin_));
    }

    void mouseDoubleClickEvent(QMouseEvent *) override { setSize_(panelSizeOf(edge_).initial); }

private:
    int across(QPoint p) const { return horizontal(edge_) ? p.y() : p.x(); }

    Edge edge_;
    std::function<int()> size_;
    std::function<void(int)> setSize_;
    int origin_ = 0;
    int start_ = 0;
};

// An edge's tools: start modules, room, end modules; a short rule between neighbours.
class Strip : public QWidget {
public:
    Strip(Qt::Orientation orientation, QWidget *parent) : QWidget(parent), orientation_(orientation)
    {
        box_ = new QBoxLayout(orientation == Qt::Horizontal ? QBoxLayout::LeftToRight : QBoxLayout::TopToBottom, this);
        const int *padding = orientation == Qt::Horizontal ? RowPadding : ColumnPadding;
        if (orientation == Qt::Horizontal) box_->setContentsMargins(padding[0], padding[1], padding[0], padding[1]);
        else box_->setContentsMargins(padding[1], padding[0], padding[1], padding[0]);
        box_->setSpacing(ModuleGap);
        box_->setAlignment(orientation == Qt::Horizontal ? Qt::AlignVCenter : Qt::AlignHCenter);
    }

    void fill(const QList<Frame *> &start, const QList<Frame *> &end)
    {
        for (Frame *frame : start) box_->addWidget(frame);
        box_->addStretch(1);
        for (Frame *frame : end) box_->addWidget(frame);
        frames_ = start + end;
    }

    QList<Frame *> frames() const { return frames_; }

protected:
    void paintEvent(QPaintEvent *) override
    {
        QPainter painter(this);
        for (int i = 1; i < frames_.size(); ++i) {
            const QRect b = frames_[i]->geometry();
            // just before the module (after the room between the halves, the rule stays with the end's first module)
            if (orientation_ == Qt::Horizontal) {
                painter.fillRect(QRect(b.left() - (ModuleGap + 1) / 2, height() / 2 - 10, 1, 20), roles().line);
            } else {
                painter.fillRect(QRect(width() / 2 - 9, b.top() - (ModuleGap + 1) / 2, 18, 1), roles().line);
            }
        }
    }

private:
    Qt::Orientation orientation_;
    QBoxLayout *box_;
    QList<Frame *> frames_;
};

} // namespace

// One edge: the panel's divider, the tools and the panel, from the centre outward (top and left from the window's edge
// inward); one hairline on the centre's side and one between the tools and the panel.
class Dock : public QWidget {
public:
    Dock(ModuleLayout *owner, Edge edge) : QWidget(owner), owner_(owner), edge_(edge) {}

    Edge edge() const { return edge_; }
    Strip *strip() const { return strip_; }
    QWidget *panel() const { return panel_; }
    bool hasPanel() const { return panel_ != nullptr; }

    void fill(const QList<Frame *> &start, const QList<Frame *> &end, QWidget *panel, const QString &panelId)
    {
        delete layout();
        for (QObject *child : children())
            if (auto *widget = qobject_cast<QWidget *>(child)) {
                widget->hide();
                widget->deleteLater();
            }
        strip_ = nullptr;
        panel_ = nullptr;
        const Qt::Orientation orientation = orientationOf(edge_);
        auto *box = new QBoxLayout(orientation == Qt::Horizontal ? QBoxLayout::TopToBottom : QBoxLayout::LeftToRight, this);
        box->setContentsMargins(0, 0, 0, 0);
        box->setSpacing(0);
        QWidget *stripWidget = nullptr;
        if (!start.isEmpty() || !end.isEmpty()) {
            strip_ = new Strip(orientation, this);
            strip_->fill(start, end);
            stripWidget = strip_;
        }
        Resizer *resizer = nullptr;
        if (panel) {
            panel_ = new QWidget(this);
            auto *slot = new QBoxLayout(QBoxLayout::LeftToRight, panel_);
            slot->setContentsMargins(0, 0, 0, 0);
            slot->addWidget(panel);
            const int size = owner_->panelSize(panelId, edge_);
            if (orientation == Qt::Horizontal) panel_->setFixedHeight(size);
            else panel_->setFixedWidth(size);
            resizer = new Resizer(
                edge_, [this, panelId] { return owner_->panelSize(panelId, edge_); },
                [this, panelId](int value) { owner_->setPanelSize(panelId, edge_, value); }, this);
        }
        const QList<QWidget *> outward = {resizer, stripWidget, panel_};
        const bool fromWindowEdge = edge_ == Edge::Top || edge_ == Edge::Left;
        for (int i = 0; i < 3; ++i) {
            QWidget *part = outward[fromWindowEdge ? 2 - i : i];
            if (part) box->addWidget(part);
        }
        setVisible(stripWidget || panel_);
    }

protected:
    void paintEvent(QPaintEvent *) override
    {
        QPainter painter(this);
        painter.fillRect(rect(), roles().surface);
        // the hairline on the centre's side (with a panel, its divider has it)
        if (!panel_) {
            switch (edge_) {
            case Edge::Top: painter.fillRect(QRect(0, height() - 1, width(), 1), roles().line); break;
            case Edge::Bottom: painter.fillRect(QRect(0, 0, width(), 1), roles().line); break;
            case Edge::Left: painter.fillRect(QRect(width() - 1, 0, 1, height()), roles().line); break;
            case Edge::Right: painter.fillRect(QRect(0, 0, 1, height()), roles().line); break;
            }
        }
        // between the tools and the panel
        if (panel_ && strip_) {
            const QRect s = strip_->geometry();
            const QRect p = panel_->geometry();
            if (horizontal(edge_)) painter.fillRect(QRect(0, s.top() < p.top() ? s.bottom() + 1 : s.top() - 1, width(), 1), roles().line);
            else painter.fillRect(QRect(s.left() < p.left() ? s.right() + 1 : s.left() - 1, 0, 1, height()), roles().line);
        }
    }

private:
    ModuleLayout *owner_;
    Edge edge_;
    Strip *strip_ = nullptr;
    QWidget *panel_ = nullptr;
};

// While a module is dragged: the edges a tool can go to, the place it would take, the insertion line.
class Marks : public QWidget {
public:
    explicit Marks(ModuleLayout *owner) : QWidget(owner), owner_(owner)
    {
        setAttribute(Qt::WA_TransparentForMouseEvents);
    }

protected:
    void paintEvent(QPaintEvent *) override
    {
        const auto &drag = owner_->drag_;
        if (!drag || !drag->ghost) return;
        QPainter painter(this);
        const ModuleSpec *spec = nullptr;
        for (const ModuleSpec &s : owner_->specs_)
            if (s.id == drag->id) spec = &s;
        if (spec && !spec->panel) {
            QPen dashed(roles().line, 1, Qt::DashLine);
            painter.setPen(dashed);
            painter.drawRect(QRect(2, 2, width() - 5, Band - 5));
            painter.drawRect(QRect(2, height() - Band + 2, width() - 5, Band - 5));
            painter.drawRect(QRect(2, 2, Band - 5, height() - 5));
            painter.drawRect(QRect(width() - Band + 2, 2, Band - 5, height() - 5));
        }
        if (!drag->aimed.zone.isNull()) {
            painter.fillRect(drag->aimed.zone, roles().zone);
            painter.setPen(QPen(roles().mark, 1));
            painter.drawRect(drag->aimed.zone.adjusted(0, 0, -1, -1));
        }
        if (!drag->aimed.line.isNull()) painter.fillRect(drag->aimed.line, roles().text);
    }

private:
    ModuleLayout *owner_;
};

ModuleLayout::ModuleLayout(const QList<Module> &modules, const ModuleSpec &layoutButton, QWidget *centre, QWidget *parent)
    : QWidget(parent), centre_(centre)
{
    ModuleSpec button = layoutButton;
    button.id = LayoutButton;
    button.panel = false;
    button.removable = false;
    modules_.append({button, Texts::layout(), [this](Qt::Orientation) {
                         auto *b = controls::Button::forIcon(controls::Icon::Layout);
                         b->setToolTip(Texts::editLayout());
                         b->setAccessibleName(Texts::editLayout());
                         b->setActive(editing_);
                         connect(b, &QAbstractButton::clicked, this, [this] { setEditing(!editing_); });
                         layoutButton_ = b;
                         return b;
                     }});
    modules_.append(modules);
    for (const Module &m : modules_) specs_.append(m.spec);
    layout_ = defaultLayout(specs_);

    auto *grid = new QGridLayout(this);
    grid->setContentsMargins(0, 0, 0, 0);
    grid->setSpacing(0);
    for (Edge edge : Edges) docks_[size_t(edge)] = new Dock(this, edge);
    grid->addWidget(docks_[size_t(Edge::Top)], 0, 0, 1, 3);
    grid->addWidget(docks_[size_t(Edge::Left)], 1, 0);
    grid->addWidget(centre_, 1, 1);
    grid->addWidget(docks_[size_t(Edge::Right)], 1, 2);
    grid->addWidget(docks_[size_t(Edge::Bottom)], 2, 0, 1, 3);
    grid->setRowStretch(1, 1);
    grid->setColumnStretch(1, 1);
    marks_ = new Marks(this);
    rebuild();
}

ModuleLayout::~ModuleLayout() = default;

void ModuleLayout::setStored(const QJsonValue &stored)
{
    layout_ = normalizeLayout(stored, specs_);
    rebuild();
}

void ModuleLayout::setEditing(bool editing)
{
    if (editing == editing_) return;
    editing_ = editing;
    if (editing_) window()->installEventFilter(this);
    else window()->removeEventFilter(this);
    rebuild();
}

const Module *ModuleLayout::moduleOf(const QString &id) const
{
    for (const Module &m : modules_)
        if (m.spec.id == id) return &m;
    return nullptr;
}

Frame *ModuleLayout::frameFor(const QString &id, Qt::Orientation orientation, std::optional<Half> half, bool label)
{
    const Module *m = moduleOf(id);
    QWidget *content;
    if (label) {
        // a removed panel in the tray: its name
        auto *name = new QLabel(m->label);
        name->setFont(uiFont(QFont::DemiBold, TextSizeSmall));
        name->setContentsMargins(8, 6, 8, 6);
        QPalette palette = name->palette();
        palette.setColor(QPalette::WindowText, roles().textMuted);
        name->setPalette(palette);
        content = name;
    } else {
        content = m->make(orientation);
    }
    auto *frame = new Frame(this, id, content, orientation, half);
    frame->setAccessibleName(m->label);
    frames_.append(frame);
    return frame;
}

void ModuleLayout::rebuild()
{
    // the transient panel outlives the docks it is shown in
    if (transient_.panel) {
        transient_.panel->hide();
        transient_.panel->setParent(this);
    }
    for (Frame *frame : std::as_const(frames_)) {
        frame->hide();
        frame->deleteLater();
    }
    frames_.clear();
    layoutButton_ = nullptr;
    for (Edge edge : Edges) {
        const auto tools = [&](Half half) {
            QList<Frame *> out;
            for (const QString &id : layout_.at(edge).at(half)) {
                const Module *m = moduleOf(id);
                if (!m->spec.panel) out.append(frameFor(id, orientationOf(edge), half));
            }
            return out;
        };
        const QList<Frame *> start = tools(Half::Start);
        const QList<Frame *> end = tools(Half::End);
        // the edge's own panel, or in its place (at its size) the transient panel
        const QString own = panelOn(layout_, specs_, edge);
        const bool transient = transient_.shown && transient_.panel && !editing_ && transient_.edge == edge;
        QWidget *panel = transient ? transient_.panel.data()
                         : own.isEmpty() ? nullptr
                                         : frameFor(own, orientationOf(edge), std::nullopt);
        docks_[size_t(edge)]->fill(start, end, panel, own.isEmpty() ? transient_.id : own);
        if (transient) transient_.panel->show();
    }

    if (tray_) {
        tray_->hide();
        tray_->deleteLater();
        tray_ = nullptr;
    }
    if (editing_) {
        tray_ = new controls::FloatingBox(this);
        tray_->setAccessibleName(Texts::removedModules());
        auto *content = new QWidget(tray_);
        tray_->layout()->addWidget(content);
        auto *row = new QHBoxLayout(content);
        row->setContentsMargins(8, 5, 8, 5);
        row->setSpacing(8);
        for (const QString &id : layout_.removed) {
            const bool panel = moduleOf(id)->spec.panel;
            row->addWidget(frameFor(id, Qt::Horizontal, std::nullopt, panel));
        }
        if (layout_.removed.isEmpty()) row->addWidget(new Mark(controls::Icon::Trash, content));
        row->addWidget(new Divider(content));
        auto *reset = controls::Button::forIcon(controls::Icon::Reset, content);
        reset->setToolTip(Texts::defaultLayout());
        reset->setAccessibleName(Texts::defaultLayout());
        reset->setEnabled(layout_ != defaultLayout(specs_));
        connect(reset, &QAbstractButton::clicked, this, [this] { save(defaultLayout(specs_)); });
        row->addWidget(reset);
        tray_->show();
        placeTray();
    }
    for (Frame *frame : std::as_const(frames_)) frame->update();
    marks_->setGeometry(rect());
    marks_->raise();
    if (tray_) tray_->raise();
}

void ModuleLayout::placeTray()
{
    if (!tray_) return;
    tray_->adjustSize();
    const QRect centre = centre_->geometry();
    const int width = qMin(tray_->sizeHint().width(), centre.width() - 20);
    tray_->resize(width, tray_->sizeHint().height());
    tray_->move(centre.left() + (centre.width() - width) / 2, centre.top() + 10);
}

void ModuleLayout::resizeEvent(QResizeEvent *event)
{
    QWidget::resizeEvent(event);
    marks_->setGeometry(rect());
    placeTray();
}

QWidget *ModuleLayout::moduleWidget(const QString &id) const
{
    for (Frame *frame : frames_)
        if (frame->id() == id && !frame->isHidden()) return frame;
    return nullptr;
}

QWidget *ModuleLayout::tray() const
{
    return tray_;
}

bool ModuleLayout::eventFilter(QObject *, QEvent *event)
{
    // Escape ends editing (a drag in progress takes it first)
    if (editing_ && event->type() == QEvent::KeyPress && static_cast<QKeyEvent *>(event)->key() == Qt::Key_Escape) {
        if (drag_) release(false);
        else setEditing(false);
        return true;
    }
    return false;
}

void ModuleLayout::save(const WindowLayout &next)
{
    if (next == layout_) return;
    layout_ = next;
    rebuild();
    emit layoutChanged(layout_ == defaultLayout(specs_) ? QJsonValue() : layout_.toJson());
}

void ModuleLayout::press(Frame *frame, QPoint global)
{
    const QPoint local = frame->mapFromGlobal(global);
    drag_ = Drag{frame->id(), global, local, frame, nullptr, {}};
}

void ModuleLayout::move(QPoint global)
{
    if (!drag_) return;
    if (!drag_->ghost) {
        if ((global - drag_->origin).manhattanLength() < DragThreshold) return;
        // what follows the pointer: the module itself, or a panel's name
        const Module *m = moduleOf(drag_->id);
        auto *ghost = new controls::FloatingBox(this);
        auto *picture = new QLabel(ghost);
        ghost->layout()->addWidget(picture);
        if (m->spec.panel) {
            picture->setText(m->label);
            picture->setFont(uiFont(QFont::DemiBold, TextSizeSmall));
            picture->setContentsMargins(10, 6, 10, 6);
            drag_->grab = {12, 12};
        } else if (drag_->frame) {
            picture->setPixmap(drag_->frame->grab());
        }
        ghost->setWindowOpacity(0.92);
        ghost->setAttribute(Qt::WA_TransparentForMouseEvents);
        ghost->adjustSize();
        ghost->show();
        ghost->raise();
        drag_->ghost = ghost;
        if (drag_->frame) drag_->frame->setDragged(true);
    }
    drag_->ghost->move(mapFromGlobal(global) - drag_->grab);
    drag_->aimed = aim(drag_->id, mapFromGlobal(global));
    marks_->update();
}

void ModuleLayout::release(bool land)
{
    if (!drag_) return;
    const Drag drag = *drag_;
    drag_.reset();
    marks_->update();
    if (!drag.ghost) {
        // a click: on the layout button, it ends editing
        if (land && drag.id == LayoutButton) setEditing(false);
        return;
    }
    drag.ghost->hide();
    drag.ghost->deleteLater();
    if (drag.frame) drag.frame->setDragged(false);
    if (land && drag.aimed.target) save(moveModule(layout_, specs_, drag.id, *drag.aimed.target));
}

ModuleLayout::Aim ModuleLayout::aim(const QString &id, QPoint at) const
{
    const Module *m = moduleOf(id);
    if (!m) return {};
    const ModuleSpec &spec = m->spec;
    const QRect root = rect();
    if (tray_ && spec.removable && tray_->geometry().contains(at)) return {Target{true}, tray_->geometry(), {}};

    // the edge a point is on: the dock it is over, else the nearest window edge
    Edge edge = Edge::Bottom;
    bool over = false;
    for (Edge e : Edges) {
        const Dock *dock = docks_[size_t(e)];
        if (dock->isVisible() && dock->geometry().contains(at)) {
            edge = e;
            over = true;
        }
    }
    if (!over) {
        const std::array<int, 4> distance = {at.y(), root.height() - at.y(), at.x(), root.width() - at.x()};
        int best = 1;
        for (int e = 0; e < 4; ++e)
            if (distance[e] < distance[best]) best = e;
        edge = Edges[best];
    }
    const bool across = horizontal(edge);
    const Dock *dock = docks_[size_t(edge)];
    const auto edgeBand = [&](int thickness) {
        if (across) return QRect(0, edge == Edge::Top ? 0 : root.height() - thickness, root.width(), thickness);
        return QRect(edge == Edge::Left ? 0 : root.width() - thickness, 0, thickness, root.height());
    };

    if (spec.panel) {
        const QString there = panelOn(layout_, specs_, edge);
        if (!there.isEmpty() && there != id) return {};
        QRect zone;
        if (!there.isEmpty() && dock->panel()) zone = QRect(dock->mapTo(this, dock->panel()->pos()), dock->panel()->size());
        else zone = edgeBand(qMin(panelSize(id, edge), across ? root.height() / 2 : root.width() / 2));
        return {Target{false, edge, Half::Start, {}}, zone, {}};
    }

    // where the strip is, or would be (next to the centre in a dock with a panel)
    const Strip *strip = dock->isVisible() ? dock->strip() : nullptr;
    QRect band;
    if (strip) band = QRect(strip->mapTo(this, QPoint(0, 0)), strip->size());
    else if (dock->isVisible()) {
        const QRect d = dock->geometry();
        band = across ? QRect(d.left(), edge == Edge::Bottom ? d.top() : d.bottom() + 1 - Band, d.width(), Band)
                      : QRect(edge == Edge::Right ? d.left() : d.right() + 1 - Band, d.top(), Band, d.height());
    } else band = edgeBand(Band);

    struct Item {
        QString id;
        Half half;
        QRect rect;
    };
    QList<Item> items;
    if (strip)
        for (Frame *frame : strip->frames())
            if (frame->id() != id && frame->half())
                items.append({frame->id(), *frame->half(), QRect(frame->mapTo(this, QPoint(0, 0)), frame->size())});
    const auto nearSide = [&](const QRect &r) { return across ? r.left() : r.top(); };
    const auto farSide = [&](const QRect &r) { return across ? r.right() + 1 : r.bottom() + 1; };
    const auto middle = [&](const QRect &r) { return (nearSide(r) + farSide(r)) / 2; };
    const int p = across ? at.x() : at.y();
    const int low = across ? band.left() : band.top();
    const int high = low + (across ? band.width() : band.height());
    QList<Item> startItems, endItems;
    for (const Item &item : items) (item.half == Half::Start ? startItems : endItems).append(item);
    const int startEdge = startItems.isEmpty() ? low : farSide(startItems.last().rect);
    const int endEdge = endItems.isEmpty() ? high : nearSide(endItems.first().rect);
    Target target{false, edge, Half::Start, {}};
    int line;
    const auto firstAfter = [&](const QList<Item> &list) -> const Item * {
        for (const Item &item : list)
            if (middle(item.rect) > p) return &item;
        return nullptr;
    };
    if (!startItems.isEmpty() && p <= startEdge) {
        const Item *before = firstAfter(startItems);
        target.before = before ? before->id : QString();
        line = before ? nearSide(before->rect) : startEdge;
    } else if (!endItems.isEmpty() && p >= endEdge) {
        const Item *before = firstAfter(endItems);
        target.half = Half::End;
        target.before = before ? before->id : QString();
        line = before ? nearSide(before->rect) : farSide(endItems.last().rect);
    } else if (p - startEdge <= endEdge - p) {
        line = startEdge;
    } else {
        target.half = Half::End;
        target.before = endItems.isEmpty() ? QString() : endItems.first().id;
        line = endEdge;
    }
    const QRect lineRect = across ? QRect(line - 1, band.top() + 4, 2, band.height() - 8)
                                  : QRect(band.left() + 4, line - 1, band.width() - 8, 2);
    return {target, band, lineRect};
}

int ModuleLayout::panelSize(const QString &id, Edge edge) const
{
    const QString key = id + (horizontal(edge) ? QStringLiteral(":h") : QStringLiteral(":v"));
    const int initial = id == transient_.id ? (horizontal(edge) ? transient_.initial.height() : transient_.initial.width())
                                            : panelSizeOf(edge).initial;
    return panelSizes_.value(key, initial);
}

void ModuleLayout::showTransient(QWidget *panel, const QString &id, Edge edge, QSize initial)
{
    if (transient_.panel && transient_.panel != panel) transient_.panel->deleteLater();
    panel->setParent(this);
    transient_ = {panel, id, edge, initial, true};
    rebuild();
}

void ModuleLayout::hideTransient()
{
    if (!transient_.shown) return;
    transient_.shown = false;
    rebuild();
}

std::optional<Edge> ModuleLayout::edgeOf(const QString &id) const
{
    const std::optional<Place> place = placeOf(layout_, id);
    if (!place || place->removed) return std::nullopt;
    return place->edge;
}

void ModuleLayout::setPanelSize(const QString &id, Edge edge, int size)
{
    const PanelSize &limits = panelSizeOf(edge);
    const int total = horizontal(edge) ? height() : width();
    const int most = qMax(limits.min, total - limits.centreReserve);
    const QString key = id + (horizontal(edge) ? QStringLiteral(":h") : QStringLiteral(":v"));
    panelSizes_[key] = qBound(limits.min, size, most);
    if (QWidget *panel = docks_[size_t(edge)]->panel()) {
        if (horizontal(edge)) panel->setFixedHeight(panelSizes_[key]);
        else panel->setFixedWidth(panelSizes_[key]);
    }
}

} // namespace layout
