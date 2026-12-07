// The settings window (the main window's settings button; recognition without models opens it at its recognition
// section): its sections down the left, the chosen one's page beside them. General: the language. Formulas: the
// insert format, the number format, the math and Chinese fonts of a new formula, what a MathType equation's
// double-click opens. Recognition: recognition_page.h. Add-ins (Windows): addins_page.h. Each choice is written to the
// settings file at once (read again first, so what others wrote there stays).
#pragma once

#include <QJsonArray>
#include <QJsonObject>
#include <QWidget>
#include <functional>

class QStackedWidget;

namespace controls {
class Button;
}
namespace recognition {
class Recognizer;
}

namespace settings {

enum class Section { General, Formulas, Recognition, Addins };

// The settings file, through the app (the tests keep their own).
struct Store {
    // the settings as the file holds them; null with `error` when it cannot be read
    std::function<QJsonObject(QString *error)> read;
    // empty, or why they were not written
    std::function<QString(const QJsonObject &)> write;
};

// The add-ins' registration (Windows; without `state` the window has no add-ins section).
struct Addins {
    std::function<QJsonArray()> state;
    // one host's add-in registered again (the host as the state names it): empty, or why it failed
    std::function<QString(const QString &host)> repair;
};

class SettingsWindow : public QWidget {
    Q_OBJECT

public:
    SettingsWindow(Store store, Addins addins, recognition::Recognizer *recognizer, QWidget *parent = nullptr);

    void openAt(Section section);
    Section section() const { return section_; }
    QString message() const;
    // Reads the settings again into the pages (the window opens with what the file holds now).
    void reload();

protected:
    void paintEvent(QPaintEvent *event) override;

private:
    // A change to the settings: read, changed, written; a failure shows its reason.
    bool change(const std::function<void(QJsonObject &)> &edit);
    QWidget *generalPage(const QJsonObject &s);
    QWidget *formulasPage(const QJsonObject &s);
    void showMessage(const QString &text);

    Store store_;
    Addins addins_;
    recognition::Recognizer *recognizer_;
    QList<Section> sections_;
    QList<controls::Button *> tabs_;
    QStackedWidget *pages_;
    Section section_ = Section::General;
};

} // namespace settings
