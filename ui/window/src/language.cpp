#include "language.h"

#include <QApplication>
#include <QLibraryInfo>
#include <QLocale>
#include <QTranslator>

namespace language {

namespace {
Shown installed = Shown::English;
} // namespace

Shown shown()
{
    return installed;
}

void install(QApplication &app, Shown shown)
{
    installed = shown;
    if (shown == Shown::English) return;
    // ours, and Qt's own texts (context menus of text boxes, standard buttons): Qt's catalogue qt_zh_CN, which
    // windeployqt makes of the modules' translations
    const auto load = [&](bool loaded, QTranslator *translator, const char *what) {
        if (!loaded) qFatal("the %s Chinese translation is missing", what);
        app.installTranslator(translator);
    };
    auto *ours = new QTranslator(&app);
    load(ours->load(QStringLiteral(":/i18n/window_zh_CN.qm")), ours, "window");
    auto *qt = new QTranslator(&app);
    load(qt->load(QLocale(QLocale::Chinese, QLocale::China), QStringLiteral("qt"), QStringLiteral("_"),
                  QLibraryInfo::path(QLibraryInfo::TranslationsPath)),
         qt, "Qt");
}

bool systemIsChinese()
{
    return QLocale::system().uiLanguages().value(0).startsWith(QStringLiteral("zh"), Qt::CaseInsensitive);
}

} // namespace language
