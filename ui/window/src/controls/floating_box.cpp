#include "floating_box.h"

#include "../theme/roles.h"

#include <QLabel>
#include <QPainter>
#include <QTimer>
#include <QVBoxLayout>

namespace controls {

using namespace theme;

namespace {

// how long a message shows
constexpr int MessageMs = 4000;
// the message's name among the window's children
const char *const MessageName = "message";

} // namespace

FloatingBox::FloatingBox(QWidget *parent) : QWidget(parent)
{
    // a floating window shows the parent's pixels in the shadow's corners
    setAttribute(Qt::WA_TranslucentBackground);
    auto *rows = new QVBoxLayout(this);
    rows->setContentsMargins(BoxFrame, BoxRule, BoxFrame + BoxShadowOffset, BoxFrame + BoxShadowOffset);
    rows->setSpacing(0);
}

void FloatingBox::paintEvent(QPaintEvent *)
{
    const Roles &r = roles();
    QPainter painter(this);
    const QRect box = rect().adjusted(0, 0, -BoxShadowOffset, -BoxShadowOffset);
    painter.fillRect(box.translated(BoxShadowOffset, BoxShadowOffset), r.pattern);
    painter.fillRect(box, r.boxFrame);
    painter.fillRect(box.adjusted(BoxFrame, BoxRule, -BoxFrame, -BoxFrame), r.surface);
}

FloatingBox *showMessage(QWidget *window, const QString &text)
{
    delete window->findChild<FloatingBox *>(QLatin1StringView(MessageName), Qt::FindDirectChildrenOnly);
    auto *box = new FloatingBox(window);
    box->setObjectName(QLatin1StringView(MessageName));
    auto *label = new QLabel(text, box);
    label->setFont(uiFont(QFont::DemiBold, TextSizeMedium));
    label->setContentsMargins(13, 9, 13, 9);
    label->setWordWrap(true);
    label->setMaximumWidth(window->width() - 40);
    box->layout()->addWidget(label);
    box->adjustSize();
    box->move((window->width() - box->width()) / 2, window->height() - 42 - box->height());
    box->show();
    box->raise();
    QTimer::singleShot(MessageMs, box, &QWidget::deleteLater);
    return box;
}

void clearMessage(QWidget *window)
{
    delete window->findChild<FloatingBox *>(QLatin1StringView(MessageName), Qt::FindDirectChildrenOnly);
}

QString messageOf(const QWidget *window)
{
    auto *box = window->findChild<FloatingBox *>(QLatin1StringView(MessageName), Qt::FindDirectChildrenOnly);
    return box && box->isVisible() ? box->findChild<QLabel *>()->text() : QString();
}

} // namespace controls
