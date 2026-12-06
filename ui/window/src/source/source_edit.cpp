#include "source_edit.h"

#include "../theme/roles.h"

#include <QAbstractTextDocumentLayout>
#include <QKeyEvent>
#include <QMimeData>
#include <QPainter>
#include <QRegularExpression>
#include <QScrollBar>
#include <QSyntaxHighlighter>
#include <QTextBlock>
#include <QTextDocumentFragment>
#include <app_ffi.h>

namespace source {

using namespace theme;

namespace {

// a line of code (today's --source-line-height), the code's size, the line numbers' column and its padding, the
// text's margins (left, right, below the last line), the gap between the caret's line and the completions
constexpr int LineHeight = 24;
constexpr qreal CodeSize = 12;
constexpr qreal NumberSize = 11;
constexpr int GutterWidth = IconButtonSize;
constexpr int NumberPadding = 6;
constexpr int TextLeft = 8;
constexpr int TextRight = 10;
constexpr int TextBottom = 18;
constexpr int CompletionGap = 6;
const QString Indent = QStringLiteral("  ");

bool escaped(const QString &s, int index)
{
    int slashes = 0;
    for (int i = index - 1; i >= 0 && s[i] == QLatin1Char('\\'); --i) ++slashes;
    return slashes % 2 == 1;
}

// A line's code before its comment.
QString beforeComment(const QString &line)
{
    for (int i = 0; i < line.size(); ++i)
        if (line[i] == QLatin1Char('%') && !escaped(line, i)) return line.left(i);
    return line;
}

int leadingSpaces(const QString &line)
{
    int n = 0;
    while (n < line.size() && (line[n] == QLatin1Char(' ') || line[n] == QLatin1Char('\t'))) ++n;
    return n;
}

// The code in shades of the ink: commands (and environment names) in the ink, bold; numbers and strings soft;
// operators and brackets light; comments faint, italic; the rest in the ink.
class Highlighter : public QSyntaxHighlighter {
public:
    using QSyntaxHighlighter::QSyntaxHighlighter;

protected:
    void highlightBlock(const QString &text) override
    {
        const Roles &r = roles();
        QTextCharFormat command;
        command.setForeground(r.text);
        command.setFontWeight(QFont::DemiBold);
        QTextCharFormat soft;
        soft.setForeground(r.codeSoft);
        QTextCharFormat light;
        light.setForeground(r.codeLight);
        QTextCharFormat comment;
        comment.setForeground(r.codeFaint);
        comment.setFontItalic(true);
        static const QString operators = QStringLiteral("^_&=+-*/<>|!',;:$");
        static const QString brackets = QStringLiteral("{}[]()");
        for (int i = 0; i < text.size();) {
            const QChar c = text[i];
            if (c == QLatin1Char('%')) {
                setFormat(i, int(text.size()) - i, comment);
                return;
            }
            if (c == QLatin1Char('\\')) {
                int end = i + 1;
                while (end < text.size() && (text[end].isLetter() || text[end] == QLatin1Char('@'))) ++end;
                if (end == i + 1 && end < text.size()) ++end;
                const QStringView name = QStringView(text).mid(i + 1, end - i - 1);
                setFormat(i, end - i, command);
                // an environment's name
                if ((name == u"begin" || name == u"end") && end < text.size() && text[end] == QLatin1Char('{')) {
                    const qsizetype close = text.indexOf(QLatin1Char('}'), end);
                    if (close > end) {
                        setFormat(end, 1, light);
                        setFormat(end + 1, int(close - end - 1), command);
                        setFormat(int(close), 1, light);
                        end = int(close) + 1;
                    }
                }
                i = end;
                continue;
            }
            if (c.isDigit()) setFormat(i, 1, soft);
            else if (brackets.contains(c) || operators.contains(c)) setFormat(i, 1, light);
            ++i;
        }
    }
};

} // namespace

// The line numbers' column, closed off by a hairline.
class Gutter : public QWidget {
public:
    explicit Gutter(SourceEdit *edit) : QWidget(edit), edit_(edit) {}

protected:
    void paintEvent(QPaintEvent *event) override { edit_->paintGutter(event); }

private:
    SourceEdit *edit_;
};

SourceEdit::SourceEdit(Complete complete, QWidget *parent) : QTextEdit(parent), complete_(std::move(complete))
{
    setAcceptRichText(false);
    setFrameShape(QFrame::NoFrame);
    setFont(codeFont(QFont::Normal, CodeSize));
    setLineWrapMode(QTextEdit::WidgetWidth);
    setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
    QPalette colours = palette();
    colours.setColor(QPalette::Base, roles().surface);
    colours.setColor(QPalette::Text, roles().text);
    colours.setColor(QPalette::Highlight, roles().selection);
    colours.setColor(QPalette::HighlightedText, roles().text);
    setPalette(colours);
    gutter_ = new Gutter(this);
    setViewportMargins(GutterWidth + 1, 0, 0, 0);
    new Highlighter(document());
    setLook();
    document()->clearUndoRedoStacks();

    connect(this, &QTextEdit::textChanged, this, [this] {
        if (setting_) return;
        updateCompletions();
        emit edited();
    });
    connect(this, &QTextEdit::cursorPositionChanged, this, [this] {
        matchBrackets();
        gutter_->update();
        if (setting_) return;
        if (field_ >= 0) {
            const int at = textCursor().position();
            const bool inside = std::any_of(fields_.begin(), fields_.end(), [&](const QTextCursor &f) {
                return at >= f.selectionStart() && at <= f.selectionEnd();
            });
            if (!inside) endFields();
        }
        if (completions_ && completions_->isVisible()) updateCompletions();
    });
    connect(verticalScrollBar(), &QScrollBar::valueChanged, gutter_, qOverload<>(&QWidget::update));
}

SourceEdit::~SourceEdit() = default;

void SourceEdit::setLook()
{
    // every line 24 px. Qt sets a fixed-height line's baseline at 4/5 of it, lower than the middle the code stands in
    // today: the rows (rules, numbers, guides) are drawn that much lower, round the code.
    const QFontMetricsF metrics(font());
    shift_ = qMax(0, qRound(LineHeight * 4 / 5.0 - (LineHeight + metrics.ascent() - metrics.descent()) / 2));
    document()->setDocumentMargin(0);
    QTextFrameFormat frame = document()->rootFrame()->frameFormat();
    frame.setLeftMargin(TextLeft);
    frame.setRightMargin(TextRight);
    frame.setTopMargin(0);
    frame.setBottomMargin(TextBottom);
    document()->rootFrame()->setFrameFormat(frame);
    QTextBlockFormat block;
    block.setLineHeight(LineHeight, QTextBlockFormat::FixedHeight);
    QTextCursor all(document());
    all.select(QTextCursor::Document);
    all.mergeBlockFormat(block);
}

void SourceEdit::setSource(const QString &text)
{
    if (text == toPlainText()) return;
    setting_ = true;
    const int at = textCursor().position();
    endFields();
    document()->setUndoRedoEnabled(false);
    setPlainText(text);
    setLook();
    document()->setUndoRedoEnabled(true);
    QTextCursor caret(document());
    caret.setPosition(qMin(at, int(text.size())));
    setTextCursor(caret);
    setting_ = false;
    matchBrackets();
}

std::pair<int, QString> SourceEdit::commandBefore() const
{
    static const QRegularExpression command(QStringLiteral("\\\\(?:begin\\{[A-Za-z*]*|[A-Za-z]*)$"));
    const QTextCursor c = textCursor();
    const QString before = c.block().text().left(c.positionInBlock());
    const QRegularExpressionMatch m = command.match(before);
    // not the second backslash of a row break (\\)
    if (!m.hasMatch() || escaped(before, int(m.capturedStart()))) return {-1, {}};
    return {c.block().position() + int(m.capturedStart()), m.captured()};
}

bool SourceEdit::typingCommand() const
{
    return completions_ && completions_->isVisible() && !textCursor().hasSelection() && commandBefore().second.size() >= 2;
}

void SourceEdit::updateCompletions()
{
    const auto [from, typed] = commandBefore();
    const QList<SourceCompletions::Row> rows =
        typed.size() >= 2 && !textCursor().hasSelection() ? complete_(typed) : QList<SourceCompletions::Row>();
    if (rows.isEmpty()) return closeCompletions();
    if (!completions_) {
        completions_ = new SourceCompletions(window());
        connect(completions_, &SourceCompletions::picked, this, &SourceEdit::accept);
    }
    completions_->setRows(rows, typed, letter_);
    // under the command's start, above it when there is no room below
    QTextCursor start(document());
    start.setPosition(from);
    const QRect at = cursorRect(start).translated(viewport()->mapTo(window(), QPoint()));
    const QSize size = completions_->size();
    const int height = window()->height();
    int y = at.bottom() + CompletionGap;
    if (y + size.height() > height && at.top() - CompletionGap - size.height() >= 0) y = at.top() - CompletionGap - size.height();
    completions_->move(qBound(0, at.left(), qMax(0, window()->width() - size.width())), y);
    completions_->raise();
    completions_->show();
}

void SourceEdit::closeCompletions()
{
    if (!completions_ || !completions_->isVisible()) return;
    completions_->hide();
    emit completionsClosed();
}

void SourceEdit::accept(int index)
{
    const QString text = completions_->rows()[index].text;
    const auto [from, typed] = commandBefore();
    int end = textCursor().position();
    // the brace closing \begin{ typed before the name goes with it, unless it closes an outer group
    if (typed.startsWith(QStringLiteral("\\begin{")) && document()->characterAt(end) == QLatin1Char('}')) {
        const QString line = beforeComment(textCursor().block().text());
        int depth = 0;
        for (int i = 0; i < line.size(); ++i)
            if (!escaped(line, i)) depth += line[i] == QLatin1Char('{') ? 1 : line[i] == QLatin1Char('}') ? -1 : 0;
        if (depth == 0) ++end;
    }
    // the text without its field marks, and where the fields are
    QString plain;
    QList<std::pair<int, int>> spans;
    for (const QChar c : text) {
        if (c == QChar(0x1)) spans.append({int(plain.size()), int(plain.size())});
        else if (c == QChar(0x2)) spans.last().second = int(plain.size());
        else plain.append(c);
    }
    QSignalBlocker quiet(completions_);
    completions_->hide();
    endFields();
    QTextCursor edit(document());
    edit.setPosition(from);
    edit.setPosition(end, QTextCursor::KeepAnchor);
    setting_ = true;
    edit.insertText(plain);
    setting_ = false;
    for (const auto &[start, stop] : spans) {
        QTextCursor field(document());
        field.setPosition(from + start);
        field.setPosition(from + stop, QTextCursor::KeepAnchor);
        fields_.append(field);
    }
    QTextCursor after(document());
    after.setPosition(from + int(plain.size()));
    fields_.append(after);
    field_ = 0;
    setTextCursor(fields_.first());
    if (fields_.size() == 1) endFields();
    emit edited();
}

bool SourceEdit::nextField()
{
    if (field_ < 0) return false;
    ++field_;
    setTextCursor(fields_[field_]);
    // the last stop is the end of what was put in
    if (field_ == fields_.size() - 1) endFields();
    return true;
}

void SourceEdit::endFields()
{
    fields_.clear();
    field_ = -1;
}

void SourceEdit::newLine()
{
    QTextCursor c = textCursor();
    const QString line = c.block().text();
    const QString prefix = line.left(c.positionInBlock());
    const QString suffix = line.mid(c.positionInBlock());
    static const QRegularExpression begin(QStringLiteral("\\\\begin\\{([^{}\\r\\n]+)\\}[ \\t]*$"));
    const QRegularExpressionMatch m = begin.match(prefix);
    const QString name = m.hasMatch() ? m.captured(1).trimmed() : QString();
    if (!c.hasSelection() && suffix.trimmed().isEmpty() && beforeComment(prefix) == prefix && !name.isEmpty() &&
        !escaped(prefix, int(m.capturedStart()))) {
        // whether the environment's \end already follows (environments of its name counted, comments skipped)
        const QString after = toPlainText().mid(c.position());
        static const QRegularExpression token(QStringLiteral("\\\\(begin|end)\\{([^{}\\r\\n]+)\\}"));
        int depth = 1;
        for (auto it = token.globalMatch(after); it.hasNext() && depth > 0;) {
            const QRegularExpressionMatch t = it.next();
            const int at = int(t.capturedStart());
            const int lineStart = int(after.lastIndexOf(QLatin1Char('\n'), at - 1)) + 1;
            const QString lead = after.mid(lineStart, at - lineStart);
            if (escaped(after, at) || beforeComment(lead) != lead || t.captured(2).trimmed() != name) continue;
            depth += t.captured(1) == QStringLiteral("begin") ? 1 : -1;
        }
        if (depth > 0) {
            const QString indent = line.left(leadingSpaces(line));
            const QString inner = indent + Indent;
            const int at = c.position();
            c.movePosition(QTextCursor::EndOfBlock, QTextCursor::KeepAnchor);
            c.insertText(QLatin1Char('\n') + inner + QLatin1Char('\n') + indent + QStringLiteral("\\end{") + name + QLatin1Char('}'));
            c.setPosition(at + 1 + int(inner.size()));
            setTextCursor(c);
            return;
        }
    }
    // a new line indented by the structure above it
    c.beginEditBlock();
    c.insertText(QStringLiteral("\n"));
    const QByteArray before = toPlainText().left(c.position()).toUtf8();
    const QByteArray rest = c.block().text().trimmed().toUtf8();
    c.insertText(Indent.repeated(qsizetype(tt_source_line_level(before.constData(), rest.constData()))));
    c.endEditBlock();
    setTextCursor(c);
}

void SourceEdit::reindent(QTextCursor line)
{
    const QTextBlock block = line.block();
    const QByteArray before = toPlainText().left(block.position()).toUtf8();
    const QByteArray text = block.text().toUtf8();
    const QString want = Indent.repeated(qsizetype(tt_source_line_level(before.constData(), text.constData())));
    const int have = leadingSpaces(block.text());
    if (block.text().left(have) == want) return;
    QTextCursor c(block);
    c.joinPreviousEditBlock();
    c.setPosition(block.position() + have, QTextCursor::KeepAnchor);
    c.insertText(want);
    c.endEditBlock();
}

void SourceEdit::indentLines(bool more)
{
    QTextCursor c = textCursor();
    QTextBlock block = document()->findBlock(c.selectionStart());
    const QTextBlock last = document()->findBlock(c.selectionEnd());
    c.beginEditBlock();
    while (block.isValid()) {
        QTextCursor at(block);
        if (more) at.insertText(Indent);
        else {
            at.setPosition(block.position() + qMin(int(Indent.size()), leadingSpaces(block.text())), QTextCursor::KeepAnchor);
            at.removeSelectedText();
        }
        if (block == last) break;
        block = block.next();
    }
    c.endEditBlock();
}

void SourceEdit::keyPressEvent(QKeyEvent *event)
{
    const int key = event->key();
    const bool plain = !(event->modifiers() & (Qt::ControlModifier | Qt::AltModifier | Qt::MetaModifier));
    if (completions_ && completions_->isVisible()) {
        switch (key) {
        case Qt::Key_Up: return completions_->setCurrent(completions_->current() - 1);
        case Qt::Key_Down: return completions_->setCurrent(completions_->current() + 1);
        case Qt::Key_PageUp: return completions_->setCurrent(qMax(0, completions_->current() - 8));
        case Qt::Key_PageDown:
            return completions_->setCurrent(qMin(int(completions_->rows().size()) - 1, completions_->current() + 8));
        case Qt::Key_Return:
        case Qt::Key_Enter:
        case Qt::Key_Tab: return accept(completions_->current());
        case Qt::Key_Escape: return closeCompletions();
        default: break;
        }
        // a number picks that row of the page; a number with no row there is swallowed
        if (plain && key >= Qt::Key_1 && key <= Qt::Key_9) {
            const int index = completions_->numbered(key - Qt::Key_0);
            if (index >= 0) accept(index);
            return;
        }
    }
    if (key == Qt::Key_Tab && plain) {
        if (!nextField()) indentLines(true);
        return;
    }
    if (key == Qt::Key_Backtab) return indentLines(false);
    if (key == Qt::Key_Escape && field_ >= 0) return endFields();
    if ((key == Qt::Key_Return || key == Qt::Key_Enter) && plain) return newLine();
    QTextEdit::keyPressEvent(event);
    // a line closing what is open is indented again as it is typed
    static const QRegularExpression closing(QStringLiteral("^\\s*(?:\\\\end\\{[^}]*\\}|\\\\\\]|\\$\\$|\\})"));
    if (!event->text().isEmpty() && closing.match(textCursor().block().text().left(textCursor().positionInBlock())).hasMatch())
        reindent(textCursor());
}

void SourceEdit::focusInEvent(QFocusEvent *event)
{
    QTextEdit::focusInEvent(event);
    emit focusChanged(true);
}

void SourceEdit::focusOutEvent(QFocusEvent *event)
{
    QTextEdit::focusOutEvent(event);
    // a menu opening over the box keeps it
    if (event->reason() == Qt::PopupFocusReason) return;
    if (completions_) completions_->hide();
    emit focusChanged(false);
}

void SourceEdit::resizeEvent(QResizeEvent *event)
{
    QTextEdit::resizeEvent(event);
    const QRect r = contentsRect();
    gutter_->setGeometry(r.left(), r.top(), GutterWidth + 1, r.height());
}

int SourceEdit::topOf(const QTextBlock &block) const
{
    return qRound(document()->documentLayout()->blockBoundingRect(block).top()) - verticalScrollBar()->value() + shift_;
}

void SourceEdit::matchBrackets()
{
    bracket_ = partner_ = -1;
    const QString text = toPlainText();
    const int at = textCursor().position();
    static const QString opening = QStringLiteral("([{");
    static const QString closing = QStringLiteral(")]}");
    const auto isBracket = [&](int i) {
        return i >= 0 && i < text.size() && (opening.contains(text[i]) || closing.contains(text[i])) && !escaped(text, i);
    };
    // the bracket before the caret, else the one after it
    const int i = isBracket(at - 1) ? at - 1 : isBracket(at) ? at : -1;
    QList<QTextEdit::ExtraSelection> marks;
    if (i >= 0) {
        bracket_ = i;
        const bool forward = opening.contains(text[i]);
        const QChar self = text[i];
        const QChar other = forward ? closing[opening.indexOf(self)] : opening[closing.indexOf(self)];
        int depth = 0;
        for (int j = i; j >= 0 && j < text.size() && qAbs(j - i) < 10000; j += forward ? 1 : -1) {
            if (escaped(text, j)) continue;
            if (text[j] == self) ++depth;
            else if (text[j] == other && --depth == 0) {
                partner_ = j;
                break;
            }
        }
        const auto mark = [&](int position, const QTextCharFormat &format) {
            QTextEdit::ExtraSelection s;
            s.cursor = QTextCursor(document());
            s.cursor.setPosition(position);
            s.cursor.setPosition(position + 1, QTextCursor::KeepAnchor);
            s.format = format;
            marks.append(s);
        };
        if (partner_ >= 0) {
            QTextCharFormat bold;
            bold.setFontWeight(QFont::Bold);
            bold.setForeground(roles().text);
            mark(bracket_, bold);
            mark(partner_, bold);
        } else {
            QTextCharFormat wavy;
            wavy.setUnderlineStyle(QTextCharFormat::WaveUnderline);
            wavy.setUnderlineColor(roles().textMuted);
            mark(bracket_, wavy);
        }
    }
    setExtraSelections(marks);
    viewport()->update();
}

void SourceEdit::paintEvent(QPaintEvent *event)
{
    QTextEdit::paintEvent(event);
    const Roles &r = roles();
    QPainter painter(viewport());
    const int width = viewport()->width();
    const qreal space = QFontMetricsF(font()).horizontalAdvance(QLatin1Char(' '));
    for (QTextBlock block = document()->begin(); block.isValid(); block = block.next()) {
        const int top = topOf(block);
        const int height = qRound(document()->documentLayout()->blockBoundingRect(block).height());
        if (top > event->rect().bottom()) break;
        if (top + height < event->rect().top()) continue;
        // a hairline under every line, a guide at every step of its indentation
        painter.fillRect(QRect(0, top + height - 1, width, 1), r.line);
        for (int step = 1; step <= leadingSpaces(block.text()) / 2; ++step)
            painter.fillRect(QRectF(TextLeft + step * 2 * space - 1, top, 1, LineHeight - 1), r.line);
    }
    // the bracket pair at the caret in a hairline frame
    if (partner_ >= 0) {
        painter.setPen(QPen(r.mark, 1));
        QFont bold = font();
        bold.setBold(true);
        const QFontMetricsF metrics(bold);
        for (const int at : {bracket_, partner_}) {
            QTextCursor c(document());
            c.setPosition(at);
            const QRect caret = cursorRect(c);
            painter.drawRect(QRectF(caret.left() + 0.5, caret.top() + 0.5, metrics.horizontalAdvance(document()->characterAt(at)) - 1,
                                    caret.height() - 1));
        }
    }
}

void SourceEdit::paintGutter(QPaintEvent *event)
{
    const Roles &r = roles();
    QPainter painter(gutter_);
    painter.fillRect(event->rect(), r.surface);
    painter.fillRect(QRect(GutterWidth, 0, 1, gutter_->height()), r.line);
    const int current = textCursor().blockNumber();
    for (QTextBlock block = document()->begin(); block.isValid(); block = block.next()) {
        const int top = topOf(block);
        const int height = qRound(document()->documentLayout()->blockBoundingRect(block).height());
        if (top > event->rect().bottom()) break;
        if (top + height < event->rect().top()) continue;
        painter.fillRect(QRect(0, top + height - 1, GutterWidth, 1), r.line);
        const bool here = block.blockNumber() == current;
        painter.setPen(here ? r.text : r.codeFaint);
        painter.setFont(codeFont(here ? QFont::DemiBold : QFont::Normal, NumberSize));
        painter.drawText(QRect(0, top, GutterWidth - NumberPadding, LineHeight), Qt::AlignRight | Qt::AlignVCenter,
                         QString::number(block.blockNumber() + 1));
    }
}

QMimeData *SourceEdit::createMimeDataFromSelection() const
{
    const QByteArray selected = textCursor().selection().toPlainText().toUtf8();
    char *portable = tt_source_portable(selected.constData());
    auto *mime = new QMimeData;
    mime->setText(QString::fromUtf8(portable));
    tt_string_free(portable);
    return mime;
}

} // namespace source
