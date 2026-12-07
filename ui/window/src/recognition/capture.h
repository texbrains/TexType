// A region of the screen picked for recognition: every screen's picture taken at once and shown over it, shaded; a
// drag picks a region (shown clear, framed), its release takes it; Escape or a right click cancels. It deletes
// itself when done.
#pragma once

#include <QImage>
#include <QObject>
#include <QPointer>

namespace recognition {

class Capture : public QObject {
    Q_OBJECT

public:
    Capture();
    ~Capture() override;

    // Takes the pictures and shows them (call after the program's windows are hidden and repainted away).
    void start();

signals:
    void captured(const QImage &image);
    void cancelled();

private:
    void finish(const QImage &image);

    QList<QPointer<QWidget>> shades_;
    bool finished_ = false;
};

} // namespace recognition
