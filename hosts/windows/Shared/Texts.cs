using System;
using System.Globalization;

namespace TexType.Shared;

/// <summary>
/// The add-ins' texts, in the language set in TexType (core/settings, language.rs): Chinese or English, or, while it
/// follows the system (the default, and until the app has answered), Chinese when Windows shows Chinese.
/// </summary>
public static class Texts
{
    private static readonly bool SystemIsChinese =
        CultureInfo.CurrentUICulture.Name.StartsWith("zh", StringComparison.OrdinalIgnoreCase);

    private static volatile bool chinese = SystemIsChinese;

    /// <summary>Shows the texts in <paramref name="language"/> from now on.</summary>
    public static void Follow(Language language) => chinese = language switch
    {
        Language.Zh => true,
        Language.En => false,
        _ => SystemIsChinese,
    };

    private static string Pick(string chinese, string english) => Texts.chinese ? chinese : english;

    public static string Caption => "TexType";

    // Ribbon. A "\n" is where WPS breaks a large button's label (Word wraps by itself).
    public static string FormulaPanel => Pick("公式", "Formula");
    public static string EditEquation => Pick("编辑公式", "Edit Equation");
    public static string EditEquationWps => Pick("编辑\n公式", "Edit \nEquation");
    public static string InsertAs(string format) => Pick($"插入为：{format}", $"Insert as: {format}");
    public static string HostEquationFormat(bool wps) => wps ? Pick("WPS 公式", "WPS Equation") : Pick("Word 公式", "Word Equation");
    public static string MathTypeFormat => "MathType";
    public static string Numbering => Pick("编号", "Numbering");
    public static string NumberedEquation => Pick("编号公式", "Numbered Equation");
    public static string NumberedEquationWps => Pick("编号\n公式", "Numbered \nEquation");
    public static string UpdateNumbers => Pick("更新编号", "Update Numbers");
    public static string UpdateNumbersWps => Pick("更新\n编号", "Update \nNumbers");
    public static string InsertReference => Pick("插入引用", "Insert Reference");
    public static string InsertReferenceWps => Pick("插入\n引用", "Insert \nReference");
    public static string InsertReferenceTitle => Pick("插入公式引用", "Insert Equation Reference");
    public static string NumberColumn => Pick("编号", "Number");
    public static string EquationColumn => Pick("公式", "Equation");
    public static string InsertButton => Pick("插入", "Insert");
    public static string CancelButton => Pick("取消", "Cancel");
    public static string NumberSelected => Pick("为所选行间公式编号", "Number Selected Display Equations");
    public static string NumberAll => Pick("为全文行间公式编号", "Number All Display Equations");
    public static string RemoveNumbers => Pick("删除所选编号", "Remove Selected Numbers");
    public static string NumberFormatTitle => Pick("编号格式", "Number Format");
    public static string CustomNumberFormat => Pick("自定义编号格式…", "Custom Number Format…");
    public static string CustomFormat => Pick("自定义…", "Custom…");
    public static string ChapterCounter => Pick("章", "Chapter");
    public static string SectionCounter => Pick("节", "Section");
    public static string EquationCounter => Pick("序号", "Number");
    public static string NumberPreview(string first, string later) => Pick($"预览：{first}   {later}", $"Preview: {first}   {later}");
    public static string OkButton => Pick("确定", "OK");
    // why a number format cannot be used
    public static string PatternToken => Pick("# 只能写成 #C、#S 或 #E，后接 1、I、i、A 或 a。", "# must be #C, #S or #E followed by 1, I, i, A or a.");
    public static string PatternNeedsEquation => Pick("还缺公式序号 #E。", "The equation number #E is missing.");
    public static string PatternCounterTwice => Pick("章、节、序号各只能用一次。", "Chapter, section and equation number can each be used once.");
    public static string PatternEdgeSpace => Pick("开头和结尾不能是空格。", "The format cannot start or end with a space.");
    public static string PatternCharacter => Pick("不能含有 \\ 或制表符。", "The format cannot contain \\ or a tab.");
    public static string PatternMathTypeShows(string shown) =>
        Pick($"MathType 会把这个格式显示为 {shown}。", $"MathType would show this format as {shown}.");
    // (the commands' names are their undo entries' too)
    public static string AppendixTitle => Pick("附录", "Appendix");
    public static string BeginAppendix => Pick("附录从这里开始", "Begin Appendix Here");
    public static string AppendixFormat => Pick("附录编号格式", "Appendix Number Format");
    public static string CancelAppendix => Pick("取消附录", "Cancel Appendix");
    public static string BreaksTitle => Pick("章节", "Chapters");
    public static string ChapterBreak => Pick("插入章分隔符", "Insert Chapter Break");
    public static string SectionBreak => Pick("插入节分隔符", "Insert Section Break");
    public static string Convert => Pick("转换", "Convert");
    public static string Selection => Pick("所选内容", "Selection");
    public static string WholeDocument => Pick("全文", "Whole Document");
    public static string PresentationEquationFormat(bool wps) =>
        wps ? Pick("WPS 公式", "WPS Equation") : Pick("PowerPoint 公式", "PowerPoint Equation");
    public static string WholePresentation => Pick("整个演示文稿", "Whole Presentation");
    public static string To(string target, bool all) =>
        all ? Pick($"全部转为 {target}", $"All to {target}") : Pick($"转为 {target}", $"To {target}");
    public static string Latex => "LaTeX";
    public static string LatexToEquations(bool all) =>
        all ? Pick("全部 LaTeX 转公式", "All LaTeX to Equations") : Pick("LaTeX 转公式", "LaTeX to Equations");
    public static string EquationsToLatex(bool all) =>
        all ? Pick("全部公式转 LaTeX", "All Equations to LaTeX") : Pick("公式转 LaTeX", "Equations to LaTeX");

