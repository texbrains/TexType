// The editor field: the caret shows and moves with the keys and the mouse, a selection and empty slots are drawn;
// keys and an input method type, Ctrl+Z undoes; a command being typed shows its candidates, a click picks one.
// Runs without a screen (QT_QPA_PLATFORM=offscreen). With WINDOW_TEST_PICTURES set to a folder, the pictures it looks
// at are saved there (for a review page).

#include "../src/formula/candidates_box.h"
#include "../src/formula/editor_field.h"
#include "../src/theme/roles.h"

#include <QApplication>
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
    EditorField field;
    explicit Shown(const char *latex)
    {
        field.setLatex(QString::fromUtf8(latex));
        field.resize(field.sizeHint());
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
        QTest::mouseClick(&s.field, Qt::LeftButton, {}, QPoint(14, s.field.height() / 2));
        QVERIFY(atEnd != picture(s.field, "click-after"));
    }

    void keysType()
    {
        Shown s("");
        QVERIFY(QTest::qWaitForWindowActive(&s.field));
        QTest::keyClicks(&s.field, QStringLiteral("x^2+1"));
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
        auto *field = new EditorField(&window);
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
};

QTEST_MAIN(Editor)
#include "tst_editor.moc"
