// The palette: the only file that writes a literal colour (tools/check-structure.mjs). A colour scheme is a palette;
// there is one (light, after Notion's), so a second scheme later is a second palette and nothing else. What each
// colour is for is said by the roles (roles.h); controls and windows read roles only.
#pragma once

#include <QColor>
#include <QStringList>
#include <array>
#include <utility>

namespace theme::palette {

// The light scheme's five colours.
struct Palette {
    QColor paper;
    QColor page;
    QColor ink;
    QColor muted;
    QColor hairline;
};

inline Palette light()
{
    return {QColor(0xffffffu), QColor(0xf7f7f5u), QColor(0x37352fu), QColor(0x787774u), QColor(0xe9e9e7u)};
}

// The colours a formula can be given (data written into the formula, not the window's look), as the colour menus
// list them: the text colour and its pale background, in the order of Texts::colourName.
inline std::array<std::pair<QColor, QColor>, 9> formulaColours()
{
    return {{
        {QColor(0x787774u), QColor(0xf1f1efu)},
        {QColor(0x9f6b53u), QColor(0xf4eeeeu)},
        {QColor(0xd9730du), QColor(0xfbecddu)},
        {QColor(0xcb912fu), QColor(0xfbf3dbu)},
        {QColor(0x448361u), QColor(0xedf3ecu)},
        {QColor(0x337ea9u), QColor(0xe7f3f8u)},
        {QColor(0x9065b0u), QColor(0xf6f3f9u)},
        {QColor(0xc14c8au), QColor(0xfaf1f5u)},
        {QColor(0xd44c47u), QColor(0xfdebecu)},
    }};
}

// The interface font and the fonts for the characters it lacks (Chinese), as the system has them.
inline QStringList uiFonts()
{
#if defined(Q_OS_WIN)
    return {QStringLiteral("Segoe UI"), QStringLiteral("Microsoft YaHei UI")};
#elif defined(Q_OS_MACOS)
    return {QStringLiteral(".AppleSystemUIFont"), QStringLiteral("PingFang SC")};
#else
    return {QStringLiteral("sans-serif")};
#endif
}

// code (a command's LaTeX in the candidates): today's --font-code
inline QStringList codeFonts()
{
#if defined(Q_OS_WIN)
    return {QStringLiteral("Consolas")};
#elif defined(Q_OS_MACOS)
    return {QStringLiteral("Menlo")};
#else
    return {QStringLiteral("monospace")};
#endif
}

} // namespace theme::palette
