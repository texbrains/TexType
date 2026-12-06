#include "editor_window.h"

#include "../controls/button.h"
#include "../controls/floating_box.h"
#include "../formula/formula_rows.h"
#include "../layout/module_layout.h"
#include "../texts.h"
#include "../theme/palette.h"
#include "../theme/roles.h"
#include "matrix_menu.h"
#include "size_control.h"
#include "symbol_panel.h"

#include <QBoxLayout>
#include <QCloseEvent>
#include <QLabel>
#include <QPainter>
#include <QScrollArea>
#include <QShortcut>
#include <QTimer>

namespace editor {

using namespace layout;
using namespace theme;

namespace {

// how long a message shows
constexpr int MessageMs = 4000;

// The window's modules and their default places: the layout button first on the bottom edge, then the size, the
// alignment and the formatting; undo / redo then Cancel and Insert at its end; the symbol panel on the right.
const ModuleSpec LayoutButtonPlace{QString(), false, false, Edge::Bottom, Half::Start, 0};
const ModuleSpec SizeSpec{QStringLiteral("size"), false, true, Edge::Bottom, Half::Start, 10};
const ModuleSpec AlignmentSpec{QStringLiteral("alignment"), false, true, Edge::Bottom, Half::Start, 20};
const ModuleSpec FormatSpec{QStringLiteral("format"), false, true, Edge::Bottom, Half::Start, 30};
const ModuleSpec HistorySpec{QStringLiteral("history"), false, true, Edge::Bottom, Half::End, 10};
const ModuleSpec ActionsSpec{QStringLiteral("actions"), false, false, Edge::Bottom, Half::End, 20};
const ModuleSpec SymbolsSpec{QStringLiteral("symbols"), true, true, Edge::Right, Half::Start, 0};

QBoxLayout *line(Qt::Orientation orientation, QWidget *parent, int spacing)
{
    auto *box = new QBoxLayout(orientation == Qt::Horizontal ? QBoxLayout::LeftToRight : QBoxLayout::TopToBottom, parent);
    box->setContentsMargins(0, 0, 0, 0);
    box->setSpacing(spacing);
    return box;
}

formula::RowsAlignment rowsAlignment(Alignment alignment)
{
    switch (alignment) {
    case Alignment::Left: return formula::RowsAlignment::Left;
    case Alignment::Right: return formula::RowsAlignment::Right;
    case Alignment::Center: return formula::RowsAlignment::Center;
    }
    return formula::RowsAlignment::Center;
}

} // namespace

EditorWindow::EditorWindow(LayoutStore store, QWidget *parent) : QWidget(parent)
{
    // the colours the colour buttons apply at first: red text, a yellow background
    const auto colours = palette::formulaColours();
    typing_.color = colours[8].first;
    typing_.background = colours[3].second;

    rows_ = new formula::FormulaRows;
    auto *scroll = new QScrollArea;
    scroll->setWidget(rows_);
    scroll->setWidgetResizable(true);
    scroll->setFrameShape(QFrame::NoFrame);

    QList<Module> modules;
    modules.append({SizeSpec, Texts::size(), [this](Qt::Orientation orientation) {
                        return makeSizeControl(orientation, fontSizePt_, [this](double pt) {
                            fontSizePt_ = pt;
                            modules_->remake();
                            rows_->setFocus();
                        });
                    }});
    modules.append({AlignmentSpec, Texts::alignment(), [this](Qt::Orientation orientation) {
                        return makeAlignmentControls(orientation, alignment_, [this](Alignment alignment) {
                            alignment_ = alignment;
                            rows_->setAlignment(rowsAlignment(alignment));
                            modules_->remake();
                            rows_->setFocus();
                        });
                    }});
    modules.append({FormatSpec, Texts::formatting(), [this](Qt::Orientation orientation) {
                        return makeFormatControls(orientation, this);
                    }});
    modules.append({HistorySpec, Texts::undoAndRedo(), [this](Qt::Orientation orientation) {
                        auto *group = new QWidget;
                        QBoxLayout *box = line(orientation, group, 2);
                        for (int k = 0; k < 2; ++k) {
                            const bool redo = k == 1;
                            auto *button = controls::Button::forIcon(redo ? controls::Icon::Redo : controls::Icon::Undo, group);
                            button->setFocusPolicy(Qt::NoFocus);
                            const QString name = redo ? Texts::redo() : Texts::undo();
                            button->setToolTip(Texts::withShortcut(name, redo ? QStringLiteral("Ctrl+Y") : QStringLiteral("Ctrl+Z")));
                            button->setAccessibleName(name);
                            connect(button, &QAbstractButton::clicked, this, [this, redo] {
                                rows_->undo(redo);
                                rows_->setFocus();
                            });
                            box->addWidget(button);
                            history_[size_t(k)] = button;
                        }
                        refreshHistory();
                        return group;
                    }});
    modules.append({ActionsSpec, Texts::cancelAndInsert(), [this](Qt::Orientation orientation) {
                        auto *group = new QWidget;
                        const bool compact = orientation == Qt::Vertical;
                        QBoxLayout *box = line(orientation, group, compact ? 2 : 8);
                        auto *cancel = controls::Button::forSecondary(Texts::cancel(), group);
                        const QString insertName = update_ ? Texts::update() : Texts::insert();
                        auto *insert = controls::Button::forPrimary(insertName, group);
                        // in a column: icons, named by their tooltips
                        if (compact) {
                            cancel->setCompact(controls::Icon::Close);
                            insert->setCompact(controls::Icon::Check);
                            insert->setToolTip(Texts::withShortcut(insertName, QStringLiteral("Ctrl+S")));
                        } else {
                            insert->setToolTip(Texts::withShortcut(Texts::insertAndClose(), QStringLiteral("Ctrl+S")));
                        }
                        cancel->setFocusPolicy(Qt::NoFocus);
                        insert->setFocusPolicy(Qt::NoFocus);
                        connect(cancel, &QAbstractButton::clicked, this, &EditorWindow::cancel);
                        connect(insert, &QAbstractButton::clicked, this, &EditorWindow::insert);
                        box->addWidget(cancel);
                        box->addWidget(insert);
                        return group;
                    }});
    modules.append({SymbolsSpec, Texts::symbolsAndTemplates(), [this](Qt::Orientation orientation) {
                        auto *panel = new SymbolPanel(orientation, letter_, tab_, [this](int tab) { tab_ = tab; });
                        connect(panel, &SymbolPanel::picked, this, [this](const QString &id) {
                            rows_->insertTemplate(id);
                            rows_->setFocus();
                        });
                        return panel;
                    }});
    modules_ = new ModuleLayout(modules, LayoutButtonPlace, scroll);
    auto *column = new QVBoxLayout(this);
    column->setContentsMargins(0, 0, 0, 0);
    column->addWidget(modules_);
    if (store.read) modules_->setStored(store.read());
    if (store.write) connect(modules_, &ModuleLayout::layoutChanged, this, store.write);

    connect(rows_, &formula::FormulaRows::changed, this, &EditorWindow::refreshHistory);
    connect(rows_, &formula::FormulaRows::menuRequested, this, [this](QPoint at) {
        openFormulaMenu(rows_, at, letter_, [this](int rows, int columns, int border) {
            rows_->insertMatrix(rows, columns, border);
            rows_->setFocus();
        });
    });
    auto *insertKey = new QShortcut(QKeySequence(Qt::CTRL | Qt::Key_S), this);
    connect(insertKey, &QShortcut::activated, this, &EditorWindow::insert);
    resize(960, 560);
}

EditorWindow::~EditorWindow() = default;

void EditorWindow::open(const QString &latex, double fontSizePt)
{
    rows_->setLatex(latex);
    rows_->setAlignment(rowsAlignment(alignment_));
    fontSizePt_ = wordFontSize(fontSizePt);
    update_ = !latex.isEmpty();
    opened_ = QString::number(fontSizePt_) + QLatin1Char('\n') + rows_->latex();
    finishing_ = false;
    typingChanged();
    modules_->remake();
    rows_->setFocus();
}

void EditorWindow::insert()
{
    if (finishing_) return;
    const QString latex = rows_->latex();
    if (latex.isEmpty()) return showMessage(Texts::enterAFormula());
    finishing_ = true;
    emit inserted(latex, fontSizePt_);
}

void EditorWindow::refuse(const QString &reason)
{
    finishing_ = false;
    showMessage(reason);
}

void EditorWindow::cancel()
{
    if (finishing_) return;
    finishing_ = true;
    emit cancelled();
}

void EditorWindow::closeEvent(QCloseEvent *event)
{
    // the title bar's close: a changed formula is inserted, anything else is cancelled
    const QString latex = rows_->latex();
    if (!latex.isEmpty() && QString::number(fontSizePt_) + QLatin1Char('\n') + latex != opened_) insert();
    else cancel();
    event->accept();
}

void EditorWindow::showMessage(const QString &text)
{
    if (message_) message_->deleteLater();
    message_ = new controls::FloatingBox(this);
    auto *label = new QLabel(text, message_);
    label->setFont(uiFont(QFont::DemiBold, 12));
    label->setContentsMargins(13, 9, 13, 9);
    message_->layout()->addWidget(label);
    message_->adjustSize();
    message_->move((width() - message_->width()) / 2, height() - 42 - message_->height());
    message_->show();
    message_->raise();
    QTimer::singleShot(MessageMs, message_, &QWidget::deleteLater);
}

void EditorWindow::refreshHistory()
{
    for (int k = 0; k < 2; ++k)
        if (history_[size_t(k)]) history_[size_t(k)]->setEnabled(rows_->canUndo(k == 1));
}

bool EditorWindow::hasSelection()
{
    return rows_->hasSelection();
}

void EditorWindow::styleSelection(StyleKind kind, std::optional<QColor> colour)
{
    const formula::SelectionStyle style = kind == StyleKind::Bold     ? formula::SelectionStyle::Bold
                                          : kind == StyleKind::Italic ? formula::SelectionStyle::Italic
                                          : kind == StyleKind::Color  ? formula::SelectionStyle::Color
                                                                      : formula::SelectionStyle::Background;
    rows_->styleSelection(style, colour);
    rows_->setFocus();
}

void EditorWindow::typingChanged()
{
    rows_->setTypingStyle(typing_.bold, typing_.italic, typing_.colorOn ? std::optional(typing_.color) : std::nullopt,
                          typing_.backgroundOn ? std::optional(typing_.background) : std::nullopt);
    rows_->setFocus();
}

void EditorWindow::paintEvent(QPaintEvent *)
{
    QPainter(this).fillRect(rect(), roles().surface);
}

} // namespace editor
