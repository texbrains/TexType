// The formula rows: the caret shows and moves with the keys and the mouse, a selection and empty slots are drawn; keys
// and an input method type, Ctrl+Z undoes; a command being typed shows its candidates, a click picks one; Enter splits
// a row, Backspace joins it again, Up and Down go between rows; a drag selects across rows; rows are copied and pasted
// as rows.
// Runs without a screen (QT_QPA_PLATFORM=offscreen). With WINDOW_TEST_PICTURES set to a folder, the pictures it looks
// at are saved there (for a review page).

#include "../src/formula/candidates_box.h"
#include "../src/formula/formula_rows.h"
#include "../src/theme/roles.h"

#include <QApplication>
#include <QClipboard>
#include <QMimeData>
#include <QDir>
#include <QInputMethodEvent>
#include <QTest>

using namespace formula;
using namespace theme;

namespace {

QImage picture(QWidget &w, const char *name)
{
    const QImage image = w.grab().toImage().convertToFormat(QImage::Format_RGB32);
    const QString dir = qEnvironmentVariable("WINDOW_TEST_PICTURES");
    if (!dir.isEmpty()) image.save(QDir(dir).filePath(QStringLiteral("%1.png").arg(QLatin1StringView(name))));
    return image;
}

// Whether a colour drawn over the paper covers an area of the picture (more than the edges of glyphs give).
bool shows(const QImage &image, const QColor &over)
{
    int found = 0;
    const QColor paper = roles().surface;
    const auto mix = [&](int p, int c) { return qRound(p + (c - p) * over.alphaF()); };
    const QColor want(mix(paper.red(), over.red()), mix(paper.green(), over.green()), mix(paper.blue(), over.blue()));
    for (int y = 0; y < image.height(); ++y)
        for (int x = 0; x < image.width(); ++x)
            if (qAbs(qRed(image.pixel(x, y)) - want.red()) <= 2 && qAbs(qGreen(image.pixel(x, y)) - want.green()) <= 2 &&
                qAbs(qBlue(image.pixel(x, y)) - want.blue()) <= 2)
                ++found;
    return found >= 40;
}

struct Shown {
    FormulaRows field;
    explicit Shown(const char *latex)
    {
        field.setLatex(QString::fromUtf8(latex));
        field.resize(400, field.sizeHint().height());
        field.show();
        field.activateWindow();
        field.setFocus();
    }
};

} // namespace

class Editor : public QObject {
    Q_OBJECT

private slots:
    void theCaretMovesWithTheKeys()
    {
        Shown s(R"(\frac{a}{b}+x^2)");
        QVERIFY(QTest::qWaitForWindowActive(&s.field));
        QVERIFY(s.field.error().isEmpty());
        const QImage atEnd = picture(s.field, "caret-end");
        QTest::keyClick(&s.field, Qt::Key_Left);
        const QImage left = picture(s.field, "caret-left");
        QVERIFY(atEnd != left);
        // Home: the start of the slot (the exponent), again: of the formula; Right: into the numerator
        QTest::keyClick(&s.field, Qt::Key_Home);
        QTest::keyClick(&s.field, Qt::Key_Home);
        QTest::keyClick(&s.field, Qt::Key_Right);
        const QImage inFraction = picture(s.field, "caret-numerator");
        QVERIFY(inFraction != left);
    }

    void aSelectionIsShaded()
    {
        Shown s(R"(a+b+c)");
        QVERIFY(QTest::qWaitForWindowActive(&s.field));
        QVERIFY(!shows(picture(s.field, "no-selection"), roles().selection));
        QTest::keyClick(&s.field, Qt::Key_Left, Qt::ShiftModifier);
        QTest::keyClick(&s.field, Qt::Key_Left, Qt::ShiftModifier);
        QVERIFY(shows(picture(s.field, "selection"), roles().selection));
    }

    void emptySlotsShowTheirMarkers()
    {
        Shown s(R"(\frac{\placeholder{}}{\placeholder{}})");
        QVERIFY(QTest::qWaitForWindowActive(&s.field));
        QTest::keyClick(&s.field, Qt::Key_Home);
        QTest::keyClick(&s.field, Qt::Key_Right);
        const QImage image = picture(s.field, "markers");
        QVERIFY(shows(image, roles().marker));
        QVERIFY(shows(image, roles().markerCurrent));
    }

