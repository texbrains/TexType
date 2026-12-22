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
    static QString shapeAndInsert();
    static QString shapeOfNewFormula();
    static QString inlineMark();
    static QString displayMark();
    static QString numberedMark();
    static QString numbering();
    static QString closePanel();
    static QString formulaPanel();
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

    static QString recognition();
    static QString recognizeScreenRegion();
    static QString recognizeFrom();
    static QString screenRegion();
    static QString imageFile();
    static QString clipboardImage();
    static QString imageFilter();
    static QString noClipboardImage();
    static QString nothingRecognized();
    static QString modelsMissing();
    static QString imageUnreadable();
    static QString packInvalid();
    static QString downloadDamaged();
    static QString downloadFailed();
    static QString recognitionFailed();
    static QString settings();
    static QString general();
    static QString formulas();
    static QString addins();
    static QString back();
    static QString input();
    static QString convertAsTyped();
    static QString escapes();
    static QString upright();
    static QString leaveOnceTyped();
    static QString superscript();
    static QString subscript();
    static QString accent();
    static QString fontCommand();
    static QString settingsUnreadable();
    static QString settingNotSaved();
    static QString language();
    static QString followSystem();
    static QString languageAfterRestart();
    static QString panelShortcut();
    static QString pressAKey();
    static QString keyTaken();
    static QString insertAs();
    static QString wordEquation();
    static QString numberFormat();
    static QString mathFont();
    static QString computerModern();
    static QString timesNewtx();
    static QString chineseFont();
    static QString songti();
    static QString kaiti();
    static QString heiti();
    static QString pingfang();
    static QString mathTypeDoubleClick();
    static QString models();
    static QString modelsReady();
    static QString modelsDamaged();
    static QString modelsNotInstalled();
    static QString modelsInstalled();
    static QString download();
    static QString cancelDownload();
    static QString installFromFile();
    static QString packFilter();
    static QString remove();
    static QString recognizedNumbers();
    static QString keep();
    static QString leaveOut();
    static QString repair();
    static QString repaired(const QString &host);
    static QString repairFailed();
    static QString registered();
    static QString notRegistered();
    static QString notLoaded();
    static QString mathType();
    static QString productName();
    static QString chineseName();
    static QString englishName();
    // A message with its detail: "Download failed: ...".
    static QString withDetail(const QString &text, const QString &detail);
    // The first number in an equation number format (the settings file's numberPattern): (1.1) for "(#C1.#E1)".
    static QString numberSample(const QString &format);
    // The download's progress: model `model` of `count`, megabytes so far of its total (0: unknown).
    static QString downloadProgress(int model, int count, qint64 done, qint64 total);
    // An add-in by its app ("Word", "PowerPoint") and Office's bitness.
    // a host as the add-ins' state names it ("Word", "PowerPoint", "WpsWriter", "WpsPresentation")
    static QString hostName(const QString &host);
    static QString wpsTickOnce();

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
