// The panel's shortcut as Windows registers it (RegisterHotKey): a key sequence of one key with at least one
// modifier, in Windows' modifier flags and virtual key. Also used by the settings to tell whether a key is free.
#pragma once

#include <QKeySequence>
#include <optional>

namespace program {

struct NativeKey {
    unsigned modifiers;
    unsigned key;
};

// None for a sequence Windows cannot register as a hotkey (no modifier, more than one key, a key without a code).
std::optional<NativeKey> nativeKey(const QKeySequence &sequence);

// Whether no other program holds `sequence` system-wide right now (Windows: registered and released again).
bool keyIsFree(const QKeySequence &sequence);

} // namespace program