    // Undo list entries.
    public static string UndoInsertEquation => Pick("插入公式", "Insert Equation");
    public static string UndoEditEquation => Pick("编辑公式", "Edit Equation");
    public static string UndoInsertNumbered => Pick("插入编号公式", "Insert Numbered Equation");
    public static string UndoUpdateNumbers => Pick("更新编号", "Update Numbers");
    public static string UndoInsertReference => Pick("插入引用", "Insert Reference");
    public static string UndoNumberEquations => Pick("公式编号", "Number Equations");
    public static string UndoRemoveNumbers => Pick("删除编号", "Remove Numbers");
    public static string UndoNumberFormat => Pick("编号格式", "Number Format");
    public static string UndoInsertBreak => Pick("插入分隔符", "Insert Break");
    public static string UndoConvert => Pick("转换公式", "Convert Equations");
    public static string UndoLatexToEquations => Pick("LaTeX 转公式", "LaTeX to Equations");

    // Messages.
    public static string AppNotRunning => Pick("TexType 没有运行，请先启动 TexType。", "TexType is not running. Start TexType first.");
    public static string AppClosedConnection => Pick("TexType 关闭了连接。", "TexType closed the connection.");
    public static string MessageTooLarge => Pick("公式太大，无法交给 TexType 编辑。", "The equation is too large for TexType to edit.");
    public static string NoEquationSelected => Pick("请先选中一个公式。", "Select an equation first.");
    public static string SelectOneEquation => Pick("所选内容不是一个公式，请只选中一个公式。", "The selection is not one equation. Select one equation.");
    public static string ChangedMeanwhile => Pick("公式在处理期间被删除或修改，保持原样。", "The equation was removed or changed while it was being processed; it was left as it is.");
    public static string EquationChanged => Pick("公式在编辑期间被删除或修改，未写入。", "The equation was removed or changed while it was being edited; nothing was written.");
    public static string NoTextSize => Pick("无法读取插入位置的字号。", "The text size at the insertion point cannot be read.");
    public static string NoEquationCreated => Pick("Word 没有生成公式。", "Word did not create the equation.");
    public static string EquationsNotRead => Pick("公式与保存的幻灯片不一致，无法读取。", "The equations do not match the saved slide; they cannot be read.");
    public static string TextChanged => Pick("文字在编辑期间被修改，未写入公式；请重新选择位置。", "The text changed while the editor was open; nothing was written. Choose the place again.");
    public static string NoPresentationEquation => Pick("PowerPoint 没有生成公式。", "PowerPoint did not create the equation.");
    public static string ClipboardHeldBy(string program) => Pick($"剪贴板被 {program} 占用", $"clipboard held by {program}");
    public static string NoSlide => Pick("请先打开一个演示文稿并选中一张幻灯片。", "Open a presentation and select a slide first.");
    public static string ConvertPresentationQuestion => Pick("转换整个演示文稿中的所有公式？", "Convert every formula of the presentation?");
    public static string LatexPresentationQuestion => Pick("把整个演示文稿中的 LaTeX 代码转为公式？", "Turn all LaTeX code in the presentation into formulas?");
    public static string LatexSkippedInGroups(int count) => Pick($"组合中有 {count} 处 LaTeX 代码没有转换。", $"LaTeX in {count} grouped shape(s) was not converted.");
    public static string SkippedInGroups(int count) => Pick($"组合中的 {count} 个公式没有转换。", $"{count} formula(s) in groups were not converted.");
    public static string EquationSharesText => Pick("与文字同在一个文本框中的公式不能转为 MathType 公式（MathType 公式是独立的形状）。", "An equation sharing its text box with text cannot become a MathType equation (a MathType equation is a shape of its own).");
    public static string LatexSharesText => Pick("只有独占一个文本框的 LaTeX 才能转为 MathType 公式。", "Only LaTeX alone in its text box can become a MathType equation.");
    public static string WpsEquationsNotLocated => Pick("无法确定这个文本框中公式的位置（WPS 的文字与其保存内容不一致）。", "The equations in this text box could not be located (WPS's text does not match its saved content).");
    public static string WpsNotSelected => Pick("WPS 没有选中公式要替换的文字，未写入。", "WPS did not select the text the equation replaces; nothing was written.");
    public static string LatexStayedMath => Pick("LaTeX 代码仍在公式中。", "The LaTeX code is still inside an equation.");
    public static string AnimationsNotCopied => Pick("PowerPoint 没有复制公式的全部动画，公式保持原样。", "PowerPoint did not copy every animation of the formula; it was left as it is.");
    public static string LinkedMathType => Pick("链接的 MathType 公式不能编辑。", "A linked MathType equation cannot be edited.");
    public static string RotatedMathType => Pick("旋转或翻转的 MathType 公式不能编辑（PowerPoint 不支持）。", "A rotated or flipped MathType equation cannot be edited (PowerPoint does not support it).");
    public static string NoMathTypeCreated => Pick("PowerPoint 没有插入 MathType 公式。", "PowerPoint did not insert the MathType equation.");
    public static string NoObjectInCell => Pick("表格单元格只能容纳文字和 PowerPoint 公式，不能放入 MathType 公式。", "A table cell holds only text and PowerPoint equations, not MathType equations.");
    public static string NoTableCellInWps => Pick("WPS 演示的表格单元格中不能插入公式。", "WPS Presentation cannot take an equation in a table cell.");
    public static string NoObjectCreated => Pick("Word 没有插入 MathType 公式。", "Word did not insert the MathType equation.");
    public static string SelectContentFirst => Pick("请先选中要转换的内容。", "Select what to convert first.");
    public static string ConvertDocumentQuestion => Pick("转换全文所有公式？", "Convert every equation of the document?");
    public static string LatexDocumentQuestion => Pick("把全文的 LaTeX 代码转为公式？", "Turn all LaTeX code in the document into equations?");
    public static string NothingToConvert => Pick("没有需要转换的公式。", "There is no equation to convert.");
    public static string NoLatexFound => Pick("没有找到 LaTeX 代码。", "No LaTeX code was found.");
    public static string ConvertedCount(int count) => Pick($"已转换 {count} 个公式。", $"{count} equation(s) converted.");
    public static string BatchTakenBack => Pick("WPS 撤回了整个命令，文档没有改动。", "WPS took the whole command back; the document is unchanged.");
    public static string BatchStopped => Pick("一个公式无法恢复原样，已停止，其余公式没有处理（撤销可还原全部）。", "A formula could not be put back as it was, so the rest were not processed (Undo restores everything).");
    public static string Times(int count) => Pick($"（{count} 个）", $" ({count} times)");
    public static string NotConverted(int count) => Pick($"{count} 个公式没有转换：", $"{count} equation(s) not converted:");
    public static string NumberDocumentQuestion => Pick("为全文所有行间公式编号？", "Number every display equation of the document?");
    public static string NoNumberedEquations => Pick("文档中没有带编号的公式。", "The document has no numbered equation.");
    public static string NothingToNumber => Pick("没有需要编号的行间公式。", "There is no display equation to number.");
    public static string NothingNumbered => Pick("所选内容中没有编号。", "The selection holds no numbered equation.");
    public static string SelectEquationsFirst => Pick("请先选中公式。", "Select the equations first.");
    public static string SkippedInTables(int count) => Pick($"表格中的 {count} 个行间公式不编号。", $"{count} display equation(s) in tables are not numbered.");
    public static string NoNumberInTable => Pick("表格中的行间公式不编号。", "Display equations in tables are not numbered.");
    public static string CaretOutsideText => Pick("请先把光标放到正文里（现在在文本框、脚注或页眉页脚里）。", "Put the caret in the document's text first (it is in a text box, a note or a header).");
    public static string NoAppendix => Pick("文档还没有附录。请把光标放在附录的开头，再选“附录从这里开始”。", "The document has no appendix. Put the caret where it begins and choose Begin Appendix Here.");
    public static string AppendixHere => Pick("附录已经从这里开始。", "The appendix begins here already.");
    public static string NumberNotCopied => Pick("编号没有写入：用来复制的编号没有写成。", "The number was not written: the one it is copied from was not.");
    public static string NumbersUpdated => Pick("编号已更新。", "Numbers updated.");
    public static string WpsNumbersRepaired(int count) =>
        Pick($"已为 WPS 修正 Word 写入的 {count} 个公式编号。", $"{count} equation number(s) written by Word corrected for WPS.");
    public static string WpsNumbersNotRepaired =>
        Pick("Word 写入的公式编号没能为 WPS 修正，编号可能显示有误。", "The equation numbers written by Word could not be corrected for WPS; they may show wrongly.");
    public static string Status(string message) => Pick($"TexType：{message}", $"TexType: {message}");
}
