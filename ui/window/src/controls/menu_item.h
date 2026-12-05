// A row in a box: an icon, its name, and at the end what it opens. Rows are separated by hairlines; hover shows the
// dot screen, a pressed, open or chosen row the hatch.
#pragma once

#include "icons.h"
#include "shade.h"

#include <QAbstractButton>
#include <optional>

namespace controls {

class MenuItem : public QAbstractButton {
    Q_OBJECT

public:
    explicit MenuItem(const QString &label, QWidget *parent = nullptr);

    void setIcon(controls::Icon drawing);
    // The colour a sample row stands for.
    void setApplying(std::optional<QColor> colour);
    // The pointer of a row that opens more.
    void setOpens(bool opens);
    // Open (its menu shows) or chosen.
    void setOn(bool on);
    // The last row has no hairline under it.
    void setLast(bool last);
    void setShown(Shown shown);

    QSize sizeHint() const override;

protected:
    void paintEvent(QPaintEvent *event) override;

private:
    std::optional<controls::Icon> drawing_;
    std::optional<QColor> applies_;
    bool opens_ = false;
    bool on_ = false;
    bool last_ = false;
    Shown shown_ = Shown::Live;
};

} // namespace controls
