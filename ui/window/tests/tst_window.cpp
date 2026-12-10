// The editor window: its modules at their places, a symbol panel button inserting, the right-click menu's matrix
// picker inserting, the colours and the sizes, Insert answering with the formula (or a message when it is empty or
// refused), the layout kept in a settings file and read back. Runs without a screen (QT_QPA_PLATFORM=offscreen). With
// WINDOW_TEST_PICTURES set to a folder, the pictures it looks at are saved there (for a review page); with
// WINDOW_TEST_LANGUAGE=zh the window shows Chinese.

#include "../src/controls/button.h"
#include "../src/controls/menu_item.h"
#include "../src/controls/floating_box.h"
#include "../src/editor/editor_window.h"
#include "../src/editor/popup.h"
#include "../src/editor/symbol_panel.h"
#include "../src/formula/formula_rows.h"
#include "../src/language.h"
#include "../src/layout/module_layout.h"
#include "../src/recognition/recognizer.h"
#include "../src/texts.h"

#include <QAbstractButton>
#include <QApplication>
#include <QClipboard>
#include <QMimeData>
#include <QDir>
#include <QJsonDocument>
#include <QJsonObject>
#include <QLabel>
#include <QMap>
#include <climits>
#include <QSignalSpy>
#include <QTemporaryDir>
#include <QTest>
#include <app_ffi.h>

using namespace editor;

namespace {

void picture(QWidget &w, const char *name)
{
    const QString dir = qEnvironmentVariable("WINDOW_TEST_PICTURES");
    if (!dir.isEmpty()) w.grab().save(QDir(dir).filePath(QStringLiteral("%1.png").arg(QLatin1StringView(name))));
}

// The window shown with no stored layout.
struct Shown {
    EditorWindow window{{}};
    explicit Shown(const char *latex = "")
    {
        window.open(QString::fromUtf8(latex));
        window.show();
        window.activateWindow();
    }
};

// The windows other than the given one that show while it lives.
struct OtherWindowsShown : QObject {
    QWidget *own;
    QStringList shown;
    explicit OtherWindowsShown(QWidget *window) : own(window) { qApp->installEventFilter(this); }
    bool eventFilter(QObject *object, QEvent *event) override
    {
        auto *widget = qobject_cast<QWidget *>(object);
        if (event->type() == QEvent::Show && widget && widget->isWindow() && widget != own)
            shown.append(QString::fromLatin1(widget->metaObject()->className()) + QLatin1Char(' ') + widget->accessibleName());
        return false;
    }
};

// The presses that reach a widget (also those its children pass on to it).
struct PressesReaching : QObject {
    int count = 0;
    explicit PressesReaching(QWidget *widget) { widget->installEventFilter(this); }
    bool eventFilter(QObject *, QEvent *event) override
    {
        if (event->type() == QEvent::MouseButtonPress) ++count;
        return false;
    }
};

editor::Popup *openPopup(QWidget &window)
{
    QApplication::processEvents();
    const auto popups = window.findChildren<editor::Popup *>();
    for (auto *popup : popups)
        if (popup->isVisible()) return popup;
    return nullptr;
}

} // namespace

class Window : public QObject {
    Q_OBJECT

private slots:
    void initTestCase()
    {
        if (qEnvironmentVariable("WINDOW_TEST_LANGUAGE") == QStringLiteral("zh"))
            language::install(*qApp, language::Shown::Chinese);
    }

    void theModulesStandAtTheirPlaces()
    {
        Shown s;
        QVERIFY(QTest::qWaitForWindowExposed(&s.window));
        const auto &layout = s.window.modules()->windowLayout();
        QCOMPARE(layout.right.start, QStringList{QStringLiteral("symbols")});
        QCOMPARE(layout.bottom.end, (QStringList{QStringLiteral("history"), QStringLiteral("actions")}));
        QCOMPARE(layout.bottom.start,
                 (QStringList{QStringLiteral("layout"), QStringLiteral("alignment"), QStringLiteral("format"), QStringLiteral("source"),
                              QStringLiteral("numbering")}));
        picture(s.window, "window");
    }

