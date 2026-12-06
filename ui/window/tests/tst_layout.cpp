// The module layer: the layout rules (ported with today's test, ui/editor/test/layoutRules.test.ts), and the layer
// drawn: editing turned on and off, a module dragged into the tray and back, the reset, the layout written as today's
// JSON. Runs without a screen (QT_QPA_PLATFORM=offscreen).

#include "../src/layout/module_layout.h"

#include <QAbstractButton>
#include <QApplication>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QLabel>
#include <QMouseEvent>
#include <QSignalSpy>
#include <QTest>

using namespace layout;

namespace {

QList<ModuleSpec> specs()
{
    return {
        {QStringLiteral("layout"), false, false, Edge::Bottom, Half::Start, 0},
        {QStringLiteral("size"), false, true, Edge::Bottom, Half::Start, 10},
        {QStringLiteral("format"), false, true, Edge::Bottom, Half::Start, 30},
        {QStringLiteral("history"), false, true, Edge::Bottom, Half::End, 10},
        {QStringLiteral("actions"), false, false, Edge::Bottom, Half::End, 20},
        {QStringLiteral("symbols"), true, true, Edge::Right, Half::Start, 0},
    };
}

QStringList list(std::initializer_list<const char *> ids)
{
    QStringList out;
    for (const char *id : ids) out.append(QString::fromLatin1(id));
    return out;
}

QJsonValue json(const char *text)
{
    return QJsonDocument::fromJson(QByteArray(text)).object();
}

// a mouse event sent to what a press on a module reaches while editing
void mouse(QWidget *target, QEvent::Type type, QPoint global)
{
    QMouseEvent event(type, target->mapFromGlobal(QPointF(global)), QPointF(global), Qt::LeftButton,
                      type == QEvent::MouseButtonRelease ? Qt::NoButton : Qt::LeftButton, Qt::NoModifier);
    QApplication::sendEvent(target, &event);
}

// A window with labelled modules and a centre.
struct Shown {
    // the layer owns its centre
    ModuleLayout *layer;
    explicit Shown()
    {
        QList<Module> modules;
        for (const ModuleSpec &spec : specs()) {
            if (spec.id == QStringLiteral("layout")) continue;
            modules.append({spec, spec.id, [id = spec.id](Qt::Orientation) {
                                auto *label = new QLabel(id);
                                label->setMinimumSize(40, 24);
                                return label;
                            }});
        }
        layer = new ModuleLayout(modules, specs().first(), new QWidget);
        layer->resize(800, 500);
        layer->show();
    }
    ~Shown() { delete layer; }
};

} // namespace

class Layout : public QObject {
    Q_OBJECT

private slots:
    void theDefaultLayoutFollowsEachModulesPlaceAndOrder()
    {
        const WindowLayout layout = defaultLayout(specs());
        QCOMPARE(layout.bottom.start, list({"layout", "size", "format"}));
        QCOMPARE(layout.bottom.end, list({"history", "actions"}));
        QCOMPARE(layout.right.start, list({"symbols"}));
        QVERIFY(layout.removed.isEmpty());
    }

