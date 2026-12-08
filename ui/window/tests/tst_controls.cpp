// The controls draw: every icon in its colour, every button state differently, the box with its frame and shadow,
// and the texts in both languages. Runs without a screen (QT_QPA_PLATFORM=offscreen).

#include "../src/controls/button.h"
#include "../src/controls/floating_box.h"
#include "../src/controls/label.h"
#include "../src/controls/menu_item.h"
#include "../src/controls/split_button.h"
#include "../src/language.h"
#include "../src/texts.h"
#include "../src/theme/palette.h"
#include "../src/theme/roles.h"

#include <QApplication>
#include <QLabel>
#include <QLayout>
#include <QPainter>
#include <QSet>
#include <QTest>
#include <functional>

using namespace controls;
using namespace theme;

namespace {

QImage picture(QWidget *widget)
{
    widget->resize(widget->sizeHint());
    return widget->grab().toImage().convertToFormat(QImage::Format_ARGB32);
}

} // namespace

class Controls : public QObject {
    Q_OBJECT

private slots:
    void everyIconDrawsInItsColour()
    {
        const QColor ink = roles().text;
        for (Icon icon : AllIcons) {
            for (bool small : {false, true}) {
                const QSizeF size = controls::iconSize(icon, small);
                QImage image(size.toSize() + QSize(2, 2), QImage::Format_ARGB32);
                image.fill(Qt::transparent);
                {
                    QPainter painter(&image);
                    paintIcon(painter, QRectF(QPointF(1, 1), size), icon, ink, small);
                }
                // drawn pixels are in the ink; the small ones are mostly edges (the type of bold, italic and the colours
                // is fine-lined), so half-covered pixels count too
                int inked = 0;
                for (int y = 0; y < image.height(); ++y)
                    for (int x = 0; x < image.width(); ++x) {
                        const QColor pixel = image.pixelColor(x, y);
                        if (pixel.alpha() >= (small ? 64 : 128)) ++inked;
                        if (pixel.alpha() == 255) QCOMPARE(pixel.rgb(), ink.rgb());
                    }
                QVERIFY2(inked > 4, qPrintable(QStringLiteral("icon %1 (small: %2) draws nothing").arg(int(icon)).arg(small)));
            }
        }
    }

    void theColourBarShowsTheColourItApplies()
    {
        const QColor red = palette::formulaColours()[8].first;
        Button *button = Button::forIcon(Icon::FontColor);
        button->setApplying(red);
        const QImage image = picture(button);
        bool found = false;
        for (int y = 0; y < image.height() && !found; ++y)
            for (int x = 0; x < image.width() && !found; ++x) found = image.pixelColor(x, y).rgb() == red.rgb();
        QVERIFY(found);
        delete button;
    }

    void theBackgroundChipShowsTheColourAndKeepsItsLetterReadable()
    {
        // the chip shows its colour; its letter stands out from it: dark on a pale chip, light on a dark one (looked for
        // in the middle of the button, where only the chip and its letter are; the letter's thin strokes are mostly
        // edges, so by lightness rather than by exact colour)
        const auto inMiddle = [](const QImage &image, const std::function<bool(const QColor &)> &test) {
            const QRect middle(image.width() / 4, image.height() / 4, image.width() / 2, image.height() / 2);
            for (int y = middle.top(); y <= middle.bottom(); ++y)
                for (int x = middle.left(); x <= middle.right(); ++x)
                    if (test(image.pixelColor(x, y))) return true;
            return false;
        };
        for (const QColor &chip : {palette::formulaColours()[3].second, roles().text}) {
            Button *button = Button::forIcon(Icon::BackgroundColor);
            button->setApplying(chip);
            const QImage image = picture(button);
            QVERIFY(inMiddle(image, [&](const QColor &c) { return c.rgb() == chip.rgb(); }));
            const bool darkChip = chip.lightnessF() < 0.45;
            QVERIFY(inMiddle(image, [&](const QColor &c) {
                return darkChip ? c.lightnessF() > chip.lightnessF() + 0.35 : c.lightnessF() < chip.lightnessF() - 0.35;
            }));
            delete button;
        }
    }

    void everyButtonStateLooksDifferent()
    {
        QSet<QByteArray> looks;
        const auto look = [&](Button *button) {
            const QImage image = picture(button);
            looks.insert(QByteArray(reinterpret_cast<const char *>(image.constBits()), image.sizeInBytes()));
            delete button;
        };
        look(Button::forIcon(Icon::AlignLeft));
        Button *hovered = Button::forIcon(Icon::AlignLeft);
        hovered->setShown(Shown::Hovered);
        look(hovered);
        Button *pressed = Button::forIcon(Icon::AlignLeft);
        pressed->setShown(Shown::Pressed);
        look(pressed);
        Button *on = Button::forIcon(Icon::AlignLeft);
        on->setActive(true);
        look(on);
        Button *chosen = Button::forIcon(Icon::AlignLeft);
        chosen->setChosen(Chosen::Brackets);
        look(chosen);
        Button *solid = Button::forIcon(Icon::AlignLeft);
        solid->setChosen(Chosen::Solid);
        look(solid);
        Button *disabled = Button::forIcon(Icon::AlignLeft);
        disabled->setEnabled(false);
        look(disabled);
        QCOMPARE(looks.size(), 7);
    }