    void everyModuleGoesOnEveryEdge()
    {
        using namespace layout;
        const std::array<std::pair<Edge, const char *>, 4> edges = {
            {{Edge::Top, "edge-top"}, {Edge::Left, "edge-left"}, {Edge::Right, "edge-right"}, {Edge::Bottom, "edge-bottom"}}};
        for (const auto &[edge, name] : edges) {
            // every module on one edge: the tools from its start (the actions at its end), the symbols its panel
            WindowLayout stored;
            stored.at(edge).start = {QStringLiteral("layout"), QStringLiteral("alignment"),
                                     QStringLiteral("format"), QStringLiteral("source"), QStringLiteral("numbering"),
                                     QStringLiteral("history"), QStringLiteral("symbols")};
            stored.at(edge).end = {QStringLiteral("actions")};
            EditorWindow shown({[&] { return stored.toJson(); }, {}});
            shown.open(QStringLiteral("\\int_0^1 \\frac{x^2}{\\sqrt{1+x^2}}\\,\\mathrm{d}x"));
            shown.show();
            QVERIFY(QTest::qWaitForWindowExposed(&shown));
            QApplication::processEvents();
            QVERIFY(shown.modules()->windowLayout() == stored);
            for (const QString &id : stored.at(edge).start + stored.at(edge).end) QVERIFY(shown.modules()->moduleWidget(id));
            picture(shown, name);
        }
    }

    void aSymbolPanelButtonInserts()
    {
        Shown s;
        QVERIFY(QTest::qWaitForWindowExposed(&s.window));
        auto *grid = s.window.findChild<TemplateGrid *>();
        QVERIFY(grid);
        const QRect frac = grid->cellOf(QStringLiteral("frac"));
        QVERIFY(!frac.isNull());
        QTest::mouseClick(grid, Qt::LeftButton, {}, frac.center());
        QVERIFY(s.window.rows()->latex().startsWith(QStringLiteral("\\frac")));
    }

    void theTabsStandInEvenRowsByWidth()
    {
        SymbolPanel panel(Qt::Vertical, formula::Letter::ComputerModern, 0, [](int) {});
        panel.show();
        QVERIFY(QTest::qWaitForWindowExposed(&panel));
        const auto rows = [&panel](int width) {
            panel.resize(width, 400);
            QApplication::processEvents();
            QMap<int, int> perRow;
            int left = INT_MAX, right = 0;
            QWidget *strip = nullptr;
            for (auto *b : panel.findChildren<controls::Button *>()) {
                perRow[b->y()] += 1;
                left = qMin(left, b->x());
                right = qMax(right, b->x() + b->width());
                strip = b->parentWidget();
                // every tab whole in the strip, and the strip above the templates
                if (!strip->rect().contains(b->geometry())) return QList<int>{-2};
                if (strip->geometry().bottom() >= panel.grid()->mapTo(&panel, QPoint(0, 0)).y()) return QList<int>{-3};
            }
            // the rows across the whole width, edge to edge with the templates under them (no gap at either side)
            if (left > 6 || strip->width() - right > 6) return QList<int>{-1};
            return perRow.values();
        };
        QCOMPARE(rows(480), (QList<int>{12}));
        QCOMPARE(rows(252), (QList<int>{6, 6}));
        QCOMPARE(rows(210), (QList<int>{4, 4, 4}));
    }

