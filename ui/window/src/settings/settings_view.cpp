#include "settings_view.h"

#include "../controls/button.h"
#include "../controls/floating_box.h"
#include "../formula/formula_rows.h"
#include "../program/hotkey.h"
#include "../texts.h"
#include "../theme/roles.h"
#include "addins_page.h"
#include "recognition_page.h"
#include "settings_rows.h"

#include <QBoxLayout>
#include <QLabel>
#include <QPainter>
#include <QStackedWidget>

namespace settings {

using namespace theme;

namespace {

const QString InputKey = QStringLiteral("input");

QString sectionName(Section section)
{
    switch (section) {
    case Section::General: return Texts::general();
    case Section::Input: return Texts::input();
    case Section::Formulas: return Texts::formulas();
    case Section::Recognition: return Texts::recognition();
    case Section::Addins: return Texts::addins();
    }
    return {};
}

// A setting read from the file's object (a missing one: its default).
QString valueAt(const QJsonObject &s, const QString &key, const QString &fallback)
{
    return s.value(key).toString(fallback);
}

} // namespace

formula::InputSwitches inputSwitches(const QJsonObject &settings)
{
    // the file leaves the input out while every switch has its default (core/settings InputSettings, whose defaults
    // formula::InputSwitches repeats)
    const QJsonObject input = settings.value(InputKey).toObject();
    formula::InputSwitches switches;
    const auto read = [&input](const char *key, bool &value) { value = input.value(QLatin1String(key)).toBool(value); };
    read("escapes", switches.escapes);
    read("upright", switches.upright);
    read("exitSuperscript", switches.exitSuperscript);
    read("exitSubscript", switches.exitSubscript);
    read("exitAccent", switches.exitAccent);
    read("exitFontCommand", switches.exitFontCommand);
    return switches;
}

SettingsView::SettingsView(Store store, Addins addins, recognition::Recognizer *recognizer, QWidget *parent)
    : QWidget(parent), store_(std::move(store)), addins_(std::move(addins)), recognizer_(recognizer)
{
    setAccessibleName(Texts::settings());
    sections_ = {Section::General, Section::Input, Section::Formulas, Section::Recognition};
    if (addins_.state) sections_.append(Section::Addins);

    auto *row = new QHBoxLayout(this);
    row->setContentsMargins(0, 0, 0, 0);
    row->setSpacing(0);
    side_ = new QWidget;
    auto *column = new QVBoxLayout(side_);
    column->setContentsMargins(12, 12, 12, 16);
    column->setSpacing(2);
    // Back first, a gap, then the sections
    auto *back = controls::Button::forSecondary(Texts::back(), side_);
    back->setFocusPolicy(Qt::NoFocus);
    connect(back, &QAbstractButton::clicked, this, &SettingsView::backWanted);
    column->addWidget(back, 0, Qt::AlignLeft);
    column->addSpacing(12);
    for (Section section : sections_) {
        auto *tab = controls::Button::forTab(sectionName(section), side_);
        tab->setFocusPolicy(Qt::NoFocus);
        connect(tab, &QAbstractButton::clicked, this, [this, section] { openAt(section); });
        tabs_.append(tab);
        column->addWidget(tab);
    }
    column->addStretch();
    row->addWidget(side_);
    pages_ = new QStackedWidget;
    row->addWidget(pages_, 1);
    reload();
}

void SettingsView::reload()
{
    while (pages_->count()) {
        QWidget *page = pages_->widget(0);
        pages_->removeWidget(page);
        page->deleteLater();
    }
    QString error;
    const QJsonObject s = store_.read(&error);
    for (Section section : sections_) {
        switch (section) {
        case Section::General: pages_->addWidget(generalPage(s)); break;
        case Section::Input: pages_->addWidget(inputPage(s)); break;
        case Section::Formulas: pages_->addWidget(formulasPage(s)); break;
        case Section::Recognition: {
            auto *page = new RecognitionPage(s.value(QStringLiteral("ocr")).toObject(), recognizer_,
                                             [this](const std::function<void(QJsonObject &)> &edit) {
                                                 change([&](QJsonObject &all) {
                                                     QJsonObject ocr = all.value(QStringLiteral("ocr")).toObject();
                                                     edit(ocr);
                                                     all.insert(QStringLiteral("ocr"), ocr);
                                                 });
                                             },
                                             [this](const QString &text) { showMessage(text); });
            pages_->addWidget(page);
            break;
        }
        case Section::Addins: pages_->addWidget(new AddinsPage(addins_, [this](const QString &text) { showMessage(text); })); break;
        }
    }
    openAt(section_);
    if (!error.isEmpty()) showMessage(Texts::withDetail(Texts::settingsUnreadable(), error));
}

void SettingsView::openAt(Section section)
{
    section_ = section;
    const qsizetype index = sections_.indexOf(section);
    pages_->setCurrentIndex(int(index));
    for (qsizetype k = 0; k < tabs_.size(); ++k)
        tabs_[k]->setChosen(k == index ? controls::Chosen::Brackets : controls::Chosen::No);
}

QString SettingsView::message() const
{
    return controls::messageOf(this);
}

void SettingsView::showMessage(const QString &text)
{
    controls::showMessage(this, text);
}

bool SettingsView::change(const std::function<void(QJsonObject &)> &edit)
{
    QString error;
    QJsonObject s = store_.read(&error);
    if (!error.isEmpty()) {
        showMessage(Texts::withDetail(Texts::settingsUnreadable(), error));
        return false;
    }
    edit(s);
    error = store_.write(s);
    if (!error.isEmpty()) {
        showMessage(Texts::withDetail(Texts::settingNotSaved(), error));
        return false;
    }
    emit changed();
    return true;
}

QWidget *SettingsView::generalPage(const QJsonObject &s)
{
    auto *page = new QWidget;
    QVBoxLayout *column = pageColumn(page);
    column->addWidget(heading(Texts::general()));
    column->addWidget(choiceRow(Texts::language(),
                                {{Texts::followSystem(), QStringLiteral("system")},
                                 {Texts::chineseName(), QStringLiteral("zh")},
                                 {Texts::englishName(), QStringLiteral("en")}},
                                valueAt(s, QStringLiteral("language"), QStringLiteral("system")), [this](const QString &value) {
                                    if (change([&](QJsonObject &all) { all.insert(QStringLiteral("language"), value); }))
                                        showMessage(Texts::languageAfterRestart());
                                }));
    // the panel's key: one another program holds is refused (the program registers it while a host is in front)
    column->addWidget(keyRow(Texts::panelShortcut(), s.value(QStringLiteral("panelShortcut")).toString(), [this](const QString &key) {
        if (!program::keyIsFree(QKeySequence::fromString(key, QKeySequence::PortableText))) {
            showMessage(Texts::keyTaken());
            return false;
        }
        return change([&](QJsonObject &all) { all.insert(QStringLiteral("panelShortcut"), key); });
    }));
    return page;
}

QWidget *SettingsView::inputPage(const QJsonObject &s)
{
    auto *page = new QWidget;
    QVBoxLayout *column = pageColumn(page);
    column->addWidget(heading(Texts::input()));
    const formula::InputSwitches now = inputSwitches(s);
    const auto set = [this](const QString &key) {
        return [this, key](bool on) {
            change([&](QJsonObject &all) {
                QJsonObject input = all.value(InputKey).toObject();
                input.insert(key, on);
                all.insert(InputKey, input);
            });
        };
    };
    column->addWidget(switchRow(Texts::convertAsTyped(), {{Texts::escapes(), now.escapes, set(QStringLiteral("escapes"))},
                                                          {Texts::upright(), now.upright, set(QStringLiteral("upright"))}}));
    column->addWidget(switchRow(Texts::leaveOnceTyped(),
                                {{Texts::superscript(), now.exitSuperscript, set(QStringLiteral("exitSuperscript"))},
                                 {Texts::subscript(), now.exitSubscript, set(QStringLiteral("exitSubscript"))},
                                 {Texts::accent(), now.exitAccent, set(QStringLiteral("exitAccent"))},
                                 {Texts::fontCommand(), now.exitFontCommand, set(QStringLiteral("exitFontCommand"))}}));
    return page;
}

QWidget *SettingsView::formulasPage(const QJsonObject &s)
{
    auto *page = new QWidget;
    QVBoxLayout *column = pageColumn(page);
    column->addWidget(heading(Texts::formulas()));
    const auto set = [this](const QString &key) {
        return [this, key](const QString &value) { change([&](QJsonObject &all) { all.insert(key, value); }); };
    };
    const auto setStyle = [this](const QString &key) {
        return [this, key](const QString &value) {
            change([&](QJsonObject &all) {
                QJsonObject style = all.value(QStringLiteral("style")).toObject();
                style.insert(key, value);
                all.insert(QStringLiteral("style"), style);
            });
        };
    };
    column->addWidget(choiceRow(Texts::insertAs(),
                                {{Texts::wordEquation(), QStringLiteral("wordEquation")}, {Texts::mathType(), QStringLiteral("mathType")}},
                                valueAt(s, QStringLiteral("insertFormat"), QStringLiteral("wordEquation")),
                                set(QStringLiteral("insertFormat"))));
    // the numbering menu's five formats, and the one made there when it is another
    const QString format = valueAt(s, QStringLiteral("numberPattern"), QStringLiteral("(#C1.#E1)"));
    QStringList formats{QStringLiteral("(#E1)"), QStringLiteral("(#C1.#E1)"), QStringLiteral("(#C1-#E1)"),
                        QStringLiteral("(#C1.#S1.#E1)"), QStringLiteral("(#C1.#S1-#E1)")};
    if (!formats.contains(format)) formats.append(format);
    QList<Choice> numbers;
    for (const QString &each : std::as_const(formats)) numbers.append({Texts::numberSample(each), each});
    column->addWidget(choiceRow(Texts::numberFormat(), numbers, format, set(QStringLiteral("numberPattern"))));
    const QJsonObject style = s.value(QStringLiteral("style")).toObject();
    column->addWidget(choiceRow(Texts::mathFont(),
                                {{Texts::computerModern(), QStringLiteral("cm")}, {Texts::timesNewtx(), QStringLiteral("ntx")}},
                                valueAt(style, QStringLiteral("fontProfile"), QStringLiteral("cm")), setStyle(QStringLiteral("fontProfile"))));
    QList<Choice> chinese{{Texts::followSystem(), QStringLiteral("system")},
                          {Texts::songti(), QStringLiteral("songti")},
                          {Texts::kaiti(), QStringLiteral("kaiti")},
                          {Texts::heiti(), QStringLiteral("heiti")}};
#ifdef Q_OS_MACOS
    chinese.append({Texts::pingfang(), QStringLiteral("pingfang")});
#endif
    column->addWidget(choiceRow(Texts::chineseFont(), chinese, valueAt(style, QStringLiteral("cjkFont"), QStringLiteral("system")),
                                setStyle(QStringLiteral("cjkFont"))));
    const bool ours = s.value(QStringLiteral("mathtypeDoubleClickOpensEditor")).toBool(true);
    column->addWidget(choiceRow(Texts::mathTypeDoubleClick(),
                                {{Texts::productName(), QStringLiteral("editor")}, {Texts::mathType(), QStringLiteral("mathType")}},
                                ours ? QStringLiteral("editor") : QStringLiteral("mathType"), [this](const QString &value) {
                                    change([&](QJsonObject &all) {
                                        all.insert(QStringLiteral("mathtypeDoubleClickOpensEditor"), value == QStringLiteral("editor"));
                                    });
                                }));
    return page;
}

void SettingsView::paintEvent(QPaintEvent *)
{
    QPainter painter(this);
    painter.fillRect(rect(), roles().surface);
    // the sections' column, its edge a hairline
    const int edge = side_->geometry().right() + 1;
    painter.fillRect(QRect(0, 0, edge, height()), roles().window);
    painter.fillRect(QRect(edge - 1, 0, 1, height()), roles().line);
}

} // namespace settings
