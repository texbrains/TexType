#include "texts.h"

#include <array>

QString Texts::insert() { return tr("Insert"); }
QString Texts::update() { return tr("Update"); }
QString Texts::cancel() { return tr("Cancel"); }
QString Texts::insertAndClose() { return tr("Insert and close"); }
QString Texts::cancelAndInsert() { return tr("Cancel and insert"); }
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
QString Texts::size() { return tr("Size"); }
QString Texts::formulaFontSize() { return tr("Formula font size"); }
QString Texts::chineseSizes() { return tr("Chinese sizes"); }
QString Texts::pointSizes() { return tr("Point sizes"); }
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
    case 5: return tr("Greek", "symbol panel tab");
    case 6: return tr("Arrows", "symbol panel tab");
    case 7: return tr("Physics", "symbol panel tab");
    case 8: return tr("Sets & Logic", "symbol panel tab");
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
