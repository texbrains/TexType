// A formula drawn as the engine lays it out (core/typeset's view, through the app's C interface): glyph outlines,
// rules, system-font text and contour ovals, at the positions the engine gives. Read only for now (docs/EDITOR.md,
// step 1); editing comes with core/editing.
#pragma once

#include <QString>
#include <QWidget>
#include <memory>

struct TtView;

namespace formula {

enum class Letter {
    ComputerModern,
    Times,
};

class FormulaField : public QWidget {
    Q_OBJECT

public:
    explicit FormulaField(QWidget *parent = nullptr);
    ~FormulaField() override;

    // Lays out `latex`; on failure the field is empty and error() says why.
    void setLatex(const QString &latex);
    void setLetter(Letter letter);
    // The size of the formula's text, px at 100 %.
    void setFontSize(double px);
    void setDisplay(bool display);

    QString latex() const { return latex_; }
    QString error() const { return error_; }

    QSize sizeHint() const override;

protected:
    void paintEvent(QPaintEvent *event) override;

private:
    void layOut();

    QString latex_;
    Letter letter_ = Letter::ComputerModern;
    double fontSize_ = 24;
    bool display_ = true;
    QString error_;
    struct ViewDeleter {
        void operator()(TtView *view) const;
    };
    std::unique_ptr<TtView, ViewDeleter> view_;
};

} // namespace formula
