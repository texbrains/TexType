// The settings' add-ins section (Windows): one row per host (Word, PowerPoint, WPS Writer, WPS Presentation), whether
// its add-in is registered for both bitnesses and loads at the host's start, with its own Repair (that host's add-in,
// the fonts and the login entry registered again; the other hosts' add-ins are left as they are).
#pragma once

#include "settings_window.h"

#include <QHash>
#include <QWidget>
#include <functional>

class QLabel;

namespace settings {

class AddinsPage : public QWidget {
    Q_OBJECT

public:
    AddinsPage(Addins addins, std::function<void(const QString &)> message);

    // the hosts in the order shown, as the add-ins' state names them
    static const QStringList &hosts();

private:
    void refresh();

    Addins addins_;
    QHash<QString, QLabel *> states_;
};

} // namespace settings
