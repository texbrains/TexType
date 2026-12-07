#include "recognizer.h"

#include "../texts.h"

#include <QBuffer>
#include <QImage>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <app_ffi.h>

namespace recognition {

namespace {

Recognizer *of(void *context)
{
    return static_cast<Recognizer *>(context);
}

template <typename F> void later(void *context, F &&work)
{
    QMetaObject::invokeMethod(of(context), std::forward<F>(work), Qt::QueuedConnection);
}

// A text the app handed over, freed.
QByteArray taken(char *text)
{
    const QByteArray bytes = text ? QByteArray(text) : QByteArray();
    tt_string_free(text);
    return bytes;
}

} // namespace

QString failure(const QByteArray &errorJson)
{
    const QJsonObject error = QJsonDocument::fromJson(errorJson).object();
    const QString code = error.value(QStringLiteral("code")).toString();
    const QString detail = error.value(QStringLiteral("message")).toString();
    if (code == QStringLiteral("OCR_MODELS_MISSING")) return Texts::modelsMissing();
    if (code == QStringLiteral("OCR_INVALID_IMAGE")) return Texts::imageUnreadable();
    if (code == QStringLiteral("OCR_PACK_INVALID")) return Texts::packInvalid();
    if (code == QStringLiteral("OCR_CHECKSUM_MISMATCH")) return Texts::downloadDamaged();
    if (code == QStringLiteral("OCR_DOWNLOAD_FAILED")) return Texts::withDetail(Texts::downloadFailed(), detail);
    return Texts::withDetail(Texts::recognitionFailed(), detail);
}

Recognizer::Recognizer(QObject *parent) : QObject(parent) {}

Models Recognizer::models() const
{
    const QJsonObject status = QJsonDocument::fromJson(taken(tt_ocr_status())).object();
    return {status.value(QStringLiteral("installed")).toBool(), status.value(QStringLiteral("ready")).toBool()};
}

void Recognizer::recognize(const QImage &image)
{
    if (recognizing_) return;
    QByteArray png;
    QBuffer buffer(&png);
    buffer.open(QIODevice::WriteOnly);
    image.save(&buffer, "PNG");
    recognizing_ = true;
    TtOcrCalls calls{};
    calls.context = this;
    calls.progress = [](void *, size_t, uint64_t, uint64_t) {};
    calls.done = [](void *context, const char *result, const char *error) {
        const QByteArray rows = result ? QByteArray(result) : QByteArray();
        const QByteArray why = error ? QByteArray(error) : QByteArray();
        later(context, [context, rows, why] {
            Recognizer *r = of(context);
            r->recognizing_ = false;
            if (!why.isEmpty()) return emit r->failed(failure(why));
            QStringList lines;
            for (const QJsonValue line : QJsonDocument::fromJson(rows).object().value(QStringLiteral("lines")).toArray())
                lines.append(line.toString());
            emit r->recognized(lines);
        });
    };
    tt_ocr_recognize(reinterpret_cast<const uint8_t *>(png.constData()), size_t(png.size()), "png", calls);
}

void Recognizer::download()
{
    if (downloading_) return;
    downloading_ = true;
    TtOcrCalls calls{};
    calls.context = this;
    calls.progress = [](void *context, size_t model, uint64_t done, uint64_t total) {
        later(context, [context, model, done, total] { emit of(context)->progress(int(model), qint64(done), qint64(total)); });
    };
    calls.done = [](void *context, const char *, const char *error) {
        const QByteArray why = error ? QByteArray(error) : QByteArray();
        later(context, [context, why] {
            Recognizer *r = of(context);
            r->downloading_ = false;
            const bool cancelled = QJsonDocument::fromJson(why).object().value(QStringLiteral("code")).toString()
                                   == QStringLiteral("OCR_CANCELLED");
            emit r->downloaded(why.isEmpty() || cancelled ? QString() : failure(why));
            emit r->modelsChanged();
        });
    };
    tt_ocr_download(calls);
}

void Recognizer::cancelDownload()
{
    tt_ocr_cancel_download();
}

QString Recognizer::install(const QString &file)
{
    const QByteArray why = taken(tt_ocr_install(file.toUtf8().constData()));
    emit modelsChanged();
    return why.isEmpty() ? QString() : failure(why);
}

QString Recognizer::remove()
{
    const QByteArray why = taken(tt_ocr_remove());
    emit modelsChanged();
    return why.isEmpty() ? QString() : failure(why);
}

} // namespace recognition