    void aClickPlacesTheCaret()
    {
        Shown s(R"(x+y+z)");
        QVERIFY(QTest::qWaitForWindowActive(&s.field));
        const QImage atEnd = picture(s.field, "click-before");
        // left of the formula: its start
        QTest::mouseClick(&s.field, Qt::LeftButton, {}, QPoint(40, 29));
        QVERIFY(atEnd != picture(s.field, "click-after"));
    }

    void keysType()
    {
        Shown s("");
        QVERIFY(QTest::qWaitForWindowActive(&s.field));
        // a superscript keeps what is typed until the caret leaves it (the input switches' default)
        QTest::keyClicks(&s.field, QStringLiteral("x^2"));
        QTest::keyClick(&s.field, Qt::Key_Right);
        QTest::keyClicks(&s.field, QStringLiteral("+1"));
        QCOMPARE(s.field.latex(), QStringLiteral("x^2+1"));
        // a function name is set upright when the word is finished
        QTest::keyClicks(&s.field, QStringLiteral("sinx+"));
        QCOMPARE(s.field.latex(), QStringLiteral("x^2+1\\sin x+"));
    }

    void backspaceDeletesAndCtrlZUndoes()
    {
        Shown s("a+b");
        QVERIFY(QTest::qWaitForWindowActive(&s.field));
        QTest::keyClick(&s.field, Qt::Key_Backspace);
        QCOMPARE(s.field.latex(), QStringLiteral("a+"));
        QTest::keyClick(&s.field, Qt::Key_Z, Qt::ControlModifier);
        QCOMPARE(s.field.latex(), QStringLiteral("a+b"));
        QTest::keyClick(&s.field, Qt::Key_Y, Qt::ControlModifier);
        QCOMPARE(s.field.latex(), QStringLiteral("a+"));
    }

    void aCommandShowsItsCandidatesAndAClickPicksOne()
    {
        QWidget window;
        window.resize(640, 360);
        auto *field = new FormulaRows(&window);
        field->setLatex(QString());
        field->move(40, 40);
        field->resize(240, 80);
        window.show();
        window.activateWindow();
        field->setFocus();
        QVERIFY(QTest::qWaitForWindowActive(&window));
        QTest::keyClicks(field, QStringLiteral("\\al"));
        auto *box = window.findChild<CandidatesBox *>();
        QVERIFY(box && box->isVisible());
        const QImage first = box->grab().toImage();
        picture(window, "candidates");
        // the arrows move the current one along the cells
        QTest::keyClick(field, Qt::Key_Right);
        QVERIFY(first != box->grab().toImage());
        QTest::keyClick(field, Qt::Key_Left);
        // a click on the first cell: \alpha
        QTest::mouseClick(box, Qt::LeftButton, {}, QPoint(30, 40));
        QCOMPARE(field->latex(), QStringLiteral("\\alpha"));
        QVERIFY(!box->isVisible());
        // tall drawings (the fractions) drawn whole; the third one current
        QTest::keyClicks(field, QStringLiteral("\\fr"));
        QVERIFY(box->isVisible());
        QTest::keyClick(field, Qt::Key_Right);
        QTest::keyClick(field, Qt::Key_Right);
        picture(window, "candidates-fractions");
    }

    void anInputMethodTypesWhatItCommits()
    {
        Shown s(R"(\text{ab})");
        QVERIFY(QTest::qWaitForWindowActive(&s.field));
        QVERIFY(s.field.testAttribute(Qt::WA_InputMethodEnabled));
        QVERIFY(s.field.inputMethodQuery(Qt::ImCursorRectangle).toRectF().isValid());
        // between the two letters of the text
        QTest::keyClick(&s.field, Qt::Key_Left);
        const QImage before = picture(s.field, "ime-before");
        QInputMethodEvent composing(QStringLiteral("shu"), {});
        QApplication::sendEvent(&s.field, &composing);
        QCOMPARE(s.field.latex(), QStringLiteral("\\text{ab}"));
        QVERIFY(before != picture(s.field, "ime-preedit"));
        QInputMethodEvent commit;
        commit.setCommitString(QStringLiteral("数学"));
        QApplication::sendEvent(&s.field, &commit);
        QCOMPARE(s.field.latex(), QStringLiteral("\\text{a数学b}"));
    }