    void aPictureButtonDrawsInTheInkOfItsState()
    {
        QColor ink;
        Button *button = Button::forPicture([&](QPainter &, const QRectF &, const QColor &given) { ink = given; });
        QCOMPARE(button->sizeHint(), QSize(IconButtonSize, IconButtonSize));
        picture(button);
        QCOMPARE(ink, roles().text);
        button->setChosen(Chosen::Solid);
        const QImage solid = picture(button);
        QCOMPARE(ink, roles().onPrimary);
        QCOMPARE(solid.pixelColor(1, 1).rgb(), roles().primary.rgb());
        delete button;
    }

    void theBracketsAreTheSameWhereverTheyAreDrawn()
    {
        // a chosen tab's brackets and brackets painted on their own in a box of the tab's size
        Button *tab = Button::forTab(Texts::insert());
        tab->setChosen(Chosen::Brackets);
        const QImage chosen = picture(tab);
        QImage alone(chosen.size(), QImage::Format_ARGB32);
        alone.fill(Qt::transparent);
        {
            QPainter painter(&alone);
            paintBrackets(painter, QRectF(QPointF(0, 0), QSizeF(chosen.size())));
        }
        for (const QPoint corner : {QPoint(0, 0), QPoint(chosen.width() - 1, chosen.height() - 1)})
            QCOMPARE(chosen.pixelColor(corner).rgb(), alone.pixelColor(corner).rgb());
        QCOMPARE(alone.pixelColor(0, 0).rgb(), roles().mark.rgb());
        delete tab;
    }

    void aSplitButtonPutsItsPointerBesideOrUnderItsIcon()
    {
        for (const Qt::Orientation orientation : {Qt::Horizontal, Qt::Vertical}) {
            SplitButton split(Icon::Recognize, orientation);
            split.resize(split.sizeHint());
            split.layout()->activate();
            const QRect icon = split.icon()->geometry(), pointer = split.pointer()->geometry();
            if (orientation == Qt::Horizontal) QCOMPARE(pointer.left(), icon.right() + 1);
            else QCOMPARE(pointer.top(), icon.bottom() + 1);
            QCOMPARE(pointer.size(), orientation == Qt::Horizontal ? QSize(PointerSize, IconButtonSize)
                                                                  : QSize(IconButtonSize, PointerSize));
        }
    }

    void aLabelTakesItsSizeAndColourFromTheRoles()
    {
        QLabel *muted = label(Texts::insert(), QFont::Normal, TextSizeTiny, roles().textMuted);
        QCOMPARE(muted->font().pixelSize(), int(TextSizeTiny));
        QCOMPARE(muted->palette().color(QPalette::WindowText), roles().textMuted);
        delete muted;
    }

    void thePrimaryActionIsSolidAndShowsWork()
    {
        Button *idle = Button::forPrimary(Texts::insert());
        Button *busy = Button::forPrimary(Texts::insert());
        busy->setBusy(true);
        const QImage a = picture(idle), b = picture(busy);
        QCOMPARE(a.pixelColor(1, 1).rgb(), roles().primary.rgb());
        QCOMPARE(b.pixelColor(1, b.height() - 1).rgb(), roles().onPrimary.rgb());
        QVERIFY(a != b);
        delete idle;
        delete busy;
    }

    void theBoxHasItsFrameRuleAndShadow()
    {
        FloatingBox box;
        box.layout()->addWidget(new MenuItem(Texts::insertMatrix()));
        box.resize(160, 60);
        const QImage image = box.grab().toImage().convertToFormat(QImage::Format_ARGB32);
        const int right = 160 - BoxShadowOffset;
        QCOMPARE(image.pixelColor(10, 0).rgb(), roles().boxFrame.rgb());                 // the top rule ...
        QCOMPARE(image.pixelColor(10, BoxRule - 1).rgb(), roles().boxFrame.rgb());       // ... two pixels high
        QCOMPARE(image.pixelColor(0, 30).rgb(), roles().boxFrame.rgb());                 // the frame
        QCOMPARE(image.pixelColor(right + 1, 30).alpha(), roles().pattern.alpha());      // the shadow at the right
        QCOMPARE(image.pixelColor(1, 60 - 1).alpha(), 0);                                // its offset corner is open
    }

    void theTextsAreTranslated()
    {
        QCOMPARE(Texts::insert(), QStringLiteral("Insert"));
        language::install(*qApp, language::Shown::Chinese);
        QCOMPARE(Texts::insert(), QStringLiteral("完成并插入"));
        QCOMPARE(Texts::tab(6), QStringLiteral("集合与逻辑"));
        QCOMPARE(Texts::tab(11), QStringLiteral("字体"));
        QCOMPARE(Texts::withShortcut(Texts::undo(), QStringLiteral("Ctrl+Z")), QStringLiteral("撤销（Ctrl+Z）"));
        QCOMPARE(Texts::matrixSize(2, 3), QStringLiteral("2 行 3 列"));
    }
};

QTEST_MAIN(Controls)
#include "tst_controls.moc"
