// The LaTeX source dock: edits applied to the rows as they are typed, an incomplete draft previewed (the rows shown
// only) or shown in the rows' place, Reset, the completions of a command with their fields, Enter opening an
// environment, Ctrl+\ moving the focus, and the dock's place on each edge (where its button is, in place of the
// symbols there). Runs without a screen (QT_QPA_PLATFORM=offscreen). With WINDOW_TEST_PICTURES set to a folder, the
// pictures it looks at are saved there; with WINDOW_TEST_LANGUAGE=zh the window shows Chinese.

#include "../src/controls/button.h"
#include "../src/editor/editor_window.h"
#include "../src/formula/formula_rows.h"
#include "../src/language.h"
#include "../src/layout/module_layout.h"
#include "../src/source/source_dock.h"
#include "../src/source/source_edit.h"
#include "../src/texts.h"

#include <QAbstractButton>
#include <QApplication>
#include <QDir>
#include <QLabel>
#include <QSignalSpy>
#include <QStackedWidget>
#include <QTest>

using namespace editor;

namespace {

void picture(QWidget &w, const QString &name)
{
    const QString dir = qEnvironmentVariable("WINDOW_TEST_PICTURES");
    if (!dir.isEmpty()) w.grab().save(QDir(dir).filePath(name + QStringLiteral(".png")));
}

// The box's text replaced as a paste over everything replaces it.
void replaceText(QTextEdit *edit, const QString &text)
{
    QTextCursor all(edit->document());
    all.select(QTextCursor::Document);
    all.insertText(text);
    edit->setTextCursor(all);
}

// The window shown with a formula and no stored layout, the source open.
struct Shown {
    EditorWindow window;
    explicit Shown(const char *latex, EditorWindow::LayoutStore store = {}) : window(std::move(store))
    {
        window.open(QString::fromUtf8(latex));
        window.show();
        window.activateWindow();
        window.setSourceOpen(true);
        QApplication::processEvents();
    }
    source::SourceDock *dock() const { return window.sourceDock(); }
    source::SourceEdit *edit() const { return window.sourceDock()->edit(); }
    // what the dock's header says (empty: no header)
    QString notice() const
    {
        for (auto *label : dock()->findChildren<QLabel *>())
            if (label->isVisible()) return label->text();
        return {};
    }
    QAbstractButton *reset() const
    {
        for (auto *b : dock()->findChildren<QAbstractButton *>())
            if (b->text() == Texts::reset() && b->isVisible()) return b;
        return nullptr;
    }
    bool draftShown() const { return window.findChild<QStackedWidget *>(QStringLiteral("centre"))->currentIndex() == 1; }
};

} // namespace

class Source : public QObject {
    Q_OBJECT

private slots:
    void initTestCase()
    {
        if (qEnvironmentVariable("WINDOW_TEST_LANGUAGE") == QStringLiteral("zh"))
            language::install(*qApp, language::Shown::Chinese);
    }

    void editsGoToTheRowsAsTheyAreTyped()
    {
        Shown s("x^2");
        QVERIFY(QTest::qWaitForWindowExposed(&s.window));
        QCOMPARE(s.edit()->toPlainText(), QStringLiteral("$$\n  x^2\n$$"));
        s.edit()->setFocus();
        QApplication::processEvents();
        QTextCursor c = s.edit()->textCursor();
        c.setPosition(8);
        s.edit()->setTextCursor(c);
        QTest::keyClicks(s.edit(), QStringLiteral("+1"));
        QCOMPARE(s.window.rows()->latex(), QStringLiteral("x^2+1"));
        QVERIFY(s.notice().isEmpty());
        // while the source has the focus the rows are shown only; leaving it writes the formula's source back
        QTest::keyClick(s.window.rows(), Qt::Key_A);
        QCOMPARE(s.window.rows()->latex(), QStringLiteral("x^2+1"));
        picture(s.window, QStringLiteral("source-typed"));
        // undo in the rows takes the source's step back, and the source follows
        s.window.rows()->setFocus();
        QApplication::processEvents();
        QTest::keyClick(s.window.rows(), Qt::Key_Z, Qt::ControlModifier);
        QCOMPARE(s.window.rows()->latex(), QStringLiteral("x^2"));
        QCOMPARE(s.edit()->toPlainText(), QStringLiteral("$$\n  x^2\n$$"));
    }

