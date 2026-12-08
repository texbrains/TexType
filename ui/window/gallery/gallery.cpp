// Every control in every state, in one language: gallery [--lang zh|en] [--shot <file.png>]. With --shot it draws
// the window into a picture without showing it, and quits. The states are forced
// (setShown) so one look shows them all; the controls also react to the pointer. The captions name the states for
// the reviewer and are not texts of the product.

#include "../src/controls/button.h"
#include "../src/controls/floating_box.h"
#include "../src/controls/menu_item.h"
#include "../src/language.h"
#include "../src/texts.h"
#include "../src/theme/palette.h"
#include "../src/theme/roles.h"

#include <QApplication>
#include <QCommandLineParser>
#include <QGridLayout>
#include <QHBoxLayout>
#include <QLabel>
#include <QPainter>
#include <QVBoxLayout>

using namespace controls;
using namespace theme;

namespace {

// A small caption for the reviewer.
QLabel *caption(const QString &words, qreal size = TextSizeSmall, QFont::Weight weight = QFont::Normal)
{
    auto *label = new QLabel(words);
    label->setFont(uiFont(weight, size));
    QPalette colours = label->palette();
    colours.setColor(QPalette::WindowText, weight == QFont::Normal ? roles().textMuted : roles().text);
    label->setPalette(colours);
    return label;
}

// A control with its state's name under it.
QWidget *state(const QString &name, QWidget *control)
{
    auto *cell = new QWidget;
    auto *column = new QVBoxLayout(cell);
    column->setContentsMargins(0, 0, 0, 0);
    column->setSpacing(3);
    column->addWidget(control, 0, Qt::AlignHCenter);
    column->addWidget(caption(name, 9), 0, Qt::AlignHCenter);
    return cell;
}

// An icon and its pointer, side by side or in a column.
QWidget *split(Icon drawing, QColor applies, bool column, Button *pointer)
{
    auto *parts = new QWidget;
    QBoxLayout *layout = column ? static_cast<QBoxLayout *>(new QVBoxLayout(parts)) : new QHBoxLayout(parts);
    layout->setContentsMargins(0, 0, 0, 0);
    layout->setSpacing(0);
    auto *icon = Button::forIcon(drawing);
    icon->setApplying(applies);
    layout->addWidget(icon);
    layout->addWidget(pointer, 0, column ? Qt::AlignHCenter : Qt::AlignVCenter);
    return parts;
}

template <typename Change> Button *with(Button *button, Change change)
{
    change(button);
    return button;
}

template <typename Change> MenuItem *with(MenuItem *item, Change change)
{
    change(item);
    return item;
}

// A paper page with sections of rows: a caption at the left, the examples after it.
class Page : public QWidget {
public:
    Page()
    {
        rows_ = new QVBoxLayout(this);
        rows_->setContentsMargins(16, 16, 16, 16);
        rows_->setSpacing(6);
    }

    void section(const QString &title)
    {
        auto *label = caption(title, TextSizeSmall, QFont::DemiBold);
        label->setContentsMargins(0, 14, 0, 4);
        rows_->addWidget(label);
    }

    void row(const QString &name, const QList<QWidget *> &items)
    {
        auto *line = new QHBoxLayout;
        line->setSpacing(14);
        auto *label = caption(name);
        label->setFixedWidth(92);
        line->addWidget(label);
        for (QWidget *item : items) line->addWidget(item, 0, Qt::AlignVCenter);
        line->addStretch();
        rows_->addLayout(line);
    }

