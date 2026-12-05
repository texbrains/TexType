// The controls draw: every icon in its colour, every button state differently, the box with its frame and shadow,
// and the texts in both languages. Runs without a screen (QT_QPA_PLATFORM=offscreen).

#include "../src/controls/button.h"
#include "../src/controls/floating_box.h"
#include "../src/controls/menu_item.h"
#include "../src/language.h"
#include "../src/texts.h"
#include "../src/theme/palette.h"
#include "../src/theme/roles.h"

#include <QApplication>
#include <QLayout>
#include <QPainter>
#include <QSet>
#include <QTest>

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
                // drawn pixels (the small ones are mostly edges) are in the ink
                int inked = 0;
                for (int y = 0; y < image.height(); ++y)
                    for (int x = 0; x < image.width(); ++x) {
                        const QColor pixel = image.pixelColor(x, y);
                        if (pixel.alpha() >= 128) ++inked;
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
        QCOMPARE(Texts::tab(8), QStringLiteral("集合与逻辑"));
        QCOMPARE(Texts::withShortcut(Texts::undo(), QStringLiteral("Ctrl+Z")), QStringLiteral("撤销（Ctrl+Z）"));
        QCOMPARE(Texts::matrixSize(2, 3), QStringLiteral("2 行 3 列"));
    }
};

QTEST_MAIN(Controls)
#include "tst_controls.moc"
