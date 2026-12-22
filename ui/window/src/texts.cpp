#include "texts.h"

#include <QGuiApplication>
#include <QRegularExpression>
#include <array>

QString Texts::insert() { return tr("Insert"); }
QString Texts::update() { return tr("Update"); }
QString Texts::cancel() { return tr("Cancel"); }
QString Texts::shapeAndInsert() { return tr("Shape and insert"); }
QString Texts::shapeOfNewFormula() { return tr("Insert as inline or display formula"); }
QString Texts::inlineMark() { return tr("Inline", "a new formula's shape"); }
QString Texts::displayMark() { return tr("Display", "a new formula's shape"); }
QString Texts::numberedMark() { return tr("Numbered", "a display formula's number"); }
QString Texts::numbering() { return tr("Number the display formula"); }
QString Texts::closePanel() { return tr("Close the panel"); }
QString Texts::formulaPanel() { return tr("Formula panel"); }
QString Texts::enterAFormula() { return tr("Enter a formula before inserting"); }
QString Texts::copy() { return tr("Copy"); }
QString Texts::enterAFormulaToCopy() { return tr("Enter a formula before copying"); }
QString Texts::copied() { return tr("Copied", "the formula is on the clipboard"); }
QString Texts::openMainWindow() { return tr("Open TexType"); }
QString Texts::quit() { return tr("Quit"); }
QString Texts::undo() { return tr("Undo"); }
QString Texts::redo() { return tr("Redo"); }
QString Texts::undoAndRedo() { return tr("Undo and redo"); }
QString Texts::layout() { return tr("Layout"); }
QString Texts::editLayout() { return tr("Edit layout"); }
QString Texts::defaultLayout() { return tr("Default layout"); }
QString Texts::removedModules() { return tr("Removed modules"); }
QString Texts::reset() { return tr("Reset"); }
QString Texts::resize() { return tr("Resize"); }
QString Texts::resizePanel() { return tr("Resize the panel"); }
QString Texts::alignment() { return tr("Alignment"); }
QString Texts::alignLeft() { return tr("Align left"); }
QString Texts::centre() { return tr("Centre"); }
QString Texts::alignRight() { return tr("Align right"); }
QString Texts::formatting() { return tr("Formatting"); }
QString Texts::formulaFormatting() { return tr("Formula formatting"); }
QString Texts::bold() { return tr("Bold"); }
QString Texts::italic() { return tr("Italic"); }
QString Texts::boldMode() { return tr("bold mode"); }
QString Texts::italicMode() { return tr("italic mode"); }
QString Texts::fontColour() { return tr("Font color"); }
QString Texts::backgroundColour() { return tr("Background color"); }
QString Texts::automatic() { return tr("Automatic"); }
QString Texts::otherColour() { return tr("Other color"); }
QString Texts::formula() { return tr("Formula"); }
QString Texts::formulaToolbar() { return tr("Formula toolbar"); }
QString Texts::symbolsAndTemplates() { return tr("Symbols and templates"); }
QString Texts::formulaCategories() { return tr("Formula categories"); }
QString Texts::formulaTemplates() { return tr("Formula templates"); }
QString Texts::latexSource() { return tr("LaTeX source"); }
QString Texts::showLatexSource() { return tr("Show LaTeX source"); }
QString Texts::hideLatexSource() { return tr("Hide LaTeX source"); }
QString Texts::unclosedLatex() { return tr("Unclosed LaTeX"); }
QString Texts::incompleteEnvironment() { return tr("Incomplete LaTeX environment"); }
QString Texts::incompleteWrapper() { return tr("Incomplete wrapper", "the source's $$, \\[ or environment is not closed"); }
QString Texts::unvalidatedPreview() { return tr("Unvalidated source preview"); }
QString Texts::matrix() { return tr("Matrix"); }
QString Texts::insertMatrix() { return tr("Insert matrix"); }
QString Texts::matrixBorder() { return tr("Matrix border"); }
QString Texts::matrixRowsAndColumns() { return tr("Matrix rows and columns"); }

