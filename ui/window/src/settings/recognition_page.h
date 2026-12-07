// The settings' recognition section: the models' state with their download (its progress, cancel), install from a
// model pack file and removal; whether a recognised display formula keeps its equation number.
#pragma once

#include <QJsonObject>
#include <QWidget>
#include <functional>

class QLabel;

namespace controls {
class Button;
}
namespace recognition {
class Recognizer;
}

namespace settings {

class RecognitionPage : public QWidget {
    Q_OBJECT

public:
    // `change` edits the settings file's recognition object; `message` shows a message.
    using Change = std::function<void(const std::function<void(QJsonObject &)> &)>;
    RecognitionPage(const QJsonObject &ocr, recognition::Recognizer *recognizer, Change change,
                    std::function<void(const QString &)> message);

private:
    void refresh();

    recognition::Recognizer *recognizer_;
    std::function<void(const QString &)> message_;
    QLabel *state_;
    QLabel *progress_;
    controls::Button *download_;
    controls::Button *install_;
    controls::Button *remove_;
};

} // namespace settings
