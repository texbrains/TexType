// The language of the windows: Chinese or English, chosen by the app from the language setting (core/settings).
#pragma once

class QApplication;

namespace language {

enum class Shown {
    Chinese,
    English,
};

// Loads the translations for `shown` into `app`: ours and Qt's own (the standard texts of its widgets). English is
// the source language and loads nothing.
void install(QApplication &app, Shown shown);

// Whether the system shows Chinese (for a setting that follows the system).
bool systemIsChinese();

// The language installed (English until install()): for data that carries both names (the catalogue's).
Shown shown();

} // namespace language
