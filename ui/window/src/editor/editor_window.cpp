#include "editor_window.h"

#include "../controls/button.h"
#include "../controls/floating_box.h"
#include "../formula/formula_rows.h"
#include "../layout/module_layout.h"
#include "../recognition/recognition_module.h"
#include "../source/source_dock.h"
#include "../source/source_edit.h"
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
#include <QStackedWidget>

namespace editor {

using namespace layout;
using namespace theme;

namespace {

// The window's modules and their default places: the layout button first on the bottom edge, then the size, the
// alignment, the formatting and the LaTeX source toggle; undo / redo then Cancel and Insert at its end; the symbol
// panel on the right.
const ModuleSpec LayoutButtonPlace{QString(), false, false, Edge::Bottom, Half::Start, 0};
const ModuleSpec SizeSpec{QStringLiteral("size"), false, true, Edge::Bottom, Half::Start, 10};
const ModuleSpec AlignmentSpec{QStringLiteral("alignment"), false, true, Edge::Bottom, Half::Start, 20};
const ModuleSpec FormatSpec{QStringLiteral("format"), false, true, Edge::Bottom, Half::Start, 30};
const ModuleSpec SourceSpec{QStringLiteral("source"), false, true, Edge::Bottom, Half::Start, 40};
const ModuleSpec HistorySpec{QStringLiteral("history"), false, true, Edge::Bottom, Half::End, 10};
const ModuleSpec ActionsSpec{QStringLiteral("actions"), false, false, Edge::Bottom, Half::End, 20};
const ModuleSpec SymbolsSpec{QStringLiteral("symbols"), true, true, Edge::Right, Half::Start, 0};
// the main window's: recognition and the settings after the source toggle
const ModuleSpec RecognizeSpec{QStringLiteral("recognize"), false, true, Edge::Bottom, Half::Start, 50};
const ModuleSpec SettingsSpec{QStringLiteral("settings"), false, true, Edge::Bottom, Half::Start, 60};

// the LaTeX source's size where it has a place of its own: its height on the top and bottom, its width on a side
constexpr QSize SourceSize{320, 190};
const QString SourceShortcut = QStringLiteral("Ctrl+\\");

// The rows' place while the source holds a draft that does not even preview: the notice on a hatched band under an
// ink rule (the LaTeX logo and "Incomplete LaTeX environment"), the draft under it.
class DraftPanel : public QWidget {
public:
    explicit DraftPanel(QLabel *code)
    {
        setAccessibleName(Texts::unclosedLatex());
        code->setFont(codeFont(QFont::Normal, 12));
        code->setTextFormat(Qt::PlainText);
        code->setWordWrap(true);
        code->setAlignment(Qt::AlignLeft | Qt::AlignTop);
        auto *column = new QVBoxLayout(this);
        column->setContentsMargins(34, 10 + HeadingHeight + 10, 34, 26);
        column->addWidget(code);
        column->addStretch();
    }

protected:
    void paintEvent(QPaintEvent *) override
    {
        const Roles &r = roles();
        QPainter painter(this);
        painter.fillRect(rect(), r.surface);
        const QRect heading(34, 10, width() - 68, HeadingHeight);
        controls::paintShade(painter, heading, controls::Shade::Hatch);
        painter.fillRect(QRect(heading.topLeft(), QSize(heading.width(), BoxRule)), r.text);
        const QSizeF logo = controls::iconSize(controls::Icon::Latex, true);
        const QRectF logoBox(heading.left() + 8, heading.center().y() - logo.height() / 2 + 1, logo.width(), logo.height());
        controls::paintIcon(painter, logoBox, controls::Icon::Latex, r.text, true);
        painter.setPen(r.text);
        painter.setFont(uiFont(QFont::DemiBold, TextSize));
        painter.drawText(QRectF(logoBox.right() + 8, heading.top() + BoxRule, heading.width(), heading.height() - BoxRule),
                         Qt::AlignLeft | Qt::AlignVCenter, Texts::incompleteEnvironment());
    }

private:
    static constexpr int HeadingHeight = 32;
};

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

EditorWindow::EditorWindow(LayoutStore store, Purpose purpose, recognition::Recognizer *recognizer, QWidget *parent)
    : QWidget(parent), purpose_(purpose)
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
    draft_ = new QLabel;
    centre_ = new QStackedWidget;
    centre_->addWidget(scroll);
    centre_->addWidget(new DraftPanel(draft_));
    dock_ = new source::SourceDock(rows_);
    dock_->setAccessibleName(Texts::latexSource());
    dock_->hide();

