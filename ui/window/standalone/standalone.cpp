// The editor window on its own, for trying a build without Office (docs/EDITOR.md: each step ends with one). Step 1:
// a box to type any LaTeX, the letter font and the size, and the formula to move and select in (arrows, Home/End,
// Tab, Shift, clicks, double and triple clicks, drags).
//   standalone                                   the window
//   standalone --pictures <list.txt> --out <dir> [--letter cm|times] [--size <px>]
//                                                every line of the list drawn into <dir>\<line number>.png and
//                                                <dir>\errors.txt (the engine's messages), without showing a window;
//                                                QT_SCALE_FACTOR sets the scale
// The captions are for trying the build and are not texts of the product.

#include "../src/controls/button.h"
#include "../src/formula/editor_field.h"
#include "../src/formula/formula_field.h"
#include "../src/language.h"
#include "../src/theme/roles.h"

#include <QApplication>
#include <QCommandLineParser>
#include <QDir>
#include <QFile>
#include <QHBoxLayout>
#include <QLabel>
#include <QLineEdit>
#include <QPainter>
#include <QTextStream>
#include <QVBoxLayout>

using namespace controls;
using namespace formula;

namespace {

class Window : public QWidget {
public:
    Window()
    {
        setWindowTitle(QStringLiteral("TexType"));
        auto *column = new QVBoxLayout(this);
        column->setContentsMargins(16, 16, 16, 16);
        column->setSpacing(10);

        source_ = new QLineEdit(QStringLiteral(R"(\int_0^1 \frac{x^2}{\sqrt{1+x^2}}\,\mathrm{d}x)"));
        source_->setFont(theme::uiFont(QFont::Normal, theme::TextSize));
        column->addWidget(source_);

        auto *choices = new QHBoxLayout;
        choices->setSpacing(0);
        cm_ = Button::forTab(QStringLiteral("Computer Modern"));
        times_ = Button::forTab(QStringLiteral("Times"));
        choices->addWidget(cm_);
        choices->addWidget(times_);
        choices->addSpacing(24);
        for (int size : {16, 24, 32, 48}) {
            auto *button = Button::forTab(QStringLiteral("%1 px").arg(size));
            sizes_.append({button, size});
            choices->addWidget(button);
        }
        choices->addStretch();
        column->addLayout(choices);

        field_ = new EditorField;
        column->addWidget(field_, 0, Qt::AlignLeft);
        error_ = new QLabel;
        error_->setFont(theme::uiFont(QFont::Normal, theme::TextSizeSmall));
        error_->setWordWrap(true);
        column->addWidget(error_);
        column->addStretch();

        connect(source_, &QLineEdit::textChanged, this, [this] { refresh(); });
        connect(source_, &QLineEdit::returnPressed, this, [this] { field_->setFocus(); });
        connect(cm_, &QAbstractButton::clicked, this, [this] { letter_ = Letter::ComputerModern; refresh(); });
        connect(times_, &QAbstractButton::clicked, this, [this] { letter_ = Letter::Times; refresh(); });
        for (const auto &[button, size] : sizes_) {
            const int px = size;
            connect(button, &QAbstractButton::clicked, this, [this, px] { size_ = px; refresh(); });
        }
        refresh();
        resize(900, 420);
    }

protected:
    void paintEvent(QPaintEvent *) override { QPainter(this).fillRect(rect(), theme::roles().window); }

private:
    void refresh()
    {
        cm_->setChosen(letter_ == Letter::ComputerModern ? Chosen::Brackets : Chosen::No);
        times_->setChosen(letter_ == Letter::Times ? Chosen::Brackets : Chosen::No);
        for (const auto &[button, size] : sizes_) button->setChosen(size == size_ ? Chosen::Brackets : Chosen::No);
        field_->setLetter(letter_);
        field_->setFontSize(size_);
        field_->setLatex(source_->text());
        field_->adjustSize();
        error_->setText(field_->error());
    }

    QLineEdit *source_;
    Button *cm_;
    Button *times_;
    QList<std::pair<Button *, int>> sizes_;
    EditorField *field_;
    QLabel *error_;
    Letter letter_ = Letter::ComputerModern;
    int size_ = 24;
};

int pictures(const QString &list, const QString &out, Letter letter, double size)
{
    QFile file(list);
    if (!file.open(QIODevice::ReadOnly | QIODevice::Text)) qFatal("the list cannot be read");
    QDir().mkpath(out);
    QFile errors(QDir(out).filePath(QStringLiteral("errors.txt")));
    if (!errors.open(QIODevice::WriteOnly | QIODevice::Text)) qFatal("errors.txt cannot be written");
    QTextStream errorText(&errors);
    errorText.setEncoding(QStringConverter::Utf8);
    QTextStream lines(&file);
    lines.setEncoding(QStringConverter::Utf8);
    int number = 0;
    while (!lines.atEnd()) {
        const QString latex = lines.readLine();
        ++number;
        FormulaField field;
        field.setLetter(letter);
        field.setFontSize(size);
        field.setLatex(latex);
        if (!field.error().isEmpty()) errorText << number << '\t' << field.error() << '\n';
        field.resize(field.sizeHint());
        if (!field.grab().save(QDir(out).filePath(QStringLiteral("%1.png").arg(number)))) qFatal("a picture cannot be saved");
    }
    return 0;
}

} // namespace

int main(int argc, char **argv)
{
    QApplication app(argc, argv);
    QCommandLineParser options;
    options.addOption({QStringLiteral("pictures"), QStringLiteral("draw every line of a list"), QStringLiteral("list")});
    options.addOption({QStringLiteral("out"), QStringLiteral("folder of the pictures"), QStringLiteral("dir")});
    options.addOption({QStringLiteral("letter"), QStringLiteral("cm or times"), QStringLiteral("font"), QStringLiteral("cm")});
    options.addOption({QStringLiteral("size"), QStringLiteral("text size, px"), QStringLiteral("px"), QStringLiteral("24")});
    options.process(app);
    language::install(app, language::systemIsChinese() ? language::Shown::Chinese : language::Shown::English);
    if (options.isSet(QStringLiteral("pictures"))) {
        const Letter letter = options.value(QStringLiteral("letter")) == QStringLiteral("times") ? Letter::Times : Letter::ComputerModern;
        return pictures(options.value(QStringLiteral("pictures")), options.value(QStringLiteral("out")), letter,
                        options.value(QStringLiteral("size")).toDouble());
    }
    Window window;
    window.show();
    return app.exec();
}
