#include "recognition_page.h"

#include "../controls/button.h"
#include "../recognition/recognizer.h"
#include "../texts.h"
#include "settings_rows.h"

#include <QBoxLayout>
#include <QFileDialog>
#include <QLabel>

namespace settings {

namespace {

// the models downloaded one after another
constexpr int ModelCount = 4;

} // namespace

RecognitionPage::RecognitionPage(const QJsonObject &ocr, recognition::Recognizer *recognizer, Change change,
                                 std::function<void(const QString &)> message)
    : recognizer_(recognizer), message_(std::move(message))
{
    QVBoxLayout *column = pageColumn(this);
    column->addWidget(heading(Texts::recognition()));
    state_ = stateLine();
    state_->setAccessibleName(Texts::models());
    column->addWidget(state_);
    progress_ = stateLine(true);
    progress_->hide();
    column->addWidget(progress_);
    download_ = controls::Button::forPrimary(Texts::download(), this);
    install_ = controls::Button::forSecondary(Texts::installFromFile(), this);
    remove_ = controls::Button::forSecondary(Texts::remove(), this);
    for (controls::Button *b : {download_, install_, remove_}) b->setFocusPolicy(Qt::NoFocus);
    column->addWidget(actionRow({download_, install_, remove_}));
    column->addSpacing(8);
    const bool keep = ocr.value(QStringLiteral("keepEquationNumbers")).toBool(true);
    column->addWidget(choiceRow(Texts::recognizedNumbers(),
                                {{Texts::keep(), QStringLiteral("keep")}, {Texts::leaveOut(), QStringLiteral("leaveOut")}},
                                keep ? QStringLiteral("keep") : QStringLiteral("leaveOut"), [change](const QString &value) {
                                    change([&](QJsonObject &o) { o.insert(QStringLiteral("keepEquationNumbers"), value == QStringLiteral("keep")); });
                                }));

    connect(download_, &QAbstractButton::clicked, this, [this] {
        if (recognizer_->downloading()) return recognizer_->cancelDownload();
        progress_->setText(Texts::downloadProgress(1, ModelCount, 0, 0));
        progress_->show();
        recognizer_->download();
        refresh();
    });
    connect(install_, &QAbstractButton::clicked, this, [this] {
        const QString file = QFileDialog::getOpenFileName(this, Texts::installFromFile(), QString(), Texts::packFilter());
        if (file.isEmpty()) return;
        const QString error = recognizer_->install(file);
        message_(error.isEmpty() ? Texts::modelsInstalled() : error);
    });
    connect(remove_, &QAbstractButton::clicked, this, [this] {
        const QString error = recognizer_->remove();
        if (!error.isEmpty()) message_(error);
    });
    connect(recognizer_, &recognition::Recognizer::progress, this, [this](int model, qint64 done, qint64 total) {
        progress_->setText(Texts::downloadProgress(model + 1, ModelCount, done, total));
    });
    connect(recognizer_, &recognition::Recognizer::downloaded, this, [this](const QString &error) {
        progress_->hide();
        if (!error.isEmpty()) message_(error);
    });
    connect(recognizer_, &recognition::Recognizer::modelsChanged, this, &RecognitionPage::refresh);
    refresh();
}

void RecognitionPage::refresh()
{
    const recognition::Models models = recognizer_->models();
    state_->setText(Texts::withDetail(Texts::models(), models.ready       ? Texts::modelsReady()
                                                       : models.installed ? Texts::modelsDamaged()
                                                                          : Texts::modelsNotInstalled()));
    const bool downloading = recognizer_->downloading();
    download_->setText(downloading ? Texts::cancelDownload() : Texts::download());
    download_->setBusy(downloading);
    download_->updateGeometry();
    install_->setEnabled(!downloading);
    remove_->setEnabled(!downloading && models.installed);
}

} // namespace settings
