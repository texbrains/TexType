#include "icons.h"

#include "../theme/roles.h"

#include <QHash>
#include <QImage>
#include <QPainter>
#include <QString>
#include <QSvgRenderer>

namespace controls {

using namespace theme;

namespace {

// The LaTeX logo's width for its height (its viewBox is 50.78 by 22).
constexpr qreal LogoAspect = 50.78 / 22.0;
// Bold, italic and the two colours are type, narrower than an icon: their viewBox is 18 by 24.
constexpr qreal TypeAspect = 18.0 / 24.0;
// The background colour's chip with no colour chosen: the ink this faint.
constexpr float ChipTintNone = 0.12f;

bool isType(Icon icon)
{
    return icon == Icon::Bold || icon == Icon::Italic || icon == Icon::FontColor || icon == Icon::BackgroundColor;
}

QString fileOf(Icon icon)
{
    switch (icon) {
    case Icon::Undo: return QStringLiteral("undo");
    case Icon::Redo: return QStringLiteral("redo");
    case Icon::AlignLeft: return QStringLiteral("align-left");
    case Icon::AlignCenter: return QStringLiteral("align-center");
    case Icon::AlignRight: return QStringLiteral("align-right");
    case Icon::Bold: return QStringLiteral("bold");
    case Icon::Italic: return QStringLiteral("italic");
    case Icon::FontColor: return QStringLiteral("font-color");
    case Icon::BackgroundColor: return QStringLiteral("background-color");
    case Icon::Sample: return QStringLiteral("sample");
    case Icon::Layout: return QStringLiteral("layout");
    case Icon::Matrix: return QStringLiteral("matrix");
    case Icon::CaretDown: return QStringLiteral("caret-down");
    case Icon::CaretRight: return QStringLiteral("caret-right");
    case Icon::Trash: return QStringLiteral("trash");
    case Icon::Reset: return QStringLiteral("reset");
    case Icon::Plus: return QStringLiteral("plus");
    case Icon::Close: return QStringLiteral("close");
    case Icon::Check: return QStringLiteral("check");
    case Icon::InlineMark: return QStringLiteral("inline");
    case Icon::DisplayMark: return QStringLiteral("display");
    case Icon::Insert: return QStringLiteral("insert");
    case Icon::Latex: return QStringLiteral("latex");
    case Icon::Recognize: return QStringLiteral("recognize");
    case Icon::Settings: return QStringLiteral("settings");
    }
    Q_UNREACHABLE();
}

// The renderer of one SVG file from the program's resources, read once.
QSvgRenderer &renderer(const QString &name)
{
    static QHash<QString, QSvgRenderer *> renderers;
    auto *&found = renderers[name];
    if (!found) {
        found = new QSvgRenderer(QStringLiteral(":/icons/%1.svg").arg(name));
        Q_ASSERT_X(found->isValid(), "icons", "every icon file is in the resources");
    }
    return *found;
}

// Draws one SVG layer in a single colour: rendered at the device's pixels, then tinted.
void paintLayer(QPainter &painter, const QRectF &rect, const QString &name, const QColor &colour)
{
    const qreal ratio = painter.device()->devicePixelRatioF();
    QImage layer((rect.size() * ratio).toSize(), QImage::Format_ARGB32_Premultiplied);
    layer.setDevicePixelRatio(ratio);
    layer.fill(Qt::transparent);
    {
        QPainter shape(&layer);
        renderer(name).render(&shape, QRectF(QPointF(0, 0), rect.size()));
        shape.setCompositionMode(QPainter::CompositionMode_SourceIn);
        shape.fillRect(QRectF(QPointF(0, 0), rect.size()), colour);
    }
    painter.drawImage(rect.topLeft(), layer);
}

} // namespace

QSizeF iconSize(Icon icon, bool small)
{
    if (icon == Icon::Latex) // in a narrow column the logo takes an icon's width
        return small ? QSizeF(IconSize, IconSize / LogoAspect) : QSizeF(LogoHeight * LogoAspect, LogoHeight);
    const qreal side = small ? IconSizeSmall : IconSize;
    return {isType(icon) ? side * TypeAspect : side, side};
}

void paintIcon(QPainter &painter, const QRectF &box, Icon icon, const QColor &ink, bool small,
               std::optional<QColor> applies)
{
    const QSizeF size = iconSize(icon, small);
    const QRectF rect(box.center() - QPointF(size.width() / 2, size.height() / 2), size);
    if (icon == Icon::BackgroundColor) {
        // a solid chip in the colour (none chosen: a faint tint of the ink), the A on it: in the ink, or in the paper's
        // colour on a dark chip
        QColor chip = ink;
        chip.setAlphaF(ChipTintNone);
        paintLayer(painter, rect, fileOf(icon), applies.value_or(chip));
        const bool dark = applies && applies->alpha() > 0 && applies->lightnessF() < 0.45;
        paintLayer(painter, rect, QStringLiteral("background-color-letter"), dark ? roles().surface : ink);
        return;
    }
    // a sample is drawn in the colour it stands for
    paintLayer(painter, rect, fileOf(icon), icon == Icon::Sample ? applies.value_or(ink) : ink);
    if (icon == Icon::FontColor) paintLayer(painter, rect, QStringLiteral("font-color-bar"), applies.value_or(ink));
}

} // namespace controls
