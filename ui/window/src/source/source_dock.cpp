#include "source_dock.h"

#include "../controls/button.h"
#include "../controls/shade.h"
#include "../texts.h"
#include "../theme/roles.h"
#include "source_edit.h"

#include <QBoxLayout>
#include <QLabel>
#include <QPainter>
#include <QTimer>

namespace source {

using namespace theme;

namespace {

// the header row's height (today's 34 px), the notice's padding
constexpr int HeaderHeight = 34;

// The draft's state: a hatched notice with an ink rule on top.
class Notice : public QLabel {
public:
    explicit Notice(QWidget *parent) : QLabel(parent)
    {
        setFont(uiFont(QFont::DemiBold, TextSizeSmall));
        setContentsMargins(8, 2 + BoxRule, 8, 2);
        setMinimumHeight(22);
    }

protected:
    void paintEvent(QPaintEvent *event) override
    {
        QPainter painter(this);
        controls::paintShade(painter, rect(), controls::Shade::Hatch);
        painter.fillRect(QRect(0, 0, width(), BoxRule), roles().text);
        painter.end();
        QLabel::paintEvent(event);
    }
};

// The header: paper with a hairline under it.
class Header : public QWidget {
public:
    using QWidget::QWidget;

protected:
    void paintEvent(QPaintEvent *) override
    {
        QPainter painter(this);
        painter.fillRect(rect(), roles().surface);
        painter.fillRect(QRect(0, height() - 1, width(), 1), roles().line);
    }
};

} // namespace

SourceDock::SourceDock(formula::FormulaRows *rows, QWidget *parent) : QWidget(parent), rows_(rows)
{
    edit_ = new SourceEdit([rows](const QString &typed) {
        QList<SourceCompletions::Row> out;
        for (const auto &[label, text, preview] : rows->sourceCompletions(typed)) out.append({label, text, preview});
        return out;
    });
    header_ = new Header;
    header_->setFixedHeight(HeaderHeight);
    notice_ = new Notice(header_);
    reset_ = controls::Button::forSecondary(Texts::reset(), header_);
    reset_->setFocusPolicy(Qt::NoFocus);
    auto *row = new QHBoxLayout(header_);
    row->setContentsMargins(8, 0, 8, 1);
    row->setSpacing(12);
    row->addWidget(notice_);
    row->addStretch();
    row->addWidget(reset_);
    auto *column = new QVBoxLayout(this);
    column->setContentsMargins(0, 0, 0, 0);
    column->setSpacing(0);
    column->addWidget(header_);
    column->addWidget(edit_);
    header_->hide();

    connect(reset_, &QAbstractButton::clicked, this, [this] {
        setText(rows_->source());
        publish(edit_->toPlainText());
    });
    connect(edit_, &SourceEdit::edited, this, [this] {
        if (edit_->typingCommand()) held_ = true;
        else publish(edit_->toPlainText());
    });
    connect(edit_, &SourceEdit::completionsClosed, this, [this] {
        if (held_) publish(edit_->toPlainText());
    });
    connect(edit_, &SourceEdit::focusChanged, this, &SourceDock::focusChanged);
    sync();
}

QString SourceDock::draft() const
{
    return edit_->toPlainText();
}

void SourceDock::publish(const QString &text)
{
    held_ = false;
    const auto [state, error] = rows_->applySource(text);
    preview_ = state != formula::FormulaRows::Draft::Unclosed;
    if (preview_) accepted_ = text;
    dirty_ = !preview_ && text != accepted_;
    error_ = state == formula::FormulaRows::Draft::Applied ? QString() : error;
    updateHeader();
    emit stateChanged();
}

void SourceDock::setText(const QString &text)
{
    held_ = false;
    edit_->setSource(text);
    accepted_ = text;
    dirty_ = false;
    error_.clear();
    preview_ = true;
    updateHeader();
}

void SourceDock::sync()
{
    rows_->endPreview();
    setText(rows_->source());
    emit stateChanged();
}

void SourceDock::reapply()
{
    if (!error_.isEmpty()) publish(edit_->toPlainText());
}

void SourceDock::rowsChanged()
{
    if (focused_ || !error_.isEmpty()) return;
    const QString source = rows_->source();
    if (source != edit_->toPlainText()) setText(source);
}

void SourceDock::focusChanged(bool focused)
{
    if (focused) {
        focused_ = true;
        emit stateChanged();
        return;
    }
    // once the focus has settled (a click inside the dock gives it back)
    QTimer::singleShot(0, this, [this] {
        if (edit_->hasFocus()) return;
        if (held_) publish(edit_->toPlainText());
        focused_ = false;
        if (error_.isEmpty() && preview_) setText(rows_->source());
        emit stateChanged();
    });
}

void SourceDock::updateHeader()
{
    const bool erred = !error_.isEmpty();
    notice_->setVisible(erred);
    notice_->setText(error_ == QStringLiteral("incomplete-format-wrapper") ? Texts::incompleteWrapper() : Texts::unvalidatedPreview());
    reset_->setVisible(dirty_ || (erred && !preview_));
    header_->setVisible(dirty_ || erred);
}

} // namespace source