    void anIncompleteDraftPreviewsOrShowsInTheRowsPlace()
    {
        Shown s("x");
        QVERIFY(QTest::qWaitForWindowExposed(&s.window));
        s.edit()->setFocus();
        // a formula not complete: its completed copy in the rows, which only show it
        replaceText(s.edit(), QStringLiteral("$$\n\\frac{a\n$$"));
        QCOMPARE(s.dock()->error(), QStringLiteral("unbalanced-group"));
        QVERIFY(s.window.rows()->previewing());
        QCOMPARE(s.window.rows()->latex(), QStringLiteral("\\frac{a}{\\placeholder{}}"));
        QCOMPARE(s.notice(), Texts::unvalidatedPreview());
        QVERIFY(!s.reset());
        QVERIFY(!s.draftShown());
        picture(s.window, QStringLiteral("source-preview"));
        // Insert takes the rows' own formula
        QSignalSpy inserted(&s.window, &EditorWindow::inserted);
        QTest::keyClick(s.edit(), Qt::Key_Return, Qt::ControlModifier);
        QCOMPARE(inserted.first().at(0).toString(), QStringLiteral("x"));
        QVERIFY(s.window.rows()->previewing());
        // a wrapper left open with no preview: the draft in the rows' place, Reset brings the formula back
        replaceText(s.edit(), QStringLiteral("$$\n\\foo{"));
        QCOMPARE(s.dock()->error(), QStringLiteral("incomplete-format-wrapper"));
        QVERIFY(!s.window.rows()->previewing());
        QVERIFY(s.draftShown());
        QCOMPARE(s.notice(), Texts::incompleteWrapper());
        picture(s.window, QStringLiteral("source-unclosed"));
        QVERIFY(s.reset());
        s.reset()->click();
        QVERIFY(!s.draftShown());
        QVERIFY(s.notice().isEmpty());
        QCOMPARE(s.edit()->toPlainText(), QStringLiteral("$$\n  x\n$$"));
        // leaving the box keeps an incomplete draft
        replaceText(s.edit(), QStringLiteral("$$\n\\frac{a\n$$"));
        s.window.rows()->setFocus();
        QApplication::processEvents();
        QCOMPARE(s.edit()->toPlainText(), QStringLiteral("$$\n\\frac{a\n$$"));
        // closing the source ends the draft
        s.window.setSourceOpen(false);
        QVERIFY(!s.window.rows()->previewing());
        QCOMPARE(s.window.rows()->latex(), QStringLiteral("x"));
    }

    void aCommandsCompletionsComeWithTheirFields()
    {
        Shown s("");
        QVERIFY(QTest::qWaitForWindowExposed(&s.window));
        s.edit()->setFocus();
        replaceText(s.edit(), QStringLiteral("$$\n\n$$"));
        QTextCursor c = s.edit()->textCursor();
        c.setPosition(3);
        s.edit()->setTextCursor(c);
        QTest::keyClicks(s.edit(), QStringLiteral("\\fra"));
        source::SourceCompletions *list = s.edit()->completions();
        QVERIFY(list && list->isVisible());
        QCOMPARE(list->rows().first().label, QStringLiteral("\\frac"));
        picture(s.window, QStringLiteral("source-completions"));
        // a command name being typed is not applied yet
        QVERIFY(!s.window.rows()->latex().contains(QStringLiteral("fr")));
        QTest::keyClick(s.edit(), Qt::Key_Return);
        QVERIFY(!list->isVisible());
        QCOMPARE(s.edit()->toPlainText(), QStringLiteral("$$\n\\frac{}{}\n$$"));
        QTest::keyClicks(s.edit(), QStringLiteral("a"));
        QTest::keyClick(s.edit(), Qt::Key_Tab);
        QTest::keyClicks(s.edit(), QStringLiteral("b"));
        QTest::keyClick(s.edit(), Qt::Key_Tab);
        QTest::keyClicks(s.edit(), QStringLiteral("+"));
        QCOMPARE(s.edit()->toPlainText(), QStringLiteral("$$\n\\frac{a}{b}+\n$$"));
        QCOMPARE(s.window.rows()->latex(), QStringLiteral("\\frac{a}{b}+"));
        // a number picks that row of the page
        QTest::keyClicks(s.edit(), QStringLiteral("\\alp"));
        QVERIFY(list->isVisible());
        const QString second = list->rows()[1].label;
        QTest::keyClick(s.edit(), Qt::Key_2);
        QVERIFY(!list->isVisible());
        QVERIFY(s.edit()->toPlainText().contains(QStringLiteral("+") + second));
    }

