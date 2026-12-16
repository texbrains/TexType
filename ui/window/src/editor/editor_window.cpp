#include "editor_window.h"

#include "../controls/button.h"
#include "../controls/floating_box.h"
#include "../controls/window_edges.h"
#include "../formula/formula_rows.h"
#include "../layout/module_layout.h"
#include "../recognition/recognition_module.h"
#include "../source/source_dock.h"
#include "../source/source_edit.h"
#include "../texts.h"
#include "../theme/palette.h"
#include "../theme/roles.h"
#include "matrix_menu.h"
#include "popup.h"
#include "symbol_panel.h"

#include <QBoxLayout>
#include <QCloseEvent>
#include <QMouseEvent>
#include <QLabel>
#include <QPainter>
#include <QScrollArea>
#include <QShortcut>
#include <QStackedWidget>
#include <QWindow>

namespace editor {

using namespace layout;
using namespace theme;

namespace {

// The window's modules and their default places: the layout button first on the bottom edge, then the alignment, the
// formatting and the LaTeX source toggle; undo / redo then the actions at its end; the symbol panel on the right.
const ModuleSpec LayoutButtonPlace{QString(), false, false, Edge::Bottom, Half::Start, 0};
const ModuleSpec AlignmentSpec{QStringLiteral("alignment"), false, true, Edge::Bottom, Half::Start, 20};
const ModuleSpec FormatSpec{QStringLiteral("format"), false, true, Edge::Bottom, Half::Start, 30};
const ModuleSpec SourceSpec{QStringLiteral("source"), false, true, Edge::Bottom, Half::Start, 40};
// the panel's: numbering a display formula, right of the source toggle
const ModuleSpec NumberingSpec{QStringLiteral("numbering"), false, true, Edge::Bottom, Half::Start, 45};
const ModuleSpec HistorySpec{QStringLiteral("history"), false, true, Edge::Bottom, Half::End, 10};
const ModuleSpec ActionsSpec{QStringLiteral("actions"), false, false, Edge::Bottom, Half::End, 20};
const ModuleSpec SymbolsSpec{QStringLiteral("symbols"), true, true, Edge::Right, Half::Start, 0};
// recognition (both windows) and the main window's settings, after the source toggle
const ModuleSpec RecognizeSpec{QStringLiteral("recognize"), false, true, Edge::Bottom, Half::Start, 50};
const ModuleSpec SettingsSpec{QStringLiteral("settings"), false, true, Edge::Bottom, Half::Start, 60};

// the LaTeX source's size where it has a place of its own: its height on the top and bottom, its width on a side
constexpr QSize SourceSize{320, 190};
const QString SourceShortcut = QStringLiteral("Ctrl+\\");
// Enter inserts (Shift+Enter starts a new line; decided 2026-12-08); in the LaTeX source, where Enter starts a line,
// Ctrl+Enter does
const QString InsertShortcut = QStringLiteral("Enter");
// how far in from its sides the panel's edges resize it (logical pixels)
constexpr int ResizeEdge = 5;

// The rows' place while the source holds a draft that does not even preview: the notice on a hatched band under an
// ink rule (the LaTeX logo and "Incomplete LaTeX environment"), the draft under it.
class DraftPanel : public QWidget {
public:
    explicit DraftPanel(QLabel *code)
    {
        setAccessibleName(Texts::unclosedLatex());
        code->setFont(codeFont(QFont::Normal, TextSizeMedium));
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
        controls::paintNotice(painter, heading);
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
    // an empty formula from the start: the panel opens for a new one without being given any
    rows_->setLatex(QString());
    auto *scroll = new QScrollArea;
    scroll->setWidget(rows_);
    scroll->setWidgetResizable(true);
    scroll->setFrameShape(QFrame::NoFrame);
    draft_ = new QLabel;
    centre_ = new QStackedWidget;
    centre_->setObjectName(QStringLiteral("centre"));
    centre_->addWidget(scroll);
    centre_->addWidget(new DraftPanel(draft_));
    dock_ = new source::SourceDock(rows_);
    dock_->setAccessibleName(Texts::latexSource());
    dock_->hide();

    QList<Module> modules;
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
    // the panel: a display formula numbered or not, shown while a new display formula is chosen
    if (purpose_ == Purpose::Panel)
        modules.append({NumberingSpec, Texts::numbering(), [this](Qt::Orientation orientation) {
                            auto *toggle = controls::Button::forSecondary(Texts::numberedMark());
                            if (orientation == Qt::Vertical) toggle->setCompact(controls::Icon::Check);
                            toggle->setFocusPolicy(Qt::NoFocus);
                            toggle->setActive(mark_ == Mark::Numbered);
                            toggle->setAccessibleName(Texts::numbering());
                            toggle->setToolTip(Texts::numbering());
                            // only ever hidden here: shown before the layout takes it, a widget without a parent is a
                            // window of its own, and flashes up on the screen
                            if (update_ || mark_ == Mark::Inline || !numbering_) toggle->hide();
                            connect(toggle, &QAbstractButton::clicked, this, [this] {
                                mark_ = mark_ == Mark::Numbered ? Mark::Display : Mark::Numbered;
                                modules_->remake();
                                rows_->setFocus();
                            });
                            return toggle;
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
    const QString actions = purpose_ == Purpose::Copy ? Texts::copy() : Texts::shapeAndInsert();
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
                        // a new formula inline or display, the chosen one between brackets (none while an equation of the
                        // document is edited: it keeps its own)
                        if (!update_) {
                            auto *shape = new QWidget(group);
                            shape->setAccessibleName(Texts::shapeOfNewFormula());
                            // two icons apart as in the alignment and the formatting
                            QBoxLayout *choices = line(orientation, shape, 2);
                            for (const Mark each : {Mark::Inline, Mark::Display}) {
                                const bool display = each == Mark::Display;
                                // a picture of the layout, its name the tooltip (decided 2026-12-08)
                                const QString name = display ? Texts::displayMark() : Texts::inlineMark();
                                auto *choice = controls::Button::forIcon(display ? controls::Icon::DisplayMark : controls::Icon::InlineMark, shape);
                                choice->setAccessibleName(name);
                                choice->setToolTip(name);
                                choice->setChosen((mark_ != Mark::Inline) == display ? controls::Chosen::Brackets : controls::Chosen::No);
                                choice->setFocusPolicy(Qt::NoFocus);
                                connect(choice, &QAbstractButton::clicked, this, [this, each] {
                                    // display keeps its number, inline has none
                                    if (each == Mark::Inline || mark_ == Mark::Inline) mark_ = each;
                                    modules_->remake();
                                    rows_->setFocus();
                                });
                                choices->addWidget(choice);
                            }
                            box->addWidget(shape);
                        }
                        // the main action as a symbol: an arrow into the caret, for inserting and updating alike, an icon
                        // button's size like every other, its solid ink marking it; its name and shortcut the tooltip
                        // (decided 2026-12-08)
                        const QString insertName = update_ ? Texts::update() : Texts::insert();
                        auto *insert = controls::Button::forPrimary(insertName, group);
                        insert->setCompact(controls::Icon::Insert);
                        insert->setAccessibleName(insertName);
                        insert->setToolTip(Texts::withShortcut(insertName, InsertShortcut));
                        insert->setFocusPolicy(Qt::NoFocus);
                        connect(insert, &QAbstractButton::clicked, this, &EditorWindow::insert);
                        box->addWidget(insert);
                        auto *close = controls::Button::forIcon(controls::Icon::Close, group);
                        close->setFocusPolicy(Qt::NoFocus);
                        close->setAccessibleName(Texts::closePanel());
                        close->setToolTip(Texts::closePanel());
                        connect(close, &QAbstractButton::clicked, this, &EditorWindow::close);
                        box->addWidget(close);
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
    Q_ASSERT_X(recognizer || purpose_ == Purpose::Panel, "EditorWindow", "the main window recognises through the program's recognizer");
    if (recognizer) {
        recognition_ = new recognition::RecognitionModule(this, rows_, recognizer, [this](const QString &text) { showMessage(text); });
        connect(recognition_, &recognition::RecognitionModule::modelsWanted, this, [this] { emit settingsWanted(true); });
        connect(rows_, &formula::FormulaRows::imagePasted, recognition_, &recognition::RecognitionModule::fromImage);
        modules.append({RecognizeSpec, Texts::recognition(), [this](Qt::Orientation orientation) { return recognition_->make(orientation); }});
    }
    if (purpose_ == Purpose::Copy) {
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
    // the panel has no frame of the system's: a hairline round it
    const int frame = purpose_ == Purpose::Panel ? 1 : 0;
    column->setContentsMargins(frame, frame, frame, frame);
    // the main window shows its settings in the formula's place
    face_ = new QStackedWidget;
    face_->addWidget(modules_);
    column->addWidget(face_);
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
    if (purpose_ == Purpose::Copy) {
        auto *copyKey = new QShortcut(QKeySequence(Qt::CTRL | Qt::Key_S), this);
        connect(copyKey, &QShortcut::activated, this, &EditorWindow::insert);
        resize(960, 560);
        return;
    }
    rows_->setEnterInserts(true);
    connect(rows_, &formula::FormulaRows::insertWanted, this, &EditorWindow::insert);
    for (const int key : {int(Qt::Key_Return), int(Qt::Key_Enter)}) {
        auto *insertKey = new QShortcut(QKeySequence(Qt::CTRL | key), this);
        connect(insertKey, &QShortcut::activated, this, &EditorWindow::insert);
    }
    auto *leaveKey = new QShortcut(QKeySequence(Qt::Key_Escape), this);
    connect(leaveKey, &QShortcut::activated, this, &EditorWindow::leave);
    resize(720, 320);
}

EditorWindow::~EditorWindow() = default;

void EditorWindow::open(const QString &latex)
{
    rows_->setLatex(latex);
    rows_->setAlignment(rowsAlignment(alignment_));
    dock_->sync();
    finishing_ = false;
    typingChanged();
    modules_->remake();
    rows_->setFocus();
}

void EditorWindow::setInput(const formula::InputSwitches &input)
{
    rows_->setInput(input);
}

void EditorWindow::setSettingsView(QWidget *view)
{
    Q_ASSERT_X(purpose_ == Purpose::Copy, "EditorWindow", "only the main window shows the settings");
    face_->addWidget(view);
}

void EditorWindow::showSettings(bool shown)
{
    if (face_->count() < 2) return;
    face_->setCurrentIndex(shown ? 1 : 0);
    if (!shown) rows_->setFocus();
}

bool EditorWindow::settingsShown() const
{
    return face_->currentIndex() == 1;
}

void EditorWindow::showNew(Mark mark)
{
    const bool changed = update_ || mark != mark_;
    mark_ = mark;
    if (update_) {
        update_ = false;
        unreadable_ = false;
        rows_->setLatex(kept_);
        kept_.clear();
        dock_->sync();
        controls::clearMessage(this);
    }
    finishing_ = false;
    if (changed) modules_->remake();
}

void EditorWindow::showEquation(const QString &latex)
{
    if (!update_) kept_ = ownLatex();
    update_ = true;
    unreadable_ = false;
    finishing_ = false;
    rows_->setLatex(latex);
    dock_->sync();
    controls::clearMessage(this);
    modules_->remake();
}

void EditorWindow::showUnreadable(const QString &reason)
{
    if (!update_) kept_ = ownLatex();
    update_ = true;
    unreadable_ = true;
    finishing_ = false;
    rows_->setLatex(QString());
    dock_->sync();
    modules_->remake();
    showMessage(reason);
}

void EditorWindow::setNumbering(bool numbering)
{
    if (numbering == numbering_) return;
    numbering_ = numbering;
    if (!numbering_ && mark_ == Mark::Numbered) mark_ = Mark::Display;
    modules_->remake();
}

void EditorWindow::written()
{
    finishing_ = false;
    if (update_) return;
    rows_->setLatex(QString());
    dock_->sync();
    controls::clearMessage(this);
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
    // an equation that cannot be read: its reason stays, there is nothing to update
    if (unreadable_) return;
    const QString latex = ownLatex();
    if (latex.isEmpty()) return showMessage(Texts::enterAFormula());
    finishing_ = true;
    emit inserted(latex, mark_);
}

void EditorWindow::refuse(const QString &reason)
{
    finishing_ = false;
    showMessage(reason);
}

void EditorWindow::leave()
{
    // an open box (a menu, the colours) closes first
    for (auto *popup : findChildren<Popup *>()) {
        if (popup->isVisible()) return void(popup->close());
    }
    emit left();
}

void EditorWindow::closeEvent(QCloseEvent *event)
{
    event->accept();
    if (purpose_ == Purpose::Panel) emit closed();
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

void EditorWindow::mousePressEvent(QMouseEvent *event)
{
    // a press no control took (it reaches the window): the system moves the panel while the button is held
    if (purpose_ != Purpose::Panel || event->button() != Qt::LeftButton) return QWidget::mousePressEvent(event);
    windowHandle()->startSystemMove();
    event->accept();
}

bool EditorWindow::nativeEvent(const QByteArray &eventType, void *message, qintptr *result)
{
    // the panel has no frame of the system's: its edges resize it
    if (purpose_ == Purpose::Panel && controls::resizeEdgeHit(message, ResizeEdge, devicePixelRatioF(), result)) return true;
    return QWidget::nativeEvent(eventType, message, result);
}

void EditorWindow::paintEvent(QPaintEvent *)
{
    QPainter painter(this);
    painter.fillRect(rect(), roles().surface);
    if (purpose_ == Purpose::Panel) {
        painter.setPen(roles().line);
        painter.drawRect(rect().adjusted(0, 0, -1, -1));
    }
}

} // namespace editor
