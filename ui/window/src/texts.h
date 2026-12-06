// Every text the windows show: written in English here, each through tr(), and translated in
// translations/window_zh_CN.ts (Qt Linguist). No other file calls tr() or writes a visible text
// (tools/check-structure.mjs). The wording follows today's editor until it is removed.
#pragma once

#include <QCoreApplication>
#include <QString>

class Texts {
    Q_DECLARE_TR_FUNCTIONS(Texts)

public:
    static QString insert();
    static QString update();
    static QString cancel();
    static QString insertAndClose();
    static QString cancelAndInsert();
    static QString enterAFormula();
    static QString copy();
    static QString copied();
    static QString enterAFormulaToCopy();
    static QString openMainWindow();
    static QString quit();
    static QString undo();
    static QString redo();
    static QString undoAndRedo();
    static QString layout();
    static QString editLayout();
    static QString defaultLayout();
    static QString removedModules();
    static QString reset();
    static QString resize();
    static QString resizePanel();
    static QString size();
    static QString formulaFontSize();
    static QString chineseSizes();
    static QString pointSizes();
    static QString alignment();
    static QString alignLeft();
    static QString centre();
    static QString alignRight();
    static QString formatting();
    static QString formulaFormatting();
    static QString bold();
    static QString italic();
    static QString boldMode();
    static QString italicMode();
    static QString fontColour();
    static QString backgroundColour();
    static QString automatic();
    static QString otherColour();
    static QString formula();
    static QString formulaToolbar();
    static QString symbolsAndTemplates();
    static QString formulaCategories();
    static QString formulaTemplates();
    static QString latexSource();
    static QString showLatexSource();
    static QString hideLatexSource();
    static QString unclosedLatex();
    static QString incompleteEnvironment();
    static QString incompleteWrapper();
    static QString unvalidatedPreview();
    static QString matrix();
    static QString insertMatrix();
    static QString matrixBorder();
    static QString matrixRowsAndColumns();

    // The symbol panel's tabs, in their order (0 to 8).
    static QString tab(int index);
    // The formula colours' names, in the order of palette::formulaColours (0 to 8).
    static QString colourName(int index);
    // A name with its shortcut: "Undo (Ctrl+Z)".
    static QString withShortcut(const QString &name, const QString &shortcut);
    // A colour button's pointer: "Font color: colors".
    static QString coloursOf(const QString &name);
    // A size in points: "12 pt".
    static QString points(double pt);
    // A Chinese size name with its points: "小四 (12 pt)".
    static QString sizeAndPoints(const QString &name, double pt);
    // The Chinese size names Word lists (0 初号 to 15 八号), the same in every language.
    static QString chineseSize(int index);
    // A matrix's size: "2 × 3".
    static QString matrixSize(int rows, int columns);
    // in a candidate's cell, for a command that draws nothing by itself
    static QString noPreview();
};