    void aStoredLayoutDropsWhatTheWindowDoesNotKnowAndPlacesWhatItLacks()
    {
        const WindowLayout layout = normalizeLayout(json(R"({"left": {"start": ["format", "gone", "format", "symbols"], "end": ["history"]},
            "top": {"start": ["symbols"]}, "removed": ["actions", "size"]})"),
                                                    specs());
        // a repeated id: its first place wins (edges are read top, bottom, left, right)
        QCOMPARE(layout.left.start, list({"format"}));
        QCOMPARE(layout.left.end, list({"history"}));
        QCOMPARE(layout.top.start, list({"symbols"}));
        QCOMPARE(layout.removed, list({"size"}));
        // the layout button was not named and Insert cannot be removed: both are back at their default place
        QCOMPARE(layout.bottom.start, list({"layout"}));
        QCOMPARE(layout.bottom.end, list({"actions"}));
        QVERIFY(normalizeLayout(QJsonValue(QStringLiteral("damaged")), specs()) == defaultLayout(specs()));
    }

    void aModuleMovesToAnEdgesHalfBeforeAModuleOrAtItsEndOrIntoTheTray()
    {
        const WindowLayout start = defaultLayout(specs());
        const WindowLayout left = moveModule(start, specs(), QStringLiteral("format"), {false, Edge::Left, Half::Start, {}});
        QCOMPARE(left.left.start, list({"format"}));
        QCOMPARE(left.bottom.start, list({"layout", "size"}));
        const WindowLayout before =
            moveModule(left, specs(), QStringLiteral("history"), {false, Edge::Left, Half::Start, QStringLiteral("format")});
        QCOMPARE(before.left.start, list({"history", "format"}));
        const WindowLayout removed = moveModule(before, specs(), QStringLiteral("size"), {true});
        QCOMPARE(removed.removed, list({"size"}));
        const WindowLayout back =
            moveModule(removed, specs(), QStringLiteral("size"), {false, Edge::Bottom, Half::End, QStringLiteral("actions")});
        QCOMPARE(back.bottom.end, list({"size", "actions"}));
        QVERIFY(back.removed.isEmpty());
    }

    void aPanelGoesOnAnyEdgeOnePanelPerEdge()
    {
        const WindowLayout start = defaultLayout(specs());
        const WindowLayout bottom = moveModule(start, specs(), QStringLiteral("symbols"), {false, Edge::Bottom, Half::Start, {}});
        QCOMPARE(bottom.bottom.start, list({"layout", "size", "format", "symbols"}));
        QVERIFY(bottom.right.start.isEmpty());
        QList<ModuleSpec> two = specs();
        two.append({QStringLiteral("tiles"), true, true, Edge::Left, Half::Start, 0});
        const WindowLayout both = defaultLayout(two);
        QVERIFY(moveModule(both, two, QStringLiteral("tiles"), {false, Edge::Right, Half::Start, {}}) == both);
        // a stored layout with two panels on one edge keeps the first; the other goes to its default place
        const WindowLayout stored = normalizeLayout(json(R"({"right": {"start": ["symbols", "tiles"]}})"), two);
        QCOMPARE(stored.right.start, list({"symbols"}));
        QCOMPARE(stored.left.start, list({"tiles"}));
    }

    void movesAModuleCannotMakeAreRefused()
    {
        const WindowLayout start = defaultLayout(specs());
        QVERIFY(moveModule(start, specs(), QStringLiteral("actions"), {true}) == start);
        QVERIFY(moveModule(start, specs(), QStringLiteral("unknown"), {true}) == start);
    }

    void theLayoutIsWrittenAsTodaysJson()
    {
        const WindowLayout layout = moveModule(defaultLayout(specs()), specs(), QStringLiteral("size"), {true});
        const QJsonObject object = layout.toJson().toObject();
        QCOMPARE(object[QStringLiteral("removed")].toArray().size(), 1);
        QCOMPARE(object[QStringLiteral("bottom")][QStringLiteral("start")].toArray().size(), 2);
        // and read back as it was
        QVERIFY(normalizeLayout(layout.toJson(), specs()) == layout);
    }

    void aModuleIsDraggedIntoTheTrayAndTheResetBringsItBack()
    {
        Shown s;
        QVERIFY(QTest::qWaitForWindowExposed(s.layer));
        QSignalSpy changed(s.layer, &ModuleLayout::layoutChanged);
        s.layer->setEditing(true);
        // the modules made anew are laid out
        QApplication::processEvents();
        QVERIFY(s.layer->tray() && s.layer->tray()->isVisible());
        QWidget *size = s.layer->moduleWidget(QStringLiteral("size"));
        QVERIFY(size);
        // what a press on a module reaches while editing: the cover over it
        QWidget *cover = size->childAt(size->rect().center());
        QVERIFY(cover);
        const QPoint from = size->mapToGlobal(size->rect().center());
        const QPoint to = s.layer->tray()->mapToGlobal(s.layer->tray()->rect().center());
        mouse(cover, QEvent::MouseButtonPress, from);
        mouse(cover, QEvent::MouseMove, from + QPoint(10, -10));
        mouse(cover, QEvent::MouseMove, to);
        mouse(cover, QEvent::MouseButtonRelease, to);
        QCOMPARE(s.layer->windowLayout().removed, list({"size"}));
        QCOMPARE(changed.count(), 1);
        QCOMPARE(changed.last().first().toJsonValue().toObject()[QStringLiteral("removed")].toArray().size(), 1);
        QApplication::processEvents();
        // a module that cannot be removed stays
        QWidget *actions = s.layer->moduleWidget(QStringLiteral("actions"));
        QWidget *actionsCover = actions->childAt(actions->rect().center());
        const QPoint at = actions->mapToGlobal(actions->rect().center());
        const QPoint tray = s.layer->tray()->mapToGlobal(s.layer->tray()->rect().center());
        mouse(actionsCover, QEvent::MouseButtonPress, at);
        mouse(actionsCover, QEvent::MouseMove, tray);
        mouse(actionsCover, QEvent::MouseButtonRelease, tray);
        QCOMPARE(s.layer->windowLayout().removed, list({"size"}));
        // the reset: the default layout, written as none
        QAbstractButton *reset = nullptr;
        for (auto *button : s.layer->tray()->findChildren<QAbstractButton *>())
            if (button->isEnabled() && button->accessibleName() == button->toolTip()) reset = button;
        QVERIFY(reset);
        reset->click();
        QVERIFY(s.layer->windowLayout() == defaultLayout(specs()));
        QVERIFY(changed.last().first().toJsonValue().isNull());
    }

    void aModuleIsDraggedToAnotherEdge()
    {
        Shown s;
        QVERIFY(QTest::qWaitForWindowExposed(s.layer));
        s.layer->setEditing(true);
        // the modules made anew are laid out
        QApplication::processEvents();
        QWidget *format = s.layer->moduleWidget(QStringLiteral("format"));
        QWidget *cover = format->childAt(format->rect().center());
        const QPoint from = format->mapToGlobal(format->rect().center());
        // near the window's top edge
        const QPoint to = s.layer->mapToGlobal(QPoint(s.layer->width() / 2, 6));
        mouse(cover, QEvent::MouseButtonPress, from);
        mouse(cover, QEvent::MouseMove, from + QPoint(0, -20));
        mouse(cover, QEvent::MouseMove, to);
        mouse(cover, QEvent::MouseButtonRelease, to);
        QCOMPARE(s.layer->windowLayout().top.start + s.layer->windowLayout().top.end, list({"format"}));
        QApplication::processEvents();
        QVERIFY(s.layer->moduleWidget(QStringLiteral("format"))->mapTo(s.layer, QPoint(0, 0)).y() < 50);
    }

    void escapeEndsEditing()
    {
        Shown s;
        QVERIFY(QTest::qWaitForWindowExposed(s.layer));
        s.layer->setEditing(true);
        // the modules made anew are laid out
        QApplication::processEvents();
        QTest::keyClick(s.layer, Qt::Key_Escape);
        QVERIFY(!s.layer->editing());
        QVERIFY(!s.layer->tray());
    }
};

QTEST_MAIN(Layout)
#include "tst_layout.moc"
