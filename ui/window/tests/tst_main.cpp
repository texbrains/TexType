// The main window's own parts: its recognition and settings modules, an image pasted without the recognition models
// asking for the settings' recognition section, recognised rows going in at the caret; the settings shown in the main
// window's formula place (no window of their own), writing each choice at once (read again first), the input switches
// and their defaults, and the add-ins section repairing one host. Runs without a screen and without models
// (LOCALAPPDATA is a test folder).

#include "../src/controls/button.h"
#include "../src/editor/editor_window.h"
#include "../src/formula/formula_rows.h"
#include "../src/language.h"
#include "../src/layout/module_layout.h"
#include "../src/recognition/recognition_module.h"
#include "../src/recognition/recognizer.h"
#include "../src/settings/addins_page.h"
#include "../src/settings/settings_view.h"
#include "../src/texts.h"
#include "../src/theme/roles.h"

#include <QApplication>
#include <QDir>
#include <QImage>
#include <QLabel>
#include <QSet>
#include <QSignalSpy>
#include <QTest>

using namespace editor;

namespace {

// The settings file kept in memory, counting the writes.
struct FakeFile {
    QJsonObject settings;
    int writes = 0;
    settings::Store store()
    {
        return {[this](QString *) { return settings; },
                [this](const QJsonObject &s) {
                    settings = s;
                    ++writes;
                    return QString();
                }};
    }
};

// A button of `within` by its text.
controls::Button *buttonNamed(QWidget &within, const QString &text)
{
    for (auto *button : within.findChildren<controls::Button *>())
        if (button->text() == text && button->isVisible()) return button;
    return nullptr;
}

// With WINDOW_TEST_PICTURES set to a folder, the pictures the tests look at are saved there.
void picture(QWidget &w, const char *name)
{
    const QString dir = qEnvironmentVariable("WINDOW_TEST_PICTURES");
    if (!dir.isEmpty()) w.grab().save(QDir(dir).filePath(QStringLiteral("%1.png").arg(QLatin1StringView(name))));
}

// The choice `text` in the row named `row`.
controls::Button *choice(QWidget &within, const QString &row, const QString &text)
{
    for (auto *widget : within.findChildren<QWidget *>())
        if (widget->accessibleName() == row && widget->isVisible())
            for (auto *button : widget->findChildren<controls::Button *>())
                if (button->text() == text) return button;
    return nullptr;
}

} // namespace

class Main : public QObject {
    Q_OBJECT

private slots:
    void initTestCase()
    {
        if (qEnvironmentVariable("WINDOW_TEST_LANGUAGE") == QStringLiteral("zh"))
            language::install(*qApp, language::Shown::Chinese);
    }

    void recognitionAndSettingsAreModulesOfTheMainWindow()
    {
        recognition::Recognizer recognizer;
        EditorWindow window({}, EditorWindow::Purpose::Copy, &recognizer);
        window.open(QString());
        window.show();
        QVERIFY(QTest::qWaitForWindowExposed(&window));
        const QStringList start = window.modules()->windowLayout().bottom.start;
        QVERIFY(start.contains(QStringLiteral("recognize")));
        QVERIFY(start.contains(QStringLiteral("settings")));
    }

    void thePanelRecognisesToo()
    {
        recognition::Recognizer recognizer;
        EditorWindow panel({}, EditorWindow::Purpose::Panel, &recognizer);
        panel.showNew(EditorWindow::Mark::Inline);
        panel.show();
        QVERIFY(QTest::qWaitForWindowExposed(&panel));
        const QStringList start = panel.modules()->windowLayout().bottom.start;
        QVERIFY(start.contains(QStringLiteral("recognize")));
        QVERIFY(!start.contains(QStringLiteral("settings")));
        // without the models a pasted image asks for the settings' recognition section, as in the main window
        QSignalSpy wanted(&panel, &EditorWindow::settingsWanted);
        QImage image(40, 20, QImage::Format_RGB32);
        image.fill(theme::roles().surface);
        emit panel.rows()->imagePasted(image);
        QCOMPARE(wanted.count(), 1);
        QCOMPARE(panel.message(), Texts::modelsMissing());
    }

    void recognisedRowsGoOnlyToTheWindowThatAsked()
    {
        recognition::Recognizer recognizer;
        EditorWindow main({}, EditorWindow::Purpose::Copy, &recognizer);
        EditorWindow panel({}, EditorWindow::Purpose::Panel, &recognizer);
        main.open(QString());
        panel.showNew(EditorWindow::Mark::Inline);
        // an answer neither asked for (the program's recognizer is shared)
        emit recognizer.recognized({QStringLiteral("x^2")});
        QCOMPARE(main.rows()->latex(), QString());
        QCOMPARE(panel.rows()->latex(), QString());
    }

