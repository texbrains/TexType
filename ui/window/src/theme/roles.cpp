#include "roles.h"

#include "palette.h"

namespace theme {

namespace {

Roles rolesOf(const palette::Palette &palette)
{
    // `share` of the ink over the paper, as an opaque colour
    const auto mixed = [&](qreal share) {
        const auto mix = [&](int paper, int ink) { return qRound(paper + (ink - paper) * share); };
        return QColor(mix(palette.paper.red(), palette.ink.red()), mix(palette.paper.green(), palette.ink.green()),
                      mix(palette.paper.blue(), palette.ink.blue()));
    };
    const auto ink = [&](qreal alpha) {
        QColor colour = palette.ink;
        colour.setAlphaF(float(alpha));
        return colour;
    };
    return {
        .window = palette.page,
        .surface = palette.paper,
        .text = palette.ink,
        .textMuted = palette.muted,
        .line = palette.hairline,
        .mark = mixed(0.62),
        .pattern = ink(0.13),
        .primary = palette.ink,
        .onPrimary = palette.paper,
        .boxFrame = palette.ink,
        .zone = ink(0.08),
        .caret = palette.ink,
        .selection = ink(0.14),
        .marker = ink(0.10),
        .markerCurrent = ink(0.20),
        .codeSoft = mixed(0.80),
        .codeLight = mixed(0.55),
        .codeFaint = mixed(0.42),
    };
}

} // namespace

const Roles &roles()
{
    static const Roles roles = rolesOf(palette::light());
    return roles;
}

QFont uiFont(QFont::Weight weight, qreal pixelSize)
{
    QFont font;
    font.setFamilies(palette::uiFonts());
    font.setWeight(weight);
    font.setPixelSize(qRound(pixelSize));
    return font;
}

QFont codeFont(QFont::Weight weight, qreal pixelSize)
{
    QFont font;
    font.setFamilies(palette::codeFonts());
    font.setStyleHint(QFont::Monospace);
    font.setWeight(weight);
    font.setPixelSize(qRound(pixelSize));
    return font;
}

} // namespace theme