QString Texts::tab(int index)
{
    switch (index) {
    case 0: return tr("Common", "symbol panel tab");
    case 1: return tr("Structures", "symbol panel tab");
    case 2: return tr("Calculus", "symbol panel tab");
    case 3: return tr("Matrices", "symbol panel tab");
    case 4: return tr("Relations", "symbol panel tab");
    case 5: return tr("Operators", "symbol panel tab");
    case 6: return tr("Sets & Logic", "symbol panel tab");
    case 7: return tr("Geometry", "symbol panel tab");
    case 8: return tr("Greek", "symbol panel tab");
    case 9: return tr("Arrows", "symbol panel tab");
    case 10: return tr("Physics", "symbol panel tab");
    case 11: return tr("Fonts", "symbol panel tab");
    }
    Q_UNREACHABLE();
}

QString Texts::colourName(int index)
{
    switch (index) {
    case 0: return tr("Gray", "formula colour");
    case 1: return tr("Brown", "formula colour");
    case 2: return tr("Orange", "formula colour");
    case 3: return tr("Yellow", "formula colour");
    case 4: return tr("Green", "formula colour");
    case 5: return tr("Blue", "formula colour");
    case 6: return tr("Purple", "formula colour");
    case 7: return tr("Pink", "formula colour");
    case 8: return tr("Red", "formula colour");
    }
    Q_UNREACHABLE();
}

QString Texts::withShortcut(const QString &name, const QString &shortcut)
{
    return tr("%1 (%2)", "a name with its shortcut").arg(name, shortcut);
}

QString Texts::coloursOf(const QString &name)
{
    return tr("%1: colors", "a colour button's pointer").arg(name);
}

QString Texts::points(double pt)
{
    return tr("%1 pt", "a size in points").arg(pt);
}

QString Texts::sizeAndPoints(const QString &name, double pt)
{
    return tr("%1 (%2)", "a Chinese size name and its points").arg(name, points(pt));
}

QString Texts::chineseSize(int index)
{
    static const std::array<const char16_t *, 16> names = {u"初号", u"小初", u"一号", u"小一", u"二号", u"小二", u"三号", u"小三",
                                                           u"四号", u"小四", u"五号", u"小五", u"六号", u"小六", u"七号", u"八号"};
    return QString::fromUtf16(names[size_t(index)]);
}

QString Texts::noPreview() { return tr("no preview", "a candidate that draws nothing by itself"); }

QString Texts::matrixSize(int rows, int columns)
{
    return tr("%1 × %2", "a matrix's rows and columns").arg(rows).arg(columns);
}

