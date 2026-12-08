#include "recognition_module.h"

#include "../controls/button.h"
#include "../controls/menu_item.h"
#include "../editor/popup.h"
#include "../formula/formula_rows.h"
#include "../texts.h"
#include "capture.h"
#include "recognizer.h"

#include <QBoxLayout>
#include <QClipboard>
#include <QFileDialog>
#include <QGuiApplication>
#include <QImage>
#include <QImageReader>
#include <QTimer>

namespace recognition {

namespace {

// how long the hidden window takes to leave the screen before the screen's picture is taken
constexpr int HideMs = 250;

} // namespace

RecognitionModule::RecognitionModule(QWidget *window, formula::FormulaRows *rows, Recognizer *recognizer,
                                     std::function<void(const QString &)> message)
    : QObject(window), window_(window), rows_(rows), recognizer_(recognizer), message_(std::move(message))
{
    // the recognizer is the program's, one recognition at a time: its answer goes to the window that asked
    connect(recognizer_, &Recognizer::recognized, this, [this](const QStringList &found) {
        if (button_) button_->setEnabled(true);
        if (!asked_) return;
        asked_ = false;
        if (found.isEmpty()) return message_(Texts::nothingRecognized());
        rows_->insertRows(found);
        rows_->setFocus();
    });
    connect(recognizer_, &Recognizer::failed, this, [this](const QString &why) {
        if (button_) button_->setEnabled(true);
        if (!asked_) return;
        asked_ = false;
        message_(why);
    });
}

QWidget *RecognitionModule::make(Qt::Orientation orientation)
{
    auto *group = new QWidget;
    auto *box = new QBoxLayout(orientation == Qt::Horizontal ? QBoxLayout::LeftToRight : QBoxLayout::TopToBottom, group);
    box->setContentsMargins(0, 0, 0, 0);
    box->setSpacing(0);
    button_ = controls::Button::forIcon(controls::Icon::Recognize, group);
    button_->setFocusPolicy(Qt::NoFocus);
    button_->setAccessibleName(Texts::recognizeScreenRegion());
    button_->setToolTip(Texts::recognizeScreenRegion());
    button_->setEnabled(!recognizer_->recognizing());
    connect(button_, &QAbstractButton::clicked, this, &RecognitionModule::fromScreen);
    auto *pointer = controls::Button::forPointer(orientation == Qt::Vertical, group);
    pointer->setFocusPolicy(Qt::NoFocus);
    pointer->setAccessibleName(Texts::recognizeFrom());
    pointer->setToolTip(Texts::recognizeFrom());
    connect(pointer, &QAbstractButton::clicked, this, [this, pointer] { openChoices(pointer); });
    box->addWidget(button_);
    box->addWidget(pointer);
    return group;
}

void RecognitionModule::openChoices(QWidget *pointer)
{
    auto *menu = new editor::Popup(pointer);
    menu->setAccessibleName(Texts::recognizeFrom());
    const std::array<std::pair<QString, void (RecognitionModule::*)()>, 3> choices{{
        {Texts::screenRegion(), &RecognitionModule::fromScreen},
        {Texts::imageFile(), &RecognitionModule::fromFile},
        {Texts::clipboardImage(), &RecognitionModule::fromClipboard},
    }};
    for (size_t k = 0; k < choices.size(); ++k) {
        auto *item = new controls::MenuItem(choices[k].first, menu);
        item->setLast(k + 1 == choices.size());
        const auto from = choices[k].second;
        connect(item, &QAbstractButton::clicked, this, [this, menu, from] {
            menu->close();
            (this->*from)();
        });
        menu->layout()->addWidget(item);
    }
    menu->openNear(false);
}

bool RecognitionModule::ready()
{
    if (recognizer_->recognizing()) return false;
    if (recognizer_->models().ready) return true;
    message_(Texts::modelsMissing());
    emit modelsWanted();
    return false;
}

void RecognitionModule::fromScreen()
{
    if (!ready()) return;
    window_->hide();
    QTimer::singleShot(HideMs, this, [this] {
        auto *capture = new Capture;
        const auto back = [this] {
            window_->show();
            window_->raise();
            window_->activateWindow();
        };
        connect(capture, &Capture::captured, this, [this, back](const QImage &image) {
            back();
            fromImage(image);
        });
        connect(capture, &Capture::cancelled, this, back);
        capture->start();
    });
}

void RecognitionModule::fromFile()
{
    if (!ready()) return;
    const QString file = QFileDialog::getOpenFileName(window_, Texts::imageFile(), QString(), Texts::imageFilter());
    if (file.isEmpty()) return;
    QImageReader reader(file);
    reader.setAutoTransform(true);
    const QImage image = reader.read();
    if (image.isNull()) return message_(Texts::imageUnreadable());
    fromImage(image);
}

void RecognitionModule::fromClipboard()
{
    const QImage image = QGuiApplication::clipboard()->image();
    if (image.isNull()) return message_(Texts::noClipboardImage());
    fromImage(image);
}

void RecognitionModule::fromImage(const QImage &image)
{
    if (!ready()) return;
    // no message while it runs: the button is off until the rows (or why not) come
    if (button_) button_->setEnabled(false);
    asked_ = true;
    recognizer_->recognize(image);
}

} // namespace recognition