    void theCardsFillEveryRowWithoutAGap()
    {
        SymbolPanel panel(Qt::Vertical, formula::Letter::ComputerModern, 0, [](int) {});
        panel.show();
        QVERIFY(QTest::qWaitForWindowExposed(&panel));
        TemplateGrid *grid = panel.grid();
        for (const int width : {220, 252, 330, 480})
            for (int tab = 0; tab < panel.tabCount(); ++tab) {
                panel.resize(width, 600);
                grid->setTab(tab);
                // the scroll bar coming or going narrows the grid once more
                QTest::qWait(30);
                size_t count = 0;
                const TtTemplate *list = tt_toolbar_templates(size_t(tab), &count);
                QMap<int, QList<QRect>> rows;
                int single = 0;
                for (size_t i = 0; i < count; ++i) {
                    const QRect cell = grid->cellOf(QString::fromUtf8(list[i].id));
                    rows[cell.top()].append(cell);
                    if (!list[i].wide) single = cell.width();
                }
                const QString where = QStringLiteral("tab %1 at %2 px").arg(tab).arg(width);
                for (auto row = rows.begin(); row != rows.end(); ++row) {
                    QList<QRect> cells = row.value();
                    std::sort(cells.begin(), cells.end(), [](const QRect &a, const QRect &b) { return a.left() < b.left(); });
                    // from the left edge, one card against the next, one height, one cell or two
                    QVERIFY2(cells.first().left() == 0, qPrintable(where));
                    for (int k = 0; k < cells.size(); ++k) {
                        QVERIFY2(cells[k].height() == cells.first().height(), qPrintable(where));
                        QVERIFY2(qAbs(cells[k].width() - single) <= 1 || qAbs(cells[k].width() - 2 * single) <= 2, qPrintable(where));
                        if (k > 0) QVERIFY2(qAbs(cells[k].left() - cells[k - 1].right() - 1) <= 1, qPrintable(where));
                    }
                    // every row but the last to the right edge
                    if (std::next(row) != rows.end())
                        QVERIFY2(qAbs(cells.last().right() + 1 - grid->width()) <= 1,
                                 qPrintable(where + QStringLiteral(": row at %1 ends at %2 of %3, %4 cards")
                                                        .arg(row.key()).arg(cells.last().right() + 1).arg(grid->width()).arg(cells.size())));
                }
            }
    }

    void theBarsControlsArePicturesThatKeepTheirNames()
    {
        Shown s;
        QVERIFY(QTest::qWaitForWindowExposed(&s.window));
        const auto named = [&s](const QString &name) {
            for (auto *b : s.window.findChildren<controls::Button *>())
                if (b->isVisible() && b->accessibleName() == name) return b;
            return static_cast<controls::Button *>(nullptr);
        };
        // no words on them: their names are for the tooltip, the test door and screen readers
        for (const QString &name : {Texts::inlineMark(), Texts::displayMark(), Texts::insert()}) {
            controls::Button *b = named(name);
            QVERIFY2(b, qPrintable(name));
            QVERIFY2(b->toolTip().startsWith(name), qPrintable(name));
            QVERIFY2(b->text().isEmpty() || b->width() < 60, qPrintable(name));
        }
        QCOMPARE(named(Texts::insert())->toolTip(), Texts::withShortcut(Texts::insert(), QStringLiteral("Enter")));
        // one size with the bar's other icon buttons: Insert stands out by its ink, not its size
        QCOMPARE(named(Texts::insert())->size(), named(Texts::inlineMark())->size());
        QCOMPARE(named(Texts::insert())->size(), named(Texts::undo())->size());
        // Insert answers to a click as before
        QSignalSpy inserted(&s.window, &EditorWindow::inserted);
        s.window.open(QStringLiteral("x"));
        // the bar is made again with the formula
        QApplication::processEvents();
        controls::Button *insert = named(Texts::insert());
        QVERIFY(insert);
        insert->click();
        QCOMPARE(inserted.count(), 1);
    }