QString Texts::recognition() { return tr("Recognition"); }
QString Texts::recognizeScreenRegion() { return tr("Recognize a screen region"); }
QString Texts::recognizeFrom() { return tr("Recognize from"); }
QString Texts::screenRegion() { return tr("Screen region"); }
QString Texts::imageFile() { return tr("Image file"); }
QString Texts::clipboardImage() { return tr("Clipboard image"); }
QString Texts::imageFilter() { return tr("Images (*.png *.jpg *.jpeg *.bmp *.webp)", "a file dialog's filter: keep the patterns"); }
QString Texts::noClipboardImage() { return tr("No image on the clipboard"); }
QString Texts::nothingRecognized() { return tr("Nothing recognized"); }
QString Texts::modelsMissing() { return tr("Download the recognition models first"); }
QString Texts::imageUnreadable() { return tr("The image cannot be read"); }
QString Texts::packInvalid() { return tr("This file is not a model pack"); }
QString Texts::downloadDamaged() { return tr("The download is damaged; try again"); }
QString Texts::downloadFailed() { return tr("Download failed"); }
QString Texts::recognitionFailed() { return tr("Recognition failed"); }
QString Texts::settings() { return tr("Settings"); }
QString Texts::general() { return tr("General", "settings section"); }
QString Texts::formulas() { return tr("Formulas", "settings section"); }
QString Texts::addins() { return tr("Add-ins", "settings section"); }
QString Texts::back() { return tr("Back"); }
QString Texts::input() { return tr("Input", "settings section"); }
QString Texts::convertAsTyped() { return tr("Convert as typed"); }
QString Texts::escapes() { return tr("Commands", "alpha typed becomes \\alpha"); }
QString Texts::upright() { return tr("Upright", "units and function names set upright"); }
QString Texts::leaveOnceTyped() { return tr("Leave once typed"); }
QString Texts::superscript() { return tr("Superscript"); }
QString Texts::subscript() { return tr("Subscript"); }
QString Texts::accent() { return tr("Accent"); }
QString Texts::fontCommand() { return tr("Font command"); }
QString Texts::settingsUnreadable() { return tr("The settings file cannot be read"); }
QString Texts::settingNotSaved() { return tr("The setting was not saved"); }
QString Texts::language() { return tr("Language"); }
QString Texts::followSystem() { return tr("System", "a setting that follows the system"); }
QString Texts::languageAfterRestart() { return tr("The language changes when TexType starts again"); }
QString Texts::panelShortcut() { return tr("Formula panel shortcut"); }
QString Texts::pressAKey() { return tr("Press a key with Ctrl, Alt or Shift"); }
QString Texts::keyTaken() { return tr("Another program uses this key"); }
QString Texts::insertAs() { return tr("Insert as"); }
QString Texts::wordEquation() { return tr("Word equation"); }
QString Texts::numberFormat() { return tr("Number format", "equation numbers"); }
QString Texts::mathFont() { return tr("Math font"); }
QString Texts::computerModern() { return tr("Computer Modern"); }
QString Texts::timesNewtx() { return tr("Times (newtx)"); }
QString Texts::chineseFont() { return tr("Chinese font"); }
QString Texts::songti() { return tr("Songti", "a Chinese font"); }
QString Texts::kaiti() { return tr("Kaiti", "a Chinese font"); }
QString Texts::heiti() { return tr("Heiti", "a Chinese font"); }
QString Texts::pingfang() { return tr("PingFang", "a Chinese font"); }
QString Texts::mathTypeDoubleClick() { return tr("Double-click on MathType opens"); }
QString Texts::models() { return tr("Models", "the recognition models"); }
QString Texts::modelsReady() { return tr("installed"); }
QString Texts::modelsDamaged() { return tr("damaged"); }
QString Texts::modelsNotInstalled() { return tr("not installed"); }
QString Texts::modelsInstalled() { return tr("Models installed"); }
QString Texts::download() { return tr("Download"); }
QString Texts::cancelDownload() { return tr("Cancel download"); }
QString Texts::installFromFile() { return tr("Install from file"); }
QString Texts::packFilter() { return tr("Model packs (*.zip)", "a file dialog's filter: keep the pattern"); }
QString Texts::remove() { return tr("Remove"); }
QString Texts::recognizedNumbers() { return tr("Equation numbers", "of recognized formulas"); }
QString Texts::keep() { return tr("Keep"); }
QString Texts::leaveOut() { return tr("Leave out"); }
QString Texts::repair() { return tr("Repair"); }
QString Texts::repaired(const QString &host) { return tr("Repaired; restart %1", "the host whose add-in was repaired").arg(host); }
QString Texts::repairFailed() { return tr("Repair failed"); }
QString Texts::registered() { return tr("registered"); }
QString Texts::notRegistered() { return tr("not registered"); }
QString Texts::notLoaded() { return tr("registered, not loaded at start"); }
QString Texts::mathType() { return QStringLiteral("MathType"); }
QString Texts::productName() { return QGuiApplication::applicationDisplayName(); }
// each language by its own name
QString Texts::chineseName() { return QStringLiteral("中文"); }
QString Texts::englishName() { return QStringLiteral("English"); }

QString Texts::withDetail(const QString &text, const QString &detail)
{
    return detail.isEmpty() ? text : tr("%1: %2", "a message and its detail").arg(text, detail);
}

QString Texts::numberSample(const QString &format)
{
    // MathType's notation: #C, #S and #E followed by the number 1 in the counter's style (1, I, i, A or a)
    static const QRegularExpression counter(QStringLiteral("#[CSE]([1IiAa])"));
    return QString(format).replace(counter, QStringLiteral("\\1"));
}

QString Texts::downloadProgress(int model, int count, qint64 done, qint64 total)
{
    const auto mb = [](qint64 bytes) { return QString::number(double(bytes) / 1e6, 'f', 1); };
    if (total <= 0) return tr("Downloading model %1 of %2", "the recognition models").arg(model).arg(count);
    return tr("Downloading model %1 of %2: %3 of %4 MB", "the recognition models").arg(model).arg(count).arg(mb(done), mb(total));
}

QString Texts::hostName(const QString &host)
{
    if (host == QStringLiteral("WpsWriter")) return tr("WPS Writer");
    if (host == QStringLiteral("WpsPresentation")) return tr("WPS Presentation");
    return host; // Word, PowerPoint
}

QString Texts::wpsTickOnce()
{
    return tr("Before the first use, tick %1 (WPS) under COM add-ins in WPS Writer and in WPS Presentation")
        .arg(productName());
}
