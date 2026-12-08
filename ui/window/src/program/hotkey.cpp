#include "hotkey.h"

#ifdef Q_OS_WIN
#include <windows.h>
#endif

namespace program {

std::optional<NativeKey> nativeKey(const QKeySequence &sequence)
{
#ifdef Q_OS_WIN
    if (sequence.count() != 1) return std::nullopt;
    const QKeyCombination combination = sequence[0];
    const Qt::KeyboardModifiers held = combination.keyboardModifiers();
    unsigned modifiers = MOD_NOREPEAT;
    if (held & Qt::ControlModifier) modifiers |= MOD_CONTROL;
    if (held & Qt::AltModifier) modifiers |= MOD_ALT;
    if (held & Qt::ShiftModifier) modifiers |= MOD_SHIFT;
    if (held & Qt::MetaModifier) modifiers |= MOD_WIN;
    if (modifiers == MOD_NOREPEAT) return std::nullopt;
    const int key = combination.key();
    if ((key >= Qt::Key_A && key <= Qt::Key_Z) || (key >= Qt::Key_0 && key <= Qt::Key_9)) return NativeKey{modifiers, unsigned(key)};
    if (key >= Qt::Key_F1 && key <= Qt::Key_F24) return NativeKey{modifiers, unsigned(VK_F1 + (key - Qt::Key_F1))};
    switch (key) {
    case Qt::Key_Space: return NativeKey{modifiers, VK_SPACE};
    case Qt::Key_Return:
    case Qt::Key_Enter: return NativeKey{modifiers, VK_RETURN};
    case Qt::Key_QuoteLeft: return NativeKey{modifiers, VK_OEM_3};
    case Qt::Key_Slash: return NativeKey{modifiers, VK_OEM_2};
    case Qt::Key_Semicolon: return NativeKey{modifiers, VK_OEM_1};
    case Qt::Key_Apostrophe: return NativeKey{modifiers, VK_OEM_7};
    default: return std::nullopt;
    }
#else
    Q_UNUSED(sequence)
    return std::nullopt;
#endif
}

bool keyIsFree(const QKeySequence &sequence)
{
#ifdef Q_OS_WIN
    const std::optional<NativeKey> native = nativeKey(sequence);
    if (!native) return false;
    // an id of this check's own, released at once
    constexpr int Probe = 0x5A5A;
    if (!RegisterHotKey(nullptr, Probe, native->modifiers, native->key)) return false;
    UnregisterHotKey(nullptr, Probe);
    return true;
#else
    Q_UNUSED(sequence)
    return false;
#endif
}

} // namespace program
