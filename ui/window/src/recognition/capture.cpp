#include "capture.h"

#include "../theme/roles.h"

#include <QGuiApplication>
#include <QKeyEvent>
#include <QMouseEvent>
#include <QPainter>
#include <QPixmap>
#include <QScreen>
#include <QWidget>
#include <functional>

namespace recognition {

using namespace theme;

namespace {

// a region smaller than this (in pixels each way) is a click, not a pick
constexpr int SmallestRegion = 4;
// how dark the shade over the pictures is
constexpr float ShadeOpacity = 0.35f;

// One screen's picture under the shade, covering that screen.
class Shade : public QWidget {
public:
    Shade(QScreen *screen, std::function<void(const QImage &)> done) : picture_(screen->grabWindow(0)), done_(std::move(done))
    {
        setWindowFlags(Qt::FramelessWindowHint | Qt::WindowStaysOnTopHint | Qt::Tool);
        setAttribute(Qt::WA_DeleteOnClose);
        setCursor(Qt::CrossCursor);
        setScreen(screen);
        setGeometry(screen->geometry());
    }

protected:
    void paintEvent(QPaintEvent *) override
    {
        QPainter painter(this);
        painter.drawPixmap(rect(), picture_);
        QColor shade = roles().text;
        shade.setAlphaF(ShadeOpacity);
        const QRect region = picked();
        painter.save();
        painter.setClipRegion(QRegion(rect()).subtracted(region));
        painter.fillRect(rect(), shade);
        painter.restore();
        if (region.isEmpty()) return;
        painter.setPen(QPen(roles().mark, MarkWidth));
        painter.drawRect(QRectF(region).adjusted(-0.5, -0.5, 0.5, 0.5));
    }

    void mousePressEvent(QMouseEvent *event) override
    {
        if (event->button() == Qt::RightButton) return done_({});
        from_ = to_ = event->position().toPoint();
        dragging_ = true;
    }

    void mouseMoveEvent(QMouseEvent *event) override
    {
        if (!dragging_) return;
        to_ = event->position().toPoint();
        update();
    }

    void mouseReleaseEvent(QMouseEvent *event) override
    {
        if (!dragging_ || event->button() != Qt::LeftButton) return;
        dragging_ = false;
        const QRect region = picked();
        if (region.width() < SmallestRegion || region.height() < SmallestRegion) return update();
        // the picture is in the screen's pixels, the region in the window's
        const qreal ratio = picture_.devicePixelRatio();
        const QRect pixels((QPointF(region.topLeft()) * ratio).toPoint(), (QSizeF(region.size()) * ratio).toSize());
        done_(picture_.copy(pixels).toImage());
    }

    void keyPressEvent(QKeyEvent *event) override
    {
        if (event->key() == Qt::Key_Escape) done_({});
    }

private:
    QRect picked() const { return dragging_ || from_ != to_ ? QRect(from_, to_).normalized() : QRect(); }

    QPixmap picture_;
    std::function<void(const QImage &)> done_;
    QPoint from_, to_;
    bool dragging_ = false;
};

} // namespace

Capture::Capture() = default;

Capture::~Capture()
{
    for (const auto &shade : shades_)
        if (shade) shade->close();
}

void Capture::start()
{
    // every picture first, then the shades over them
    QList<QScreen *> screens = QGuiApplication::screens();
    for (QScreen *screen : screens) shades_.append(new Shade(screen, [this](const QImage &image) { finish(image); }));
    for (const auto &shade : shades_) shade->show();
    QScreen *under = QGuiApplication::screenAt(QCursor::pos());
    for (const auto &shade : shades_)
        if (shade->screen() == under) {
            shade->raise();
            shade->activateWindow();
        }
}

void Capture::finish(const QImage &image)
{
    // a second shade's event before the shades close
    if (finished_) return;
    finished_ = true;
    if (image.isNull()) emit cancelled();
    else emit captured(image);
    deleteLater();
}

} // namespace recognition
