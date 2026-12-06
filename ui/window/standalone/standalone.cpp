// The editor window on its own, for trying a build without Office (docs/EDITOR.md: each step ends with one): a box
// to type any LaTeX, the letter font and the zoom, and the editor window with its modules (its layout kept in the
// app's settings file). Insert and Cancel are shown in the box's caption line.
//   standalone                                   the window
//   standalone --pictures <list.txt> --out <dir> [--letter cm|times] [--size <px>]
//                                                every line of the list drawn into <dir>\<line number>.png and
//                                                <dir>\errors.txt (the engine's messages), without showing a window;
//                                                QT_SCALE_FACTOR sets the scale
// The captions are for trying the build and are not texts of the product.

#include "../src/controls/button.h"
#include "../src/editor/editor_window.h"
#include "../src/formula/formula_rows.h"
#include "../src/formula/formula_field.h"
#include "../src/language.h"
#include "../src/texts.h"
#include "../src/theme/roles.h"

#include <QApplication>
#include <QCommandLineParser>
#include <QDir>
#include <QFrame>
#include <QFile>
#include <QHBoxLayout>
#include <QLabel>
#include <QLineEdit>
#include <QPainter>
#include <QJsonDocument>
#include <QJsonObject>
#include <app_ffi.h>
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
        // the editor window fills the window; above it a strip for trying it: the box for any LaTeX, the letter font
        // and the zoom, over a hairline
        auto *column = new QVBoxLayout(this);
        column->setContentsMargins(0, 0, 0, 0);
        column->setSpacing(0);
        auto *strip = new QWidget;
        auto *trial = new QVBoxLayout(strip);
        trial->setContentsMargins(12, 10, 12, 8);
        trial->setSpacing(6);
        column->addWidget(strip);
        auto *rule = new QFrame;
        rule->setFixedHeight(1);
        rule->setAutoFillBackground(true);
        QPalette line = rule->palette();
        line.setColor(QPalette::Window, theme::roles().line);
        rule->setPalette(line);
        column->addWidget(rule);

        source_ = new QLineEdit(QStringLiteral(R"(\int_0^1 \frac{x^2}{\sqrt{1+x^2}}\,\mathrm{d}x)"));
        source_->setFont(theme::uiFont(QFont::Normal, theme::TextSize));
        trial->addWidget(source_);

        auto *choices = new QHBoxLayout;
        choices->setSpacing(0);
        cm_ = Button::forTab(QStringLiteral("Computer Modern"));
        times_ = Button::forTab(QStringLiteral("Times"));
        choices->addWidget(cm_);
        choices->addWidget(times_);
        choices->addSpacing(24);
        for (int percent : {40, 60, 80, 100}) {
            auto *button = Button::forTab(QStringLiteral("%1 %").arg(percent));
            zooms_.append({button, percent});
            choices->addWidget(button);
        }
        choices->addStretch();
        trial->addLayout(choices);

        // the layout in the app's settings file
        char *path = tt_settings_path();
        const QByteArray settings(path);
        tt_string_free(path);
        const QByteArray window("editor");
        editor_ = new editor::EditorWindow(
            {[settings, window] {
                 char *json = tt_layout_read(settings.constData(), window.constData());
                 const QJsonValue value = json ? QJsonDocument::fromJson(QByteArray(json)).object() : QJsonValue();
                 tt_string_free(json);
                 return value;
             },
             [settings, window](const QJsonValue &layout) {
                 const QByteArray json = layout.isNull() ? QByteArray() : QJsonDocument(layout.toObject()).toJson(QJsonDocument::Compact);
                 tt_layout_write(settings.constData(), window.constData(), layout.isNull() ? nullptr : json.constData());
             }});
        field_ = editor_->rows();
        column->addWidget(editor_, 1);
        connect(editor_, &editor::EditorWindow::inserted, this, [this](const QString &latex, double pt) {
            error_->setText(Texts::withShortcut(latex, Texts::points(pt)));
        });
        error_ = new QLabel;
        error_->setFont(theme::uiFont(QFont::Normal, theme::TextSizeSmall));
        choices->addWidget(error_);

        connect(source_, &QLineEdit::textChanged, this, [this] { refresh(); });
        connect(source_, &QLineEdit::returnPressed, this, [this] { field_->setFocus(); });
        connect(cm_, &QAbstractButton::clicked, this, [this] { letter_ = Letter::ComputerModern; refresh(); });
        connect(times_, &QAbstractButton::clicked, this, [this] { letter_ = Letter::Times; refresh(); });
        for (const auto &[button, percent] : zooms_) {
            const int p = percent;
            connect(button, &QAbstractButton::clicked, this, [this, p] { zoom_ = p; refresh(); });
        }
        refresh();
        resize(900, 520);
    }

protected:
    void paintEvent(QPaintEvent *) override { QPainter(this).fillRect(rect(), theme::roles().surface); }

private:
    void refresh()
    {
        cm_->setChosen(letter_ == Letter::ComputerModern ? Chosen::Brackets : Chosen::No);
        times_->setChosen(letter_ == Letter::Times ? Chosen::Brackets : Chosen::No);
        for (const auto &[button, percent] : zooms_) button->setChosen(percent == zoom_ ? Chosen::Brackets : Chosen::No);
        field_->setLetter(letter_);
        field_->setZoom(zoom_ / 100.0);
        editor_->open(source_->text(), 12);
        error_->setText(field_->error());
    }

    QLineEdit *source_;
    Button *cm_;
    Button *times_;
    QList<std::pair<Button *, int>> zooms_;
    editor::EditorWindow *editor_;
    FormulaRows *field_;
    QLabel *error_;
    Letter letter_ = Letter::ComputerModern;
    int zoom_ = 60;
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