    void enterOpensAnEnvironment()
    {
        Shown s("");
        QVERIFY(QTest::qWaitForWindowExposed(&s.window));
        s.edit()->setFocus();
        QApplication::processEvents();
        QTest::keyClicks(s.edit(), QStringLiteral("$$"));
        QTest::keyClick(s.edit(), Qt::Key_Return);
        QTest::keyClicks(s.edit(), QStringLiteral("\\begin{matrix}"));
        QTest::keyClick(s.edit(), Qt::Key_Escape);
        QTest::keyClick(s.edit(), Qt::Key_Return);
        QCOMPARE(s.edit()->toPlainText(), QStringLiteral("$$\n  \\begin{matrix}\n    \n  \\end{matrix}"));
        QCOMPARE(s.edit()->textCursor().position(), 24);
        picture(s.window, QStringLiteral("source-environment"));
    }

    void ctrlBackslashMovesTheFocus()
    {
        Shown s("x");
        QVERIFY(QTest::qWaitForWindowExposed(&s.window));
        s.window.setSourceOpen(false);
        s.window.rows()->setFocus();
        QApplication::processEvents();
        QTest::keyClick(s.window.rows(), Qt::Key_Backslash, Qt::ControlModifier);
        QApplication::processEvents();
        QVERIFY(s.window.sourceOpen());
        QVERIFY(s.edit()->hasFocus());
        QTest::keyClick(s.edit(), Qt::Key_Backslash, Qt::ControlModifier);
        QApplication::processEvents();
        QVERIFY(s.window.rows()->hasFocus());
    }

    void theSourceOpensWhereItsButtonIs()
    {
        using namespace layout;
        const QStringList tools = {QStringLiteral("layout"), QStringLiteral("alignment"), QStringLiteral("format"),
                                   QStringLiteral("numbering"), QStringLiteral("history")};
        const std::array<std::pair<Edge, const char *>, 4> edges = {
            {{Edge::Top, "top"}, {Edge::Left, "left"}, {Edge::Right, "right"}, {Edge::Bottom, "bottom"}}};
        for (const auto &[edge, name] : edges) {
            for (const bool withSymbols : {false, true}) {
                // the button on this edge, the symbols there too or on another edge
                WindowLayout stored;
                stored.at(Edge::Bottom).start = tools;
                stored.at(Edge::Bottom).end = {QStringLiteral("actions")};
                stored.at(edge).start.append(QStringLiteral("source"));
                const Edge symbols = withSymbols ? edge : edge == Edge::Right ? Edge::Left : Edge::Right;
                stored.at(symbols).start.append(QStringLiteral("symbols"));
                Shown s("\\frac{a}{b}", {[&] { return stored.toJson(); }, {}});
                QVERIFY(QTest::qWaitForWindowExposed(&s.window));
                QVERIFY(s.window.modules()->windowLayout() == stored);
                const QRect dock(s.dock()->mapTo(&s.window, QPoint()), s.dock()->size());
                const QRect rows(s.window.rows()->mapTo(&s.window, QPoint()), s.window.rows()->size());
                QVERIFY(s.dock()->isVisible());
                switch (edge) {
                case Edge::Top: QVERIFY(dock.bottom() < rows.top()); break;
                case Edge::Bottom: QVERIFY(dock.top() > rows.bottom()); break;
                case Edge::Left: QVERIFY(dock.right() < rows.left()); break;
                case Edge::Right: QVERIFY(dock.left() > rows.right()); break;
                }
                // in place of the symbols on its edge; elsewhere the symbols stay
                QCOMPARE(s.window.modules()->moduleWidget(QStringLiteral("symbols")) == nullptr, withSymbols);
                picture(s.window, QStringLiteral("source-%1%2").arg(QLatin1StringView(name), withSymbols ? QStringLiteral("-symbols") : QString()));
            }
        }
        // without the button: on the symbols' edge
        WindowLayout stored;
        stored.at(Edge::Bottom).start = tools;
        stored.at(Edge::Bottom).end = {QStringLiteral("actions")};
        stored.at(Edge::Left).start = {QStringLiteral("symbols")};
        stored.removed = {QStringLiteral("source")};
        Shown s("x", {[&] { return stored.toJson(); }, {}});
        QVERIFY(QTest::qWaitForWindowExposed(&s.window));
        QVERIFY(s.dock()->mapTo(&s.window, QPoint()).x() < s.window.rows()->mapTo(&s.window, QPoint()).x());
        // not shown while the layout is edited
        s.window.modules()->setEditing(true);
        QApplication::processEvents();
        QVERIFY(!s.dock()->isVisible());
    }
};

QTEST_MAIN(Source)
#include "tst_source.moc"