    void add(QLayout *layout) { rows_->addLayout(layout); }
    void add(QWidget *widget) { rows_->addWidget(widget); }

protected:
    void paintEvent(QPaintEvent *) override { QPainter(this).fillRect(rect(), roles().surface); }

private:
    QVBoxLayout *rows_;
};

// The hairline between two modules of a bar (the docks draw it in the editor window).
class Rule : public QWidget {
public:
    Rule() { setFixedSize(17, IconButtonSize); }

protected:
    void paintEvent(QPaintEvent *) override { QPainter(this).fillRect(QRect(8, 4, 1, height() - 8), roles().line); }
};

QWidget *gallery(bool chinese)
{
    const auto colours = palette::formulaColours();
    const QColor red = colours[8].first;
    const QColor yellow = colours[3].second;
    auto *page = new Page;
    page->setWindowTitle(QStringLiteral("Controls"));
    auto *title = caption(chinese ? QStringLiteral("中文") : QStringLiteral("English"), TextSize, QFont::Bold);
    page->add(title);

    page->section(QStringLiteral("Icons"));
    QList<QWidget *> icons;
    for (Icon drawing : AllIcons) {
        auto *button = Button::forIcon(drawing);
        if (drawing == Icon::FontColor || drawing == Icon::Sample) button->setApplying(red);
        if (drawing == Icon::BackgroundColor) button->setApplying(yellow);
        icons << button;
    }
    page->row(QStringLiteral("normal size"), icons);

    page->section(QStringLiteral("Buttons"));
    page->row(QStringLiteral("icon"),
              {state(QStringLiteral("normal"), Button::forIcon(Icon::AlignLeft)),
               state(QStringLiteral("hover"), with(Button::forIcon(Icon::AlignLeft), [](Button *b) { b->setShown(Shown::Hovered); })),
               state(QStringLiteral("on"), with(Button::forIcon(Icon::Bold), [](Button *b) { b->setActive(true); })),
               state(QStringLiteral("pressed"), with(Button::forIcon(Icon::AlignLeft), [](Button *b) { b->setShown(Shown::Pressed); })),
               state(QStringLiteral("chosen"), with(Button::forIcon(Icon::AlignCenter), [](Button *b) { b->setChosen(Chosen::Brackets); })),
               state(QStringLiteral("solid"), with(Button::forIcon(Icon::Matrix), [](Button *b) { b->setChosen(Chosen::Solid); })),
               state(QStringLiteral("disabled"), with(Button::forIcon(Icon::Undo), [](Button *b) { b->setEnabled(false); })),
               state(QStringLiteral("logo"), Button::forIcon(Icon::Latex)),
               state(QStringLiteral("logo, on"), with(Button::forIcon(Icon::Latex), [](Button *b) { b->setActive(true); }))});
    page->row(QStringLiteral("colour + pointer"),
              {state(QStringLiteral("normal"), split(Icon::FontColor, red, false, Button::forPointer(false))),
               state(QStringLiteral("hover"), split(Icon::FontColor, red, false, with(Button::forPointer(false), [](Button *b) { b->setShown(Shown::Hovered); }))),
               state(QStringLiteral("open"), split(Icon::BackgroundColor, yellow, false, with(Button::forPointer(false), [](Button *b) { b->setActive(true); }))),
               state(QStringLiteral("disabled"), split(Icon::BackgroundColor, yellow, false, with(Button::forPointer(false), [](Button *b) { b->setEnabled(false); }))),
               state(QStringLiteral("column"), split(Icon::FontColor, red, true, Button::forPointer(true))),
               state(QStringLiteral("column, hover"), split(Icon::FontColor, red, true, with(Button::forPointer(true), [](Button *b) { b->setShown(Shown::Hovered); })))});
    page->row(QStringLiteral("text (tab)"),
              {state(QStringLiteral("normal"), Button::forTab(Texts::tab(0))),
               state(QStringLiteral("hover"), with(Button::forTab(Texts::tab(1)), [](Button *b) { b->setShown(Shown::Hovered); })),
               state(QStringLiteral("pressed"), with(Button::forTab(Texts::tab(2)), [](Button *b) { b->setShown(Shown::Pressed); })),
               state(QStringLiteral("chosen"), with(Button::forTab(Texts::tab(5)), [](Button *b) { b->setChosen(Chosen::Brackets); })),
               state(QStringLiteral("disabled"), with(Button::forTab(Texts::tab(8)), [](Button *b) { b->setEnabled(false); }))});
    page->row(QStringLiteral("secondary"),
              {state(QStringLiteral("normal"), Button::forSecondary(Texts::cancel())),
               state(QStringLiteral("hover"), with(Button::forSecondary(Texts::cancel()), [](Button *b) { b->setShown(Shown::Hovered); })),
               state(QStringLiteral("pressed"), with(Button::forSecondary(Texts::cancel()), [](Button *b) { b->setShown(Shown::Pressed); })),
               state(QStringLiteral("disabled"), with(Button::forSecondary(Texts::reset()), [](Button *b) { b->setEnabled(false); })),
               state(QStringLiteral("compact"), with(Button::forSecondary(Texts::cancel()), [](Button *b) { b->setCompact(Icon::Close); })),
               state(QStringLiteral("compact, hover"), with(Button::forSecondary(Texts::cancel()), [](Button *b) { b->setCompact(Icon::Close); b->setShown(Shown::Hovered); }))});
    page->row(QStringLiteral("primary"),
              {state(QStringLiteral("normal"), Button::forPrimary(Texts::insert())),
               state(QStringLiteral("edited"), Button::forPrimary(Texts::update())),
               state(QStringLiteral("busy"), with(Button::forPrimary(Texts::insert()), [](Button *b) { b->setBusy(true); })),
               state(QStringLiteral("disabled"), with(Button::forPrimary(Texts::insert()), [](Button *b) { b->setEnabled(false); })),
               state(QStringLiteral("compact"), with(Button::forPrimary(Texts::insert()), [](Button *b) { b->setCompact(Icon::Check); }))});

    page->section(QStringLiteral("A bar as in today's editor"));
    {
        auto *bar = new QHBoxLayout;
        bar->setSpacing(0);
        const auto rule = [] { return new Rule; };
        bar->addWidget(Button::forIcon(Icon::Layout));
        bar->addWidget(rule());
        bar->addWidget(with(Button::forIcon(Icon::AlignLeft), [](Button *b) { b->setChosen(Chosen::Brackets); }));
        bar->addWidget(Button::forIcon(Icon::AlignCenter));
        bar->addWidget(Button::forIcon(Icon::AlignRight));
        bar->addWidget(rule());
        bar->addWidget(Button::forIcon(Icon::Bold));
        bar->addWidget(Button::forIcon(Icon::Italic));
        bar->addWidget(split(Icon::BackgroundColor, colours[3].second, false, Button::forPointer(false)));
        bar->addWidget(split(Icon::FontColor, colours[5].first, false, Button::forPointer(false)));
        bar->addWidget(rule());
        bar->addWidget(Button::forIcon(Icon::Latex));
        bar->addStretch();
        bar->addWidget(Button::forIcon(Icon::Undo));
        bar->addWidget(with(Button::forIcon(Icon::Redo), [](Button *b) { b->setEnabled(false); }));
        bar->addWidget(rule());
        bar->addWidget(Button::forSecondary(Texts::cancel()));
        bar->addWidget(Button::forPrimary(Texts::insert()));
        page->add(bar);
    }

    page->section(QStringLiteral("Boxes and menu rows"));
    auto *menu = new FloatingBox;
    menu->setFixedWidth(190 + BoxShadowOffset);
    menu->layout()->addWidget(with(new MenuItem(Texts::insertMatrix()), [](MenuItem *m) { m->setIcon(Icon::Matrix); m->setOpens(true); }));
    menu->layout()->addWidget(with(new MenuItem(Texts::editLayout()), [](MenuItem *m) { m->setIcon(Icon::Layout); m->setShown(Shown::Hovered); }));
    menu->layout()->addWidget(with(new MenuItem(Texts::defaultLayout()), [](MenuItem *m) { m->setIcon(Icon::Reset); m->setOn(true); }));
    menu->layout()->addWidget(with(new MenuItem(Texts::removedModules()), [](MenuItem *m) { m->setIcon(Icon::Trash); m->setLast(true); }));

    // the colour menu as today's editor has it: Automatic, then the nine colours and another colour, five a row
    auto *colourMenu = new FloatingBox;
    colourMenu->setFixedWidth(170 + BoxShadowOffset);
    colourMenu->layout()->addWidget(with(new MenuItem(Texts::automatic()), [](MenuItem *m) { m->setIcon(Icon::Sample); m->setOn(true); }));
    auto *samples = new QWidget;
    auto *grid = new QGridLayout(samples);
    grid->setContentsMargins(4, 4, 4, 4);
    grid->setSpacing(4);
    for (int i = 0; i < int(colours.size()); ++i) {
        auto *sample = Button::forIcon(Icon::Sample);
        sample->setApplying(colours[i].first);
        sample->setToolTip(Texts::colourName(i));
        if (i == 8) sample->setChosen(Chosen::Brackets);
        grid->addWidget(sample, i / 5, i % 5);
    }
    auto *other = Button::forIcon(Icon::Plus);
    other->setToolTip(Texts::otherColour());
    grid->addWidget(other, 1, 4);
    colourMenu->layout()->addWidget(samples);

    auto *boxes = new QHBoxLayout;
    boxes->setSpacing(24);
    boxes->addWidget(menu, 0, Qt::AlignTop);
    boxes->addWidget(colourMenu, 0, Qt::AlignTop);
    boxes->addStretch();
    page->add(boxes);

    page->section(QStringLiteral("Texts"));
    auto *words = new QGridLayout;
    words->setHorizontalSpacing(12);
    words->setVerticalSpacing(2);
    const QStringList list = {Texts::undoAndRedo(), Texts::shapeOfNewFormula(), Texts::alignment(),
                              Texts::formulaFormatting(), Texts::symbolsAndTemplates(), Texts::showLatexSource(),
                              Texts::incompleteEnvironment(), Texts::matrixRowsAndColumns(),
                              Texts::withShortcut(Texts::undo(), QStringLiteral("Ctrl+Z")),
                              Texts::coloursOf(Texts::fontColour()), Texts::points(10.5), Texts::matrixSize(2, 3)};
    for (int i = 0; i < list.size(); ++i) {
        auto *label = caption(list[i]);
        QPalette text = label->palette();
        text.setColor(QPalette::WindowText, roles().text);
        label->setPalette(text);
        words->addWidget(label, i / 4, i % 4);
    }
    page->add(words);
    return page;
}

} // namespace

int main(int argc, char **argv)
{
    QApplication app(argc, argv);
    QCommandLineParser options;
    options.addOption({QStringLiteral("lang"), QStringLiteral("zh or en"), QStringLiteral("language"),
                       language::systemIsChinese() ? QStringLiteral("zh") : QStringLiteral("en")});
    options.addOption({QStringLiteral("shot"), QStringLiteral("save the window as a picture and quit"),
                       QStringLiteral("file")});
    options.process(app);
    const bool chinese = options.value(QStringLiteral("lang")) == QStringLiteral("zh");
    language::install(app, chinese ? language::Shown::Chinese : language::Shown::English);

    QWidget *window = gallery(chinese);
    window->resize(820, 640);
    if (options.isSet(QStringLiteral("shot"))) {
        // drawn without showing the window
        return window->grab().save(options.value(QStringLiteral("shot"))) ? 0 : 1;
    }
    window->show();
    return app.exec();
}
