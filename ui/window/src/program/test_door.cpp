#include "test_door.h"

#include "../controls/button.h"
#include "../editor/editor_window.h"
#include "../editor/symbol_panel.h"
#include "../formula/formula_rows.h"
#include "../source/source_dock.h"
#include "../source/source_edit.h"
#include "../texts.h"

#include <QApplication>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QKeyEvent>
#include <QTimer>

namespace program {

namespace {

// how long the window gets to settle after an action (the candidates and completions show on the next turns)
constexpr int SettleMs = 150;

const QHash<QString, Qt::Key> &namedKeys()
{
    static const QHash<QString, Qt::Key> keys = {
        {QStringLiteral("End"), Qt::Key_End},         {QStringLiteral("Home"), Qt::Key_Home},
        {QStringLiteral("Enter"), Qt::Key_Return},    {QStringLiteral("Tab"), Qt::Key_Tab},
        {QStringLiteral("Up"), Qt::Key_Up},           {QStringLiteral("Down"), Qt::Key_Down},
        {QStringLiteral("Left"), Qt::Key_Left},       {QStringLiteral("Right"), Qt::Key_Right},
        {QStringLiteral("Backspace"), Qt::Key_Backspace}, {QStringLiteral("Delete"), Qt::Key_Delete},
        {QStringLiteral("Escape"), Qt::Key_Escape},
    };
    return keys;
}

// One key press and release sent to the part of the panel with the focus (the formula before the panel had any), as
// the system sends a real key.
void sendKey(editor::EditorWindow &window, int key, Qt::KeyboardModifiers modifiers, const QString &text)
{
    QWidget *target = window.focusWidget() ? window.focusWidget() : window.rows();
    QKeyEvent press(QEvent::KeyPress, key, modifiers, text);
    QKeyEvent release(QEvent::KeyRelease, key, modifiers, text);
    QApplication::sendEvent(target, &press);
    QApplication::sendEvent(target, &release);
}

// Characters, and named keys in braces ({End}, {Ctrl+A}).
void typeKeys(editor::EditorWindow &window, const QString &keys)
{
    for (int i = 0; i < keys.size(); ++i) {
        const qsizetype close = keys[i] == QLatin1Char('{') ? keys.indexOf(QLatin1Char('}'), i + 1) : -1;
        if (close > i + 1) {
            QStringList parts = keys.mid(i + 1, close - i - 1).split(QLatin1Char('+'));
            const QString name = parts.takeLast();
            Qt::KeyboardModifiers modifiers;
            for (const QString &part : parts) {
                if (part == QStringLiteral("Ctrl")) modifiers |= Qt::ControlModifier;
                if (part == QStringLiteral("Shift")) modifiers |= Qt::ShiftModifier;
                if (part == QStringLiteral("Alt")) modifiers |= Qt::AltModifier;
            }
            const int key = namedKeys().value(name, name.size() == 1 ? Qt::Key(name[0].toUpper().unicode()) : Qt::Key_unknown);
            const QString text = modifiers & (Qt::ControlModifier | Qt::AltModifier) ? QString() :
                                 key == Qt::Key_Return                                   ? QStringLiteral("\r")
                                                                                         : QString();
            sendKey(window, key, modifiers, text);
            i = int(close);
            continue;
        }
        const QChar c = keys[i];
        const int key = c.isLetter() ? c.toUpper().unicode() : c.unicode();
        sendKey(window, key, c.isUpper() ? Qt::ShiftModifier : Qt::NoModifier, QString(c));
    }
}

// A button of the panel by what it does.
QAbstractButton *button(editor::EditorWindow &window, const QString &name)
{
    QStringList names;
    if (name == QStringLiteral("insert")) names = {Texts::insert(), Texts::update()};
    else if (name == QStringLiteral("inline")) names = {Texts::inlineMark()};
    else if (name == QStringLiteral("display")) names = {Texts::displayMark()};
    else if (name == QStringLiteral("numbered")) names = {Texts::numbering()};
    else if (name == QStringLiteral("close")) names = {Texts::closePanel()};
    else if (name == QStringLiteral("source")) names = {Texts::showLatexSource(), Texts::hideLatexSource()};
    for (auto *b : window.findChildren<QAbstractButton *>())
        if (b->isVisible() && (names.contains(b->text()) || names.contains(b->accessibleName()))) return b;
    return nullptr;
}

QByteArray stateOf(editor::EditorWindow &window)
{
    QJsonObject state;
    state[QStringLiteral("visible")] = window.isVisible();
    state[QStringLiteral("focused")] = window.isActiveWindow();
    static const QStringList marks = {QStringLiteral("inline"), QStringLiteral("display"), QStringLiteral("numbered")};
    state[QStringLiteral("mark")] = window.editing() ? QJsonValue() : QJsonValue(marks[int(window.mark())]);
    state[QStringLiteral("writing")] = window.writing();
    state[QStringLiteral("latex")] = window.rows()->latex();
    const QString message = window.message();
    state[QStringLiteral("message")] = message.isEmpty() ? QJsonValue() : QJsonValue(message);
    const source::SourceEdit *edit = window.sourceDock()->edit();
    state[QStringLiteral("source")] = window.sourceOpen() ? QJsonValue(edit->toPlainText()) : QJsonValue();
    QJsonArray completions;
    if (edit->completions() && edit->completions()->isVisible())
        for (const auto &row : edit->completions()->rows()) completions.append(row.label);
    state[QStringLiteral("completions")] = completions;
    const auto *panel = window.findChild<editor::SymbolPanel *>();
    state[QStringLiteral("tabs")] = panel ? panel->tabCount() : 0;
    state[QStringLiteral("templates")] = panel ? panel->grid()->count() : 0;
    return QJsonDocument(state).toJson(QJsonDocument::Compact);
}

} // namespace

void testDoor(editor::EditorWindow &window, const QByteArray &action, std::function<void(const QByteArray &)> answer)
{
    const QJsonObject a = QJsonDocument::fromJson(action).object();
    const QString kind = a.value(QStringLiteral("action")).toString();
    if (kind == QStringLiteral("keys")) typeKeys(window, a.value(QStringLiteral("keys")).toString());
    else if (kind == QStringLiteral("set")) window.rows()->setLatex(a.value(QStringLiteral("latex")).toString());
    else if (kind == QStringLiteral("paste")) window.rows()->pasteText(a.value(QStringLiteral("text")).toString());
    else if (kind == QStringLiteral("press")) {
        const QString name = a.value(QStringLiteral("button")).toString();
        if (name == QStringLiteral("leave")) window.leave();
        else if (QAbstractButton *b = button(window, name)) b->click();
    } else if (kind == QStringLiteral("focus")) {
        if (a.value(QStringLiteral("part")).toString() == QStringLiteral("source")) window.sourceDock()->edit()->setFocus();
        else window.rows()->setFocus();
    } else if (kind == QStringLiteral("picture")) window.grab().save(a.value(QStringLiteral("path")).toString());
    QTimer::singleShot(SettleMs, &window, [&window, answer = std::move(answer)] { answer(stateOf(window)); });
}

} // namespace program
