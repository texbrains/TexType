// Recognition in the main window and in the panel: its module (the recognize button takes a screen region; the pointer beside it
// offers a screen region, an image file and the clipboard's image) and an image pasted into the formula. The rows
// recognised go in at the caret. Without the models it says so and asks for the settings' recognition section.
#pragma once

#include <QObject>
#include <QPointer>
#include <functional>

class QImage;
class QWidget;

namespace formula {
class FormulaRows;
}
namespace controls {
class Button;
}

namespace recognition {

class Recognizer;

class RecognitionModule : public QObject {
    Q_OBJECT

public:
    // `message` shows a message at the window's foot.
    RecognitionModule(QWidget *window, formula::FormulaRows *rows, Recognizer *recognizer,
                      std::function<void(const QString &)> message);

    // The module, in a row or a column.
    QWidget *make(Qt::Orientation orientation);

    void fromScreen();
    void fromFile();
    void fromClipboard();
    void fromImage(const QImage &image);

signals:
    void modelsWanted();

private:
    bool ready();
    void openChoices(QWidget *pointer);

    QWidget *window_;
    formula::FormulaRows *rows_;
    Recognizer *recognizer_;
    std::function<void(const QString &)> message_;
    QPointer<controls::Button> button_;
    // this window asked for the recognition under way
    bool asked_ = false;
};

} // namespace recognition
