// The editor window: its modules at their places, a symbol panel button inserting, the right-click menu's matrix
// picker inserting, the colours and the sizes, Insert answering with the formula (or a message when it is empty or
// refused), the layout kept in a settings file and read back. Runs without a screen (QT_QPA_PLATFORM=offscreen). With
// WINDOW_TEST_PICTURES set to a folder, the pictures it looks at are saved there (for a review page); with
// WINDOW_TEST_LANGUAGE=zh the window shows Chinese.

#include "../src/controls/menu_item.h"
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
        window.open(QString::fromUtf8(latex), 12);
        window.show();
        window.activateWindow();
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
                 (QStringList{QStringLiteral("layout"), QStringLiteral("size"), QStringLiteral("alignment"), QStringLiteral("format"),
                              QStringLiteral("source")}));
        picture(s.window, "window");
    }

    void everyModuleGoesOnEveryEdge()
    {
        using namespace layout;
        const std::array<std::pair<Edge, const char *>, 4> edges = {
            {{Edge::Top, "edge-top"}, {Edge::Left, "edge-left"}, {Edge::Right, "edge-right"}, {Edge::Bottom, "edge-bottom"}}};
        for (const auto &[edge, name] : edges) {
            // every module on one edge: the tools from its start (Cancel and Insert at its end), the symbols its panel
            WindowLayout stored;
            stored.at(edge).start = {QStringLiteral("layout"), QStringLiteral("size"), QStringLiteral("alignment"),
                                     QStringLiteral("format"), QStringLiteral("source"), QStringLiteral("history"),
                                     QStringLiteral("symbols")};
            stored.at(edge).end = {QStringLiteral("actions")};
            EditorWindow shown({[&] { return stored.toJson(); }, {}});
            shown.open(QStringLiteral("\\int_0^1 \\frac{x^2}{\\sqrt{1+x^2}}\\,\\mathrm{d}x"), 12);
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
        QTest::mouseClick(grid, Qt::LeftButton, {}, cell);
        QCOMPARE(s.window.rows()->latex(),
                 QStringLiteral("\\begin{bmatrix}\\placeholder{} & \\placeholder{} & \\placeholder{}\\\\ \\placeholder{} & "
                                "\\placeholder{} & \\placeholder{}\\end{bmatrix}"));
        QApplication::processEvents();
        QVERIFY(!openPopup(s.window));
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

    void aSizeIsChosenFromTheList()
    {
        Shown s;
        QVERIFY(QTest::qWaitForWindowExposed(&s.window));
        QAbstractButton *size = nullptr;
        for (auto *b : s.window.findChildren<QAbstractButton *>())
            if (b->accessibleName() == Texts::formulaFontSize() && b->isVisible()) size = b;
        QVERIFY(size);
        size->click();
        editor::Popup *list = openPopup(s.window);
        QVERIFY(list);
        picture(s.window, "sizes");
        const QString name = Texts::sizeAndPoints(Texts::chineseSize(5), 18);
        controls::MenuItem *second = nullptr;
        for (auto *item : list->findChildren<controls::MenuItem *>())
            if (item->text() == name) second = item;
        QVERIFY(second);
        second->click();
        QCOMPARE(s.window.fontSizePt(), 18.0);
    }

    void insertAnswersWithTheFormulaOrAMessage()
    {
        Shown s;
        QVERIFY(QTest::qWaitForWindowExposed(&s.window));
        QSignalSpy inserted(&s.window, &EditorWindow::inserted);
        QTest::keyClick(s.window.rows(), Qt::Key_S, Qt::ControlModifier);
        QCOMPARE(inserted.count(), 0);
        bool message = false;
        for (auto *label : s.window.findChildren<QLabel *>())
            if (label->text() == Texts::enterAFormula()) message = true;
        QVERIFY(message);
        QTest::keyClicks(s.window.rows(), QStringLiteral("x+1"));
        QTest::keyClick(s.window.rows(), Qt::Key_S, Qt::ControlModifier);
        QCOMPARE(inserted.count(), 1);
        QCOMPARE(inserted.first().at(0).toString(), QStringLiteral("x+1"));
        QCOMPARE(inserted.first().at(1).toDouble(), 12.0);
        // refused: the reason shows, and Insert works again
        s.window.refuse(QStringLiteral("the document is read-only"));
        message = false;
        for (auto *label : s.window.findChildren<QLabel *>())
            if (label->text() == QStringLiteral("the document is read-only")) message = true;
        QVERIFY(message);
        QTest::keyClick(s.window.rows(), Qt::Key_S, Qt::ControlModifier);
        QCOMPARE(inserted.count(), 2);
    }

    void theMainWindowCopiesEveryRow()
    {
        // (the offscreen platform keeps its own clipboard)
        recognition::Recognizer recognizer;
        EditorWindow shown({}, EditorWindow::Purpose::Copy, &recognizer);
        shown.open(QStringLiteral("a+1"), 12);
        shown.show();
        QVERIFY(QTest::qWaitForWindowExposed(&shown));
        QSignalSpy inserted(&shown, &EditorWindow::inserted);
        QTest::keyClick(shown.rows(), Qt::Key_S, Qt::ControlModifier);
        QCOMPARE(inserted.count(), 0);
        QCOMPARE(QGuiApplication::clipboard()->mimeData()->data(QStringLiteral("application/x-latex")), QByteArray("a+1"));
        QCOMPARE(shown.message(), Texts::copied());
        // no Insert or Cancel in the main window: Copy only
        bool insert = false;
        for (auto *b : shown.findChildren<QAbstractButton *>())
            if (b->text() == Texts::insert() || b->text() == Texts::cancel()) insert = true;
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
                R"({"top":{"start":[],"end":[]},"bottom":{"start":["layout","size","alignment","format","symbols"],"end":["actions"]},)"
                R"("left":{"start":[],"end":[]},"right":{"start":[],"end":[]},"removed":["history"]})";
            QVERIFY(tt_layout_write(path.constData(), window.constData(), stored.constData()));
        }
        EditorWindow shown(store);
        shown.open(QString(), 12);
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