    void theRightClickMenuInsertsAMatrix()
    {
        Shown s;
        QVERIFY(QTest::qWaitForWindowExposed(&s.window));
        QTest::mouseClick(s.window.rows(), Qt::RightButton, {}, QPoint(100, 30));
        editor::Popup *menu = openPopup(s.window);
        QVERIFY(menu);
        auto *item = menu->findChild<controls::MenuItem *>();
        QVERIFY(item);
        item->click();
        QApplication::processEvents();
        editor::Popup *picker = nullptr;
        for (auto *popup : s.window.findChildren<editor::Popup *>())
            if (popup != menu && popup->isVisible()) picker = popup;
        QVERIFY(picker);
        picture(s.window, "matrix-picker");
        // the grid: the 5 × 5 cells of 24 px; 2 rows by 3 columns
        QWidget *grid = nullptr;
        for (auto *w : picker->findChildren<QWidget *>())
            if (w->accessibleName() == Texts::matrixRowsAndColumns()) grid = w;
        QVERIFY(grid);
        const QPoint cell(2 * 24 + 12, 1 * 24 + 12);
        QTest::mouseMove(grid, cell);
        QMouseEvent move(QEvent::MouseMove, QPointF(cell), grid->mapToGlobal(QPointF(cell)), Qt::NoButton, Qt::NoButton, Qt::NoModifier);
        QApplication::sendEvent(grid, &move);
        // the press stays in the picker: one reaching the panel would move the panel and take the release
        PressesReaching panel(&s.window);
        QTest::mouseClick(grid, Qt::LeftButton, {}, cell);
        QCOMPARE(panel.count, 0);
        QCOMPARE(s.window.rows()->latex(),
                 QStringLiteral("\\begin{bmatrix}\\placeholder{} & \\placeholder{} & \\placeholder{}\\\\ \\placeholder{} & "
                                "\\placeholder{} & \\placeholder{}\\end{bmatrix}"));
        QApplication::processEvents();
        QVERIFY(!openPopup(s.window));
    }

    void aPressOnTheRowsClosesTheRightClickMenu()
    {
        Shown s;
        QVERIFY(QTest::qWaitForWindowExposed(&s.window));
        QTest::mouseClick(s.window.rows(), Qt::RightButton, {}, QPoint(100, 30));
        QVERIFY(openPopup(s.window));
        // left of the menu (it opens right of and below the point)
        QTest::mouseClick(s.window.rows(), Qt::LeftButton, {}, QPoint(20, 20));
        QVERIFY(!openPopup(s.window));
        // right-clicks one after another: one menu, at the last
        QTest::mouseClick(s.window.rows(), Qt::RightButton, {}, QPoint(100, 30));
        QTest::mouseClick(s.window.rows(), Qt::RightButton, {}, QPoint(20, 20));
        QApplication::processEvents();
        int open = 0;
        for (auto *popup : s.window.findChildren<editor::Popup *>())
            if (popup->isVisible()) ++open;
        QCOMPARE(open, 1);
    }

    void theFontColourIconColoursTheSelection()
    {
        Shown s("ab");
        QVERIFY(QTest::qWaitForWindowExposed(&s.window));
        QTest::keyClick(s.window.rows(), Qt::Key_A, Qt::ControlModifier);
        QAbstractButton *icon = nullptr;
        for (auto *b : s.window.findChildren<QAbstractButton *>())
            if (b->accessibleName() == Texts::fontColour() && b->isVisible()) icon = b;
        QVERIFY(icon);
        icon->click();
        QVERIFY(s.window.rows()->latex().contains(QStringLiteral("color")));
        // the colours open from the pointer beside it
        for (auto *b : s.window.findChildren<QAbstractButton *>())
            if (b->accessibleName() == Texts::coloursOf(Texts::fontColour()) && b->isVisible()) b->click();
        QVERIFY(openPopup(s.window));
        picture(s.window, "colours");
    }

    void insertAnswersWithTheFormulaOrAMessage()
    {
        Shown s;
        QVERIFY(QTest::qWaitForWindowExposed(&s.window));
        QSignalSpy inserted(&s.window, &EditorWindow::inserted);
        QTest::keyClick(s.window.rows(), Qt::Key_Return);
        QCOMPARE(inserted.count(), 0);
        QCOMPARE(s.window.message(), Texts::enterAFormula());
        QTest::keyClicks(s.window.rows(), QStringLiteral("x+1"));
        QTest::keyClick(s.window.rows(), Qt::Key_Return);
        QCOMPARE(inserted.count(), 1);
        QCOMPARE(inserted.first().at(0).toString(), QStringLiteral("x+1"));
        QCOMPARE(inserted.first().at(1).value<EditorWindow::Mark>(), EditorWindow::Mark::Inline);
        // no second insert while the first is written
        QTest::keyClick(s.window.rows(), Qt::Key_Return);
        QCOMPARE(inserted.count(), 1);
        // refused: the reason shows, and Insert works again
        s.window.refuse(QStringLiteral("the document is read-only"));
        QCOMPARE(s.window.message(), QStringLiteral("the document is read-only"));
        QTest::keyClick(s.window.rows(), Qt::Key_Return);
        QCOMPARE(inserted.count(), 2);
        // written: a new formula empties the panel, and no message (not even an empty one) stays
        s.window.written();
        QCOMPARE(s.window.rows()->latex(), QString());
        QVERIFY(!s.window.findChild<controls::FloatingBox *>(QStringLiteral("message"), Qt::FindDirectChildrenOnly));
    }