    QList<Module> modules;
    // the size the formula goes into the document at: only for an add-in (the main window copies LaTeX)
    if (purpose_ == Purpose::Insert)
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
    modules.append({SourceSpec, Texts::latexSource(), [this](Qt::Orientation orientation) {
                        auto *button = controls::Button::forIcon(controls::Icon::Latex);
                        // in a column only its icon, at the column's width
                        if (orientation == Qt::Vertical) button->setCompact(controls::Icon::Latex);
                        button->setFocusPolicy(Qt::NoFocus);
                        button->setActive(sourceOpen_);
                        const QString name = sourceOpen_ ? Texts::hideLatexSource() : Texts::showLatexSource();
                        button->setAccessibleName(name);
                        button->setToolTip(Texts::withShortcut(name, SourceShortcut));
                        connect(button, &QAbstractButton::clicked, this, [this] { setSourceOpen(!sourceOpen_); });
                        return button;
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
                                // a step replayed ends the source's draft; the source shows the formula again
                                rows_->endPreview();
                                rows_->undo(redo);
                                if (sourceOpen_) dock_->sync();
                                rows_->setFocus();
                            });
                            box->addWidget(button);
                            history_[size_t(k)] = button;
                        }
                        refreshHistory();
                        return group;
                    }});
    const QString actions = purpose_ == Purpose::Copy ? Texts::copy() : Texts::cancelAndInsert();
    modules.append({ActionsSpec, actions, [this](Qt::Orientation orientation) {
                        auto *group = new QWidget;
                        const bool compact = orientation == Qt::Vertical;
                        QBoxLayout *box = line(orientation, group, compact ? 2 : 8);
                        if (purpose_ == Purpose::Copy) {
                            auto *copy = controls::Button::forPrimary(Texts::copy(), group);
                            if (compact) copy->setCompact(controls::Icon::Check);
                            copy->setToolTip(Texts::withShortcut(Texts::copy(), QStringLiteral("Ctrl+S")));
                            copy->setFocusPolicy(Qt::NoFocus);
                            connect(copy, &QAbstractButton::clicked, this, &EditorWindow::insert);
                            box->addWidget(copy);
                            return group;
                        }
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
    if (purpose_ == Purpose::Copy) {
        Q_ASSERT_X(recognizer, "EditorWindow", "the main window recognises through the program's recognizer");
        recognition_ = new recognition::RecognitionModule(this, rows_, recognizer, [this](const QString &text) { showMessage(text); });
        connect(recognition_, &recognition::RecognitionModule::modelsWanted, this, [this] { emit settingsWanted(true); });
        connect(rows_, &formula::FormulaRows::imagePasted, recognition_, &recognition::RecognitionModule::fromImage);
        modules.append({RecognizeSpec, Texts::recognition(), [this](Qt::Orientation orientation) { return recognition_->make(orientation); }});
        modules.append({SettingsSpec, Texts::settings(), [this](Qt::Orientation) {
                            auto *button = controls::Button::forIcon(controls::Icon::Settings);
                            button->setFocusPolicy(Qt::NoFocus);
                            button->setAccessibleName(Texts::settings());
                            button->setToolTip(Texts::settings());
                            connect(button, &QAbstractButton::clicked, this, [this] { emit settingsWanted(false); });
                            return button;
                        }});
    }
    modules_ = new ModuleLayout(modules, LayoutButtonPlace, centre_);
    auto *column = new QVBoxLayout(this);
    column->setContentsMargins(0, 0, 0, 0);
    column->addWidget(modules_);
    if (store.read) modules_->setStored(store.read());
    if (store.write) connect(modules_, &ModuleLayout::layoutChanged, this, store.write);

    connect(modules_, &ModuleLayout::layoutChanged, this, &EditorWindow::placeSource);
    connect(rows_, &formula::FormulaRows::changed, this, [this] {
        refreshHistory();
        if (sourceOpen_) dock_->rowsChanged();
    });
    connect(rows_, &formula::FormulaRows::previewActivated, this, [this] {
        if (dock_->error().isEmpty()) rows_->setFocus(Qt::MouseFocusReason);
    });
    connect(dock_, &source::SourceDock::stateChanged, this, &EditorWindow::followSource);
    auto *sourceKey = new QShortcut(QKeySequence(Qt::CTRL | Qt::Key_Backslash), this);
    connect(sourceKey, &QShortcut::activated, this, &EditorWindow::toggleSourceFocus);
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
    dock_->sync();
    fontSizePt_ = wordFontSize(fontSizePt);
    update_ = !latex.isEmpty();
    opened_ = QString::number(fontSizePt_) + QLatin1Char('\n') + ownLatex();
    finishing_ = false;
    typingChanged();
    modules_->remake();
    rows_->setFocus();
}

void EditorWindow::insert()
{
    if (finishing_) return;
    if (purpose_ == Purpose::Copy) {
        // the rows' own formula, not a draft's preview
        const bool previewing = rows_->previewing();
        rows_->endPreview();
        const bool empty = rows_->latex().isEmpty();
        if (!empty) rows_->copyAll();
        if (previewing) dock_->reapply();
        return showMessage(empty ? Texts::enterAFormulaToCopy() : Texts::copied());
    }
    const QString latex = ownLatex();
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
    if (purpose_ == Purpose::Copy) return event->accept();
    // the title bar's close: a changed formula is inserted, anything else is cancelled; the window stays until the
    // formula ends (a refused insert keeps it open with the reason)
    event->ignore();
    const QString latex = ownLatex();
    if (!latex.isEmpty() && QString::number(fontSizePt_) + QLatin1Char('\n') + latex != opened_) insert();
    else cancel();
}

QString EditorWindow::message() const
{
    return controls::messageOf(this);
}

void EditorWindow::showMessage(const QString &text)
{
    controls::showMessage(this, text);
}

QString EditorWindow::ownLatex()
{
    if (!rows_->previewing()) return rows_->latex();
    rows_->endPreview();
    const QString latex = rows_->latex();
    dock_->reapply();
    return latex;
}

void EditorWindow::setSourceOpen(bool open)
{
    sourceOpen_ = open;
    // opened, it shows the formula; closed, its draft ends and the rows answer again
    if (open) dock_->sync();
    else rows_->endPreview();
    placeSource();
    followSource();
}

void EditorWindow::placeSource()
{
    if (!sourceOpen_) return modules_->hideTransient();
    const Edge edge = modules_->edgeOf(SourceSpec.id).value_or(modules_->edgeOf(SymbolsSpec.id).value_or(Edge::Bottom));
    modules_->showTransient(dock_, QStringLiteral("source"), edge, SourceSize);
}

void EditorWindow::followSource()
{
    const bool erred = sourceOpen_ && !dock_->error().isEmpty();
    rows_->setPreviewOnly(sourceOpen_ && (dock_->focused() || erred));
    draft_->setText(dock_->draft());
    centre_->setCurrentIndex(erred && !dock_->previewing() ? 1 : 0);
    refreshHistory();
}

void EditorWindow::toggleSourceFocus()
{
    if (sourceOpen_ && dock_->edit()->hasFocus()) return rows_->setFocus(Qt::ShortcutFocusReason);
    if (!sourceOpen_) setSourceOpen(true);
    dock_->edit()->setFocus(Qt::ShortcutFocusReason);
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
