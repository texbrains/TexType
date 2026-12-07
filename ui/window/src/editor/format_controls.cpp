#include "format_controls.h"

#include "../controls/button.h"
#include "../controls/menu_item.h"
#include "../texts.h"
#include "../theme/palette.h"
#include "../theme/roles.h"
#include "popup.h"

#include <QBoxLayout>
#include <QColorDialog>
#include <QGridLayout>
#include <QGuiApplication>

namespace editor {

using namespace controls;
using namespace theme;

namespace {

// A button that never takes the focus from the formula.
Button *keep(Button *button)
{
    button->setFocusPolicy(Qt::NoFocus);
    return button;
}

QBoxLayout *line(Qt::Orientation orientation, QWidget *parent)
{
    auto *box = new QBoxLayout(orientation == Qt::Horizontal ? QBoxLayout::LeftToRight : QBoxLayout::TopToBottom, parent);
    box->setContentsMargins(0, 0, 0, 0);
    box->setSpacing(2);
    return box;
}

// The colours (a box): Automatic, the palette as samples five a row (an A for a font colour, a chip for a background),
// any other colour at the end.
Popup *openColours(Button *pointer, bool background, bool beside, FormatTarget *target, std::function<void()> refresh)
{
    auto *popup = new Popup(pointer);
    popup->setAccessibleName(background ? Texts::backgroundColour() : Texts::fontColour());
    auto *content = new QWidget(popup);
    popup->layout()->addWidget(content);
    auto *column = new QVBoxLayout(content);
    column->setContentsMargins(4, 4, 4, 4);
    column->setSpacing(4);
    TypingState &state = target->typing();
    const std::optional<QColor> current =
        (background ? state.backgroundOn : state.colorOn) ? std::optional(background ? state.background : state.color)
                                                           : std::nullopt;
    // a colour (none: Automatic) on the selection when there is one, else for what is typed next
    const auto apply = [=](std::optional<QColor> colour) {
        TypingState &s = target->typing();
        if (target->hasSelection()) {
            target->styleSelection(background ? StyleKind::Background : StyleKind::Color, colour);
        } else {
            (background ? s.backgroundOn : s.colorOn) = colour.has_value();
            target->typingChanged();
        }
        if (colour) (background ? s.background : s.color) = *colour;
        refresh();
        popup->close();
    };
    auto *automatic = new MenuItem(Texts::automatic(), content);
    // a font colour shows as its A, a background as its chip
    const Icon sampleIcon = background ? Icon::BackgroundColor : Icon::Sample;
    automatic->setIcon(sampleIcon);
    automatic->setOn(!current);
    automatic->setLast(true);
    QObject::connect(automatic, &QAbstractButton::clicked, popup, [=] { apply(std::nullopt); });
    column->addWidget(automatic);
    auto *grid = new QGridLayout;
    grid->setSpacing(2);
    const auto colours = palette::formulaColours();
    for (int i = 0; i < int(colours.size()); ++i) {
        const QColor colour = background ? colours[size_t(i)].second : colours[size_t(i)].first;
        auto *sample = keep(Button::forIcon(sampleIcon, content));
        sample->setApplying(colour);
        sample->setToolTip(Texts::colourName(i));
        sample->setAccessibleName(Texts::colourName(i));
        sample->setChosen(current && *current == colour ? Chosen::Brackets : Chosen::No);
        QObject::connect(sample, &QAbstractButton::clicked, popup, [=] { apply(colour); });
        grid->addWidget(sample, i / 5, i % 5);
    }
    auto *other = keep(Button::forIcon(Icon::Plus, content));
    other->setToolTip(Texts::otherColour());
    other->setAccessibleName(Texts::otherColour());
    QObject::connect(other, &QAbstractButton::clicked, popup, [=] {
        const QColor chosen = QColorDialog::getColor(current.value_or(background ? roles().surface : roles().text),
                                                     popup->window(), Texts::otherColour());
        if (chosen.isValid()) apply(chosen);
    });
    grid->addWidget(other, 1, 4);
    column->addLayout(grid);
    popup->openNear(beside);
    return popup;
}

} // namespace

QWidget *makeAlignmentControls(Qt::Orientation orientation, Alignment current, std::function<void(Alignment)> choose)
{
    auto *group = new QWidget;
    group->setAccessibleName(Texts::alignment());
    QBoxLayout *box = line(orientation, group);
    const std::array<std::tuple<Alignment, Icon, QString>, 3> options = {{
        {Alignment::Left, Icon::AlignLeft, Texts::alignLeft()},
        {Alignment::Center, Icon::AlignCenter, Texts::centre()},
        {Alignment::Right, Icon::AlignRight, Texts::alignRight()},
    }};
    for (const auto &[alignment, icon, name] : options) {
        auto *button = keep(Button::forIcon(icon, group));
        button->setToolTip(name);
        button->setAccessibleName(name);
        button->setChosen(alignment == current ? Chosen::Brackets : Chosen::No);
        QObject::connect(button, &QAbstractButton::clicked, group, [choose, a = alignment] { choose(a); });
        box->addWidget(button);
    }
    return group;
}

QWidget *makeFormatControls(Qt::Orientation orientation, FormatTarget *target)
{
    auto *group = new QWidget;
    group->setAccessibleName(Texts::formulaFormatting());
    // in a row: B, I, the background, the text colour; in a column the same, one under another
    auto *grid = new QGridLayout(group);
    grid->setContentsMargins(0, 0, 0, 0);
    grid->setSpacing(2);
    const bool row = orientation == Qt::Horizontal;

    auto *bold = keep(Button::forIcon(Icon::Bold, group));
    auto *italic = keep(Button::forIcon(Icon::Italic, group));
    bold->setToolTip(Texts::bold() + QLatin1Char('\n') + Texts::boldMode());
    bold->setAccessibleName(Texts::bold());
    italic->setToolTip(Texts::italic() + QLatin1Char('\n') + Texts::italicMode());
    italic->setAccessibleName(Texts::italic());

    // the split buttons: the icon and its pointer
    struct Split {
        Button *icon;
        Button *pointer;
        bool background;
    };
    std::array<Split, 2> splits{};
    for (int k = 0; k < 2; ++k) {
        const bool background = k == 0;
        auto *split = new QWidget(group);
        auto *box = line(row ? Qt::Horizontal : Qt::Vertical, split);
        box->setSpacing(0);
        auto *icon = keep(Button::forIcon(background ? Icon::BackgroundColor : Icon::FontColor, split));
        auto *pointer = keep(Button::forPointer(!row, split));
        const QString name = background ? Texts::backgroundColour() : Texts::fontColour();
        icon->setToolTip(name);
        icon->setAccessibleName(name);
        pointer->setToolTip(Texts::coloursOf(name));
        pointer->setAccessibleName(Texts::coloursOf(name));
        box->addWidget(icon);
        box->addWidget(pointer);
        splits[size_t(k)] = {icon, pointer, background};
        if (row) grid->addWidget(split, 0, 2 + k);
        else grid->addWidget(split, 2 + k, 0);
    }
    grid->addWidget(bold, 0, 0);
    if (row) grid->addWidget(italic, 0, 1);
    else grid->addWidget(italic, 1, 0);

    const auto refresh = [=] {
        const TypingState &s = target->typing();
        bold->setActive(s.bold);
        italic->setActive(s.italic);
        for (const Split &split : splits) {
            split.icon->setActive(split.background ? s.backgroundOn : s.colorOn);
            split.icon->setApplying(split.background ? s.background : s.color);
        }
    };
    refresh();

    // bold / italic: on the selection; Ctrl+click turns the mode on or off; a click with nothing selected ends it
    const auto press = [=](bool isBold) {
        TypingState &s = target->typing();
        bool &mode = isBold ? s.bold : s.italic;
        if (QGuiApplication::keyboardModifiers() & Qt::ControlModifier) {
            mode = !mode;
            target->typingChanged();
        } else if (target->hasSelection()) {
            target->styleSelection(isBold ? StyleKind::Bold : StyleKind::Italic, std::nullopt);
        } else if (mode) {
            mode = false;
            target->typingChanged();
        }
        refresh();
    };
    QObject::connect(bold, &QAbstractButton::clicked, group, [=] { press(true); });
    QObject::connect(italic, &QAbstractButton::clicked, group, [=] { press(false); });
    for (const Split &split : splits) {
        // the icon: the colour it shows, on the selection; with no selection the typing colour on or off
        QObject::connect(split.icon, &QAbstractButton::clicked, group, [=] {
            TypingState &s = target->typing();
            if (target->hasSelection()) {
                target->styleSelection(split.background ? StyleKind::Background : StyleKind::Color,
                                       split.background ? s.background : s.color);
            } else {
                bool &on = split.background ? s.backgroundOn : s.colorOn;
                on = !on;
                target->typingChanged();
            }
            refresh();
        });
        QObject::connect(split.pointer, &QAbstractButton::clicked, group, [=] {
            split.pointer->setActive(true);
            Popup *popup = openColours(split.pointer, split.background, !row, target, refresh);
            QObject::connect(popup, &Popup::closed, split.pointer, [p = split.pointer] { p->setActive(false); });
        });
    }
    return group;
}

} // namespace editor