    void enterInsertsAndShiftEnterStartsANewLine()
    {
        Shown s;
        QVERIFY(QTest::qWaitForWindowExposed(&s.window));
        QSignalSpy inserted(&s.window, &EditorWindow::inserted);
        QTest::keyClicks(s.window.rows(), QStringLiteral("a=b"));
        QTest::keyClick(s.window.rows(), Qt::Key_Return, Qt::ShiftModifier);
        QCOMPARE(inserted.count(), 0);
        QCOMPARE(s.window.rows()->rowCount(), 2);
        QTest::keyClicks(s.window.rows(), QStringLiteral("c"));
        // a command being typed: Enter puts its candidate in, and does not insert
        QTest::keyClicks(s.window.rows(), QStringLiteral("+\\alph"));
        QTest::keyClick(s.window.rows(), Qt::Key_Return);
        QCOMPARE(inserted.count(), 0);
        QVERIFY(s.window.rows()->latex().contains(QStringLiteral("\\alpha")));
        QTest::keyClick(s.window.rows(), Qt::Key_Return);
        QCOMPARE(inserted.count(), 1);
        QVERIFY(inserted.first().at(0).toString().startsWith(QStringLiteral("\\begin{aligned}")));
        // Ctrl+Enter inserts too (from the LaTeX source, where Enter starts a line)
        s.window.refuse(QStringLiteral("again"));
        QTest::keyClick(s.window.rows(), Qt::Key_Return, Qt::ControlModifier);
        QCOMPARE(inserted.count(), 2);
    }

    void aScriptKeepsWhatIsTypedUntilTheCaretLeavesIt()
    {
        // the input switches' defaults: a superscript and a subscript are not left by themselves
        Shown s;
        QVERIFY(QTest::qWaitForWindowExposed(&s.window));
        QTest::keyClicks(s.window.rows(), QStringLiteral("x^2+1"));
        QCOMPARE(s.window.rows()->latex(), QStringLiteral("x^{2+1}"));
        // switched on (the settings), the caret leaves after one character
        formula::InputSwitches input;
        input.exitSuperscript = true;
        s.window.setInput(input);
        s.window.open(QString());
        QTest::keyClicks(s.window.rows(), QStringLiteral("x^2+1"));
        QCOMPARE(s.window.rows()->latex(), QStringLiteral("x^2+1"));
    }

    void aNewPanelTakesTypingAtOnce()
    {
        // as the program opens it: no formula given, only what the caret is at
        EditorWindow panel{{}};
        panel.showNew(EditorWindow::Mark::Inline);
        panel.show();
        panel.activateWindow();
        QVERIFY(QTest::qWaitForWindowExposed(&panel));
        panel.rows()->setFocus();
        QTest::keyClicks(panel.rows(), QStringLiteral("x+1"));
        QCOMPARE(panel.rows()->latex(), QStringLiteral("x+1"));
    }