    void aPastedImageWithoutModelsAsksForTheModels()
    {
        recognition::Recognizer recognizer;
        QVERIFY(!recognizer.models().ready);
        EditorWindow window({}, EditorWindow::Purpose::Copy, &recognizer);
        window.open(QString());
        window.show();
        QSignalSpy wanted(&window, &EditorWindow::settingsWanted);
        QImage image(40, 20, QImage::Format_RGB32);
        image.fill(theme::roles().surface);
        emit window.rows()->imagePasted(image);
        QCOMPARE(wanted.count(), 1);
        QCOMPARE(wanted.first().first().toBool(), true);
        QCOMPARE(window.message(), Texts::modelsMissing());
        QVERIFY(!recognizer.recognizing());
    }

    void recognisedRowsGoInAtTheCaret()
    {
        EditorWindow window({});
        window.open(QStringLiteral("a"));
        window.rows()->insertRows({QStringLiteral("x^2")});
        QCOMPARE(window.rows()->latex(), QStringLiteral("ax^2"));
        window.open(QString());
        window.rows()->insertRows({QStringLiteral("a=b"), QStringLiteral("\\text{so }c")});
        QCOMPARE(window.rows()->latex(), QStringLiteral("\\begin{aligned}&a=b\\\\&\\text{so }c\\end{aligned}"));
    }

    void aRowWiderThanTheWindowScrollsSideways()
    {
        EditorWindow window({});
        window.resize(700, 400);
        window.open(QString());
        window.show();
        QVERIFY(QTest::qWaitForWindowExposed(&window));
        const int narrow = window.rows()->minimumWidth();
        QVERIFY(narrow < window.rows()->width());
        // a display with its number is as wide as TeX's display line
        window.rows()->insertRows({QStringLiteral("x=1\\tag{1}"), QStringLiteral("\\text{with boundary conditions u(0,t) = u(L,t) = 0 and more}")});
        QApplication::processEvents();
        QVERIFY(window.rows()->minimumWidth() > 700);
        QCOMPARE(window.rows()->width(), window.rows()->minimumWidth());
    }

    void eachChoiceIsWrittenAtOnce()
    {
        FakeFile file;
        file.settings = {{QStringLiteral("insertFormat"), QStringLiteral("wordEquation")}};
        recognition::Recognizer recognizer;
        settings::SettingsView window(file.store(), {}, &recognizer);
        window.show();
        QVERIFY(QTest::qWaitForWindowExposed(&window));
        window.openAt(settings::Section::Formulas);
        // what another writer put in the file after the window opened stays
        file.settings.insert(QStringLiteral("numberPattern"), QStringLiteral("(#C1.#S1-#E1)"));
        controls::Button *mathType = choice(window, Texts::insertAs(), Texts::mathType());
        QVERIFY(mathType);
        mathType->click();
        QCOMPARE(file.writes, 1);
        QCOMPARE(file.settings.value(QStringLiteral("insertFormat")).toString(), QStringLiteral("mathType"));
        QCOMPARE(file.settings.value(QStringLiteral("numberPattern")).toString(), QStringLiteral("(#C1.#S1-#E1)"));
        choice(window, Texts::chineseFont(), Texts::kaiti())->click();
        QCOMPARE(file.settings.value(QStringLiteral("style")).toObject().value(QStringLiteral("cjkFont")).toString(), QStringLiteral("kaiti"));

        window.openAt(settings::Section::Recognition);
        choice(window, Texts::recognizedNumbers(), Texts::leaveOut())->click();
        QCOMPARE(file.settings.value(QStringLiteral("ocr")).toObject().value(QStringLiteral("keepEquationNumbers")).toBool(true), false);
        // no models: none to remove, a download offered
        QVERIFY(!buttonNamed(window, Texts::remove())->isEnabled());
        QVERIFY(buttonNamed(window, Texts::download())->isEnabled());

        window.openAt(settings::Section::General);
        choice(window, Texts::language(), Texts::englishName())->click();
        QCOMPARE(file.settings.value(QStringLiteral("language")).toString(), QStringLiteral("en"));
        QCOMPARE(window.message(), Texts::languageAfterRestart());
    }

    void aNumberFormatOfTheUsersOwnIsAmongTheChoices()
    {
        FakeFile file;
        file.settings = {{QStringLiteral("numberPattern"), QStringLiteral("【附#CA-#E1】")}};
        recognition::Recognizer recognizer;
        settings::SettingsView window(file.store(), {}, &recognizer);
        window.show();
        QVERIFY(QTest::qWaitForWindowExposed(&window));
        window.openAt(settings::Section::Formulas);
        QVERIFY(choice(window, Texts::numberFormat(), QStringLiteral("【附A-1】")));
        choice(window, Texts::numberFormat(), QStringLiteral("(1.1.1)"))->click();
        QCOMPARE(file.settings.value(QStringLiteral("numberPattern")).toString(), QStringLiteral("(#C1.#S1.#E1)"));
    }

