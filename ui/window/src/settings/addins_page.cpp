#include "addins_page.h"

#include "../controls/button.h"
#include "../texts.h"
#include "settings_rows.h"

#include <QBoxLayout>
#include <QJsonObject>
#include <QLabel>

namespace settings {

const QStringList &AddinsPage::hosts()
{
    static const QStringList all{QStringLiteral("Word"), QStringLiteral("PowerPoint"), QStringLiteral("WpsWriter"),
                                 QStringLiteral("WpsPresentation")};
    return all;
}

AddinsPage::AddinsPage(Addins addins, std::function<void(const QString &)> message) : addins_(std::move(addins))
{
    QVBoxLayout *column = pageColumn(this);
    column->addWidget(heading(Texts::addins()));
    for (const QString &host : hosts()) {
        auto *row = new QWidget;
        auto *line = new QHBoxLayout(row);
        line->setContentsMargins(0, 4, 0, 0);
        line->setSpacing(8);
        QLabel *state = stateLine();
        state->setAccessibleName(Texts::hostName(host));
        states_.insert(host, state);
        line->addWidget(state, 1);
        auto *repair = controls::Button::forSecondary(Texts::repair(), row);
        repair->setFocusPolicy(Qt::NoFocus);
        repair->setAccessibleName(Texts::withDetail(Texts::repair(), Texts::hostName(host)));
        line->addWidget(repair);
        column->addWidget(row);
        connect(repair, &QAbstractButton::clicked, this, [this, message, host] {
            const QString error = addins_.repair(host);
            refresh();
            message(error.isEmpty() ? Texts::repaired(Texts::hostName(host))
                                    : Texts::withDetail(Texts::repairFailed(), error));
        });
    }
    // WPS 12 keeps a newly registered add-in off until it is ticked once in each WPS app
    column->addSpacing(4);
    QLabel *tick = stateLine(true);
    tick->setText(Texts::wpsTickOnce());
    column->addWidget(tick);
    refresh();
}

void AddinsPage::refresh()
{
    // per host: registered for every bitness, and loaded at start (a host without entries: not registered)
    QHash<QString, bool> registered, loads;
    for (const QJsonValue value : addins_.state()) {
        const QJsonObject addin = value.toObject();
        const QString host = addin.value(QStringLiteral("host")).toString();
        registered[host] = registered.value(host, true) && addin.value(QStringLiteral("registered")).toBool();
        loads[host] = loads.value(host, true) && addin.value(QStringLiteral("loads")).toBool();
    }
    for (const QString &host : hosts()) {
        const QString state = !registered.value(host, false) ? Texts::notRegistered()
                              : loads.value(host)            ? Texts::registered()
                                                             : Texts::notLoaded();
        states_.value(host)->setText(Texts::withDetail(Texts::hostName(host), state));
    }
}

} // namespace settings