    void inlineOrDisplayIsChosenAndADisplayFormulaNumbered()
    {
        Shown s;
        QVERIFY(QTest::qWaitForWindowExposed(&s.window));
        const auto button = [&](const QString &name) -> QAbstractButton * {
            // the modules are made again on the next turn
            QApplication::processEvents();
            for (auto *b : s.window.findChildren<QAbstractButton *>())
                if (b->isVisible() && (b->text() == name || b->accessibleName() == name)) return b;
            return nullptr;
        };
        // set from the caret: inline, no number toggle
        s.window.showNew(EditorWindow::Mark::Inline);
        QVERIFY(button(Texts::inlineMark()) && button(Texts::displayMark()));
        QVERIFY(!button(Texts::numbering()));
        // display: the number toggle shows beside the LaTeX button, off
        button(Texts::displayMark())->click();
        QCOMPARE(s.window.mark(), EditorWindow::Mark::Display);
        QAbstractButton *number = button(Texts::numbering());
        QVERIFY(number);
        number->click();
        QCOMPARE(s.window.mark(), EditorWindow::Mark::Numbered);
        picture(s.window, "panel-numbered");
        // display chosen again keeps the number; inline has none
        button(Texts::displayMark())->click();
        QCOMPARE(s.window.mark(), EditorWindow::Mark::Numbered);
        button(Texts::inlineMark())->click();
        QCOMPARE(s.window.mark(), EditorWindow::Mark::Inline);
        QVERIFY(!button(Texts::numbering()));
        // the numbered-equation button's panel: display, numbered
        s.window.showNew(EditorWindow::Mark::Numbered);
        QVERIFY(button(Texts::numbering()));
        QCOMPARE(s.window.mark(), EditorWindow::Mark::Numbered);
    }

    void theCaretMovingOnShowsNoOtherWindow()
    {
        // from an equation of the document to a new formula of each shape, and back: the modules made again, none of
        // their parts a window of its own (the number toggle flashed up as one, 2026-12-08)
        Shown s;
        QVERIFY(QTest::qWaitForWindowExposed(&s.window));
        OtherWindowsShown others(&s.window);
        for (const EditorWindow::Mark mark : {EditorWindow::Mark::Display, EditorWindow::Mark::Numbered, EditorWindow::Mark::Inline}) {
            s.window.showEquation(QStringLiteral("x^{2}"));
            QApplication::processEvents();
            s.window.showNew(mark);
            QApplication::processEvents();
        }
        s.window.showUnreadable(QStringLiteral("not readable"));
        QApplication::processEvents();
        s.window.showNew(EditorWindow::Mark::Display);
        QApplication::processEvents();
        QVERIFY2(others.shown.isEmpty(), qPrintable(others.shown.join(QStringLiteral(", "))));
    }

    void anEquationOfTheDocumentIsEditedAndTheUsersFormulaComesBack()
    {
        Shown s;
        QVERIFY(QTest::qWaitForWindowExposed(&s.window));
        QTest::keyClicks(s.window.rows(), QStringLiteral("a+b"));
        s.window.showEquation(QStringLiteral("x^{2}"));
        QVERIFY(s.window.editing());
        QCOMPARE(s.window.rows()->latex(), QStringLiteral("x^{2}"));
        // Update, neither inline nor display (the modules are made again on the next turn)
        QApplication::processEvents();
        bool update = false;
        bool shape = false;
        for (auto *b : s.window.findChildren<QAbstractButton *>()) {
            if (!b->isVisible()) continue;
            if (b->text() == Texts::update()) update = true;
            if (b->text() == Texts::inlineMark() || b->text() == Texts::displayMark()) shape = true;
        }
        QVERIFY(update && !shape);
        picture(s.window, "panel-update");
        // written: an edited equation stays
        QSignalSpy inserted(&s.window, &EditorWindow::inserted);
        QTest::keyClick(s.window.rows(), Qt::Key_Return);
        QCOMPARE(inserted.count(), 1);
        s.window.written();
        QCOMPARE(s.window.rows()->latex(), QStringLiteral("x^{2}"));
        // the caret leaves the equation: the user's own formula is back
        s.window.showNew(EditorWindow::Mark::Inline);
        QVERIFY(!s.window.editing());
        QCOMPARE(s.window.rows()->latex(), QStringLiteral("a+b"));
        // an equation that cannot be read: its reason, nothing to update
        s.window.showUnreadable(QStringLiteral("not readable"));
        QCOMPARE(s.window.message(), QStringLiteral("not readable"));
        QTest::keyClick(s.window.rows(), Qt::Key_Return);
        QCOMPARE(inserted.count(), 1);
        s.window.showNew(EditorWindow::Mark::Inline);
        QCOMPARE(s.window.rows()->latex(), QStringLiteral("a+b"));
    }