    void enterSplitsARowAndBackspaceJoinsIt()
    {
        Shown s("a+b");
        QVERIFY(QTest::qWaitForWindowActive(&s.field));
        QTest::keyClick(&s.field, Qt::Key_Left);
        QTest::keyClick(&s.field, Qt::Key_Return);
        QCOMPARE(s.field.rowCount(), 2);
        QCOMPARE(s.field.latex(), QStringLiteral("\\begin{aligned}&a+\\\\&b\\end{aligned}"));
        QVERIFY(s.field.height() >= s.field.sizeHint().height());
        picture(s.field, "rows-split");
        QTest::keyClick(&s.field, Qt::Key_Backspace);
        QCOMPARE(s.field.rowCount(), 1);
        QCOMPARE(s.field.latex(), QStringLiteral("a+b"));
        QTest::keyClick(&s.field, Qt::Key_Z, Qt::ControlModifier);
        QCOMPARE(s.field.rowCount(), 2);
    }

    void upAndDownGoBetweenRows()
    {
        Shown s("ab");
        QVERIFY(QTest::qWaitForWindowActive(&s.field));
        QTest::keyClick(&s.field, Qt::Key_Return);
        QTest::keyClicks(&s.field, QStringLiteral("c"));
        QTest::keyClick(&s.field, Qt::Key_Up);
        QTest::keyClicks(&s.field, QStringLiteral("x"));
        QCOMPARE(s.field.latex(), QStringLiteral("\\begin{aligned}&axb\\\\&c\\end{aligned}"));
        QTest::keyClick(&s.field, Qt::Key_Down);
        QTest::keyClicks(&s.field, QStringLiteral("y"));
        QCOMPARE(s.field.latex(), QStringLiteral("\\begin{aligned}&axb\\\\&cy\\end{aligned}"));
    }

    void aDragAcrossRowsSelectsThem()
    {
        Shown s("abc");
        QVERIFY(QTest::qWaitForWindowActive(&s.field));
        QTest::keyClick(&s.field, Qt::Key_Return);
        QTest::keyClicks(&s.field, QStringLiteral("def"));
        s.field.resize(400, s.field.sizeHint().height());
        // from the middle of the first row's formula to the middle of the second's
        const int middle = s.field.width() / 2;
        const int first = s.field.sizeHint().height() / 4;
        const int second = s.field.sizeHint().height() * 5 / 8;
        QTest::mousePress(&s.field, Qt::LeftButton, {}, QPoint(middle, first));
        QMouseEvent move(QEvent::MouseMove, QPointF(middle + 4, second), s.field.mapToGlobal(QPointF(middle + 4, second)),
                         Qt::NoButton, Qt::LeftButton, Qt::NoModifier);
        QApplication::sendEvent(&s.field, &move);
        QTest::mouseRelease(&s.field, Qt::LeftButton, {}, QPoint(middle + 4, second));
        QVERIFY(shows(picture(s.field, "rows-selection"), roles().selection));
        QTest::keyClick(&s.field, Qt::Key_C, Qt::ControlModifier);
        const QMimeData *data = QGuiApplication::clipboard()->mimeData();
        QVERIFY(data->hasFormat(QStringLiteral("application/x-kernel-multiline-latex")));
        QVERIFY(QString::fromUtf8(data->data(QStringLiteral("application/x-latex"))).contains(QLatin1Char('\n')));
    }

    void rowsCopiedArePastedAsRows()
    {
        Shown s("a+1");
        QVERIFY(QTest::qWaitForWindowActive(&s.field));
        QTest::keyClick(&s.field, Qt::Key_Return);
        QTest::keyClicks(&s.field, QStringLiteral("b+2"));
        QTest::keyClick(&s.field, Qt::Key_A, Qt::ControlModifier);
        QTest::keyClick(&s.field, Qt::Key_C, Qt::ControlModifier);
        const QMimeData *data = QGuiApplication::clipboard()->mimeData();
        QCOMPARE(data->text(), QStringLiteral("$$\n  a+1\n$$\n\n$$\n  b+2\n$$"));
        QVERIFY(data->hasFormat(QStringLiteral("application/mathml+xml")));
        Shown other("");
        QVERIFY(QTest::qWaitForWindowActive(&other.field));
        QTest::keyClick(&other.field, Qt::Key_V, Qt::ControlModifier);
        QCOMPARE(other.field.rowCount(), 2);
        QCOMPARE(other.field.latex(), QStringLiteral("\\begin{aligned}&a+1\\\\&b+2\\end{aligned}"));
    }
};

QTEST_MAIN(Editor)
#include "tst_editor.moc"
