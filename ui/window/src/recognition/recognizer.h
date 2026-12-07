// Recognition through the app (app/src/recognition.rs): the models' state, their download with progress, install
// from a pack file and removal, and an image recognised into rows. The app answers on its threads; the answers come
// here as signals on the program's thread. One recognition and one download at a time.
#pragma once

#include <QObject>
#include <QStringList>

class QImage;

namespace recognition {

// The installed models, as the app checked them file by file.
struct Models {
    bool installed = false; // their folder exists
    bool ready = false;     // every file present and right
};

// Why a recognition or a model change failed, in the user's language.
QString failure(const QByteArray &errorJson);

class Recognizer : public QObject {
    Q_OBJECT

public:
    explicit Recognizer(QObject *parent = nullptr);

    Models models() const;

    void recognize(const QImage &image);
    bool recognizing() const { return recognizing_; }

    void download();
    void cancelDownload();
    bool downloading() const { return downloading_; }
    // A pack file installed, the models removed: empty, or why not.
    QString install(const QString &file);
    QString remove();

signals:
    // The rows recognised (each a row's LaTeX), or why not.
    void recognized(const QStringList &rows);
    void failed(const QString &message);
    // The download: model 0 to 3, its bytes so far of its total (0: unknown).
    void progress(int model, qint64 done, qint64 total);
    // The download ended: empty, or why not (a cancelled one is empty and leaves the models as they were).
    void downloaded(const QString &error);
    void modelsChanged();

private:
    bool recognizing_ = false;
    bool downloading_ = false;
};

} // namespace recognition