    void escapeGoesBackToTheDocumentAndCloseClosesThePanel()
    {
        Shown s;
        QVERIFY(QTest::qWaitForWindowExposed(&s.window));
        QSignalSpy left(&s.window, &EditorWindow::left);
        QSignalSpy closed(&s.window, &EditorWindow::closed);
        QTest::keyClick(s.window.rows(), Qt::Key_Escape);
        QCOMPARE(left.count(), 1);
        for (auto *b : s.window.findChildren<QAbstractButton *>())
            if (b->accessibleName() == Texts::closePanel() && b->isVisible()) b->click();
        QCOMPARE(closed.count(), 1);
        QVERIFY(!s.window.isVisible());
    }

    void theMainWindowCopiesEveryRow()
    {
        // (the offscreen platform keeps its own clipboard)
        recognition::Recognizer recognizer;
        EditorWindow shown({}, EditorWindow::Purpose::Copy, &recognizer);
        shown.open(QStringLiteral("a+1"));
        shown.show();
        QVERIFY(QTest::qWaitForWindowExposed(&shown));
        QSignalSpy inserted(&shown, &EditorWindow::inserted);
        QTest::keyClick(shown.rows(), Qt::Key_S, Qt::ControlModifier);
        QCOMPARE(inserted.count(), 0);
        QCOMPARE(QGuiApplication::clipboard()->mimeData()->data(QStringLiteral("application/x-latex")), QByteArray("a+1"));
        QCOMPARE(shown.message(), Texts::copied());
        // no Insert or close in the main window: Copy only
        bool insert = false;
        for (auto *b : shown.findChildren<QAbstractButton *>())
            if (b->text() == Texts::insert() || b->accessibleName() == Texts::closePanel()) insert = true;
        QVERIFY(!insert);
        picture(shown, "main-window");
    }

    void theLayoutIsKeptInTheSettingsFileAndReadBack()
    {
        QTemporaryDir dir;
        const QByteArray path = QDir(dir.path()).filePath(QStringLiteral("settings.json")).toUtf8();
        const QByteArray window("editor");
        const EditorWindow::LayoutStore store{
            [&] {
                char *json = tt_layout_read(path.constData(), window.constData());
                const QJsonValue value = json ? QJsonDocument::fromJson(QByteArray(json)).object() : QJsonValue();
                tt_string_free(json);
                return value;
            },
            [&](const QJsonValue &layout) {
                const QByteArray json = QJsonDocument(layout.toObject()).toJson(QJsonDocument::Compact);
                QVERIFY(tt_layout_write(path.constData(), window.constData(), layout.isNull() ? nullptr : json.constData()));
            }};
        {
            // today's JSON: the symbols on the bottom, the history removed
            const QByteArray stored =
                R"({"top":{"start":[],"end":[]},"bottom":{"start":["layout","alignment","format","symbols"],"end":["actions"]},)"
                R"("left":{"start":[],"end":[]},"right":{"start":[],"end":[]},"removed":["history"]})";
            QVERIFY(tt_layout_write(path.constData(), window.constData(), stored.constData()));
        }
        EditorWindow shown(store);
        shown.open(QString());
        shown.show();
        QVERIFY(QTest::qWaitForWindowExposed(&shown));
        const auto &layout = shown.modules()->windowLayout();
        QCOMPARE(layout.removed, QStringList{QStringLiteral("history")});
        QVERIFY(layout.bottom.start.contains(QStringLiteral("symbols")));
        QVERIFY(layout.right.start.isEmpty());
        picture(shown, "symbols-bottom");
        // editing: the tray holds the history; the reset writes the default (no layout in the file)
        shown.modules()->setEditing(true);
        QApplication::processEvents();
        picture(shown, "editing");
        QAbstractButton *reset = nullptr;
        for (auto *b : shown.modules()->tray()->findChildren<QAbstractButton *>())
            if (b->accessibleName() == Texts::defaultLayout()) reset = b;
        QVERIFY(reset && reset->isEnabled());
        reset->click();
        char *json = tt_layout_read(path.constData(), window.constData());
        QVERIFY(!json);
    }
};

QTEST_MAIN(Window)
#include "tst_window.moc"