    void theSettingsShowInTheMainWindowsFormulaPlace()
    {
        FakeFile file;
        recognition::Recognizer recognizer;
        EditorWindow window({}, EditorWindow::Purpose::Copy, &recognizer);
        auto *view = new settings::SettingsView(file.store(), {}, &recognizer);
        window.setSettingsView(view);
        window.open(QString());
        window.show();
        QVERIFY(QTest::qWaitForWindowExposed(&window));
        QVERIFY(!view->isVisible());
        window.showSettings(true);
        QVERIFY(window.settingsShown());
        QVERIFY(view->isVisible());
        QVERIFY(!window.rows()->isVisible());
        // no window of their own: the main window is the only one shown
        int shown = 0;
        for (QWidget *top : QApplication::topLevelWidgets()) shown += top->isVisible() ? 1 : 0;
        QCOMPARE(shown, 1);
        view->openAt(settings::Section::Input);
        picture(window, "settings-in-main-window");
        // Back asks for the formula again
        QSignalSpy back(view, &settings::SettingsView::backWanted);
        buttonNamed(*view, Texts::back())->click();
        QCOMPARE(back.count(), 1);
        window.showSettings(false);
        QVERIFY(!window.settingsShown());
        QVERIFY(window.rows()->isVisible());
    }

    void theInputSwitchesAreWrittenAtOnceAndAnnounced()
    {
        // the defaults (decided 2026-12-08): scripts are not left by themselves, conversions on
        const formula::InputSwitches defaults = settings::inputSwitches({});
        QVERIFY(defaults == formula::InputSwitches{});
        QVERIFY(defaults.escapes && defaults.upright && defaults.exitAccent && defaults.exitFontCommand);
        QVERIFY(!defaults.exitSuperscript && !defaults.exitSubscript);
        FakeFile file;
        recognition::Recognizer recognizer;
        settings::SettingsView window(file.store(), {}, &recognizer);
        window.show();
        QVERIFY(QTest::qWaitForWindowExposed(&window));
        window.openAt(settings::Section::Input);
        QSignalSpy changed(&window, &settings::SettingsView::changed);
        controls::Button *superscript = choice(window, Texts::leaveOnceTyped(), Texts::superscript());
        QVERIFY(superscript && !superscript->isChecked());
        superscript->click();
        QCOMPARE(file.writes, 1);
        QCOMPARE(changed.count(), 1);
        QVERIFY(settings::inputSwitches(file.settings).exitSuperscript);
        choice(window, Texts::convertAsTyped(), Texts::escapes())->click();
        const formula::InputSwitches now = settings::inputSwitches(file.settings);
        QVERIFY(!now.escapes && now.exitSuperscript && !now.exitSubscript && now.upright);
        // the page opens again with what the file holds
        window.reload();
        window.openAt(settings::Section::Input);
        QVERIFY(choice(window, Texts::leaveOnceTyped(), Texts::superscript())->isChecked());
        QVERIFY(!choice(window, Texts::convertAsTyped(), Texts::escapes())->isChecked());
    }

    void theAddinsSectionShowsTheStateAndRepairsOneHost()
    {
        FakeFile file;
        recognition::Recognizer recognizer;
        // every host registered for both bitnesses, but WPS Writer's 32-bit class is gone
        QSet<QString> broken{QStringLiteral("WpsWriter")};
        QStringList repaired;
        settings::Addins addins{[&] {
                                    QJsonArray all;
                                    for (const QString &host : settings::AddinsPage::hosts())
                                        for (int bits : {64, 32})
                                            all.append(QJsonObject{{QStringLiteral("host"), host},
                                                                   {QStringLiteral("bits"), bits},
                                                                   {QStringLiteral("registered"), !(broken.contains(host) && bits == 32)},
                                                                   {QStringLiteral("loads"), true}});
                                    return all;
                                },
                                [&](const QString &host) {
                                    repaired.append(host);
                                    broken.remove(host);
                                    return QString();
                                }};
        settings::SettingsView window(file.store(), addins, &recognizer);
        window.show();
        window.openAt(settings::Section::Addins);
        auto stateOf = [&](const QString &host) {
            for (auto *label : window.findChildren<QLabel *>())
                if (label->accessibleName() == Texts::hostName(host) && label->isVisible()) return label->text();
            return QString();
        };
        QCOMPARE(stateOf(QStringLiteral("Word")), Texts::withDetail(QStringLiteral("Word"), Texts::registered()));
        QCOMPARE(stateOf(QStringLiteral("WpsWriter")), Texts::withDetail(Texts::hostName(QStringLiteral("WpsWriter")), Texts::notRegistered()));
        controls::Button *repair = nullptr;
        for (auto *button : window.findChildren<controls::Button *>())
            if (button->accessibleName() == Texts::withDetail(Texts::repair(), Texts::hostName(QStringLiteral("WpsWriter")))) repair = button;
        QVERIFY(repair);
        repair->click();
        // only that host's add-in
        QCOMPARE(repaired, QStringList{QStringLiteral("WpsWriter")});
        QCOMPARE(stateOf(QStringLiteral("WpsWriter")), Texts::withDetail(Texts::hostName(QStringLiteral("WpsWriter")), Texts::registered()));
        QCOMPARE(window.message(), Texts::repaired(Texts::hostName(QStringLiteral("WpsWriter"))));
    }
};

QTEST_MAIN(Main)
#include "tst_main.moc"
