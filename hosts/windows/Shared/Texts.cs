using System;
using System.Globalization;

namespace TexType.Shared;

/// <summary>The add-ins' texts: Chinese when Windows shows Chinese, English otherwise.</summary>
public static class Texts
{
    private static readonly bool Chinese =
        CultureInfo.CurrentUICulture.Name.StartsWith("zh", StringComparison.OrdinalIgnoreCase);

    private static string Pick(string chinese, string english) => Chinese ? chinese : english;

    public static string Caption => "TexType";

    // Ribbon. A "\n" is where WPS breaks a large button's label (Word wraps by itself).
    public static string InlineEquation => Pick("行内公式", "Inline Equation");
    public static string DisplayEquation => Pick("行间公式", "Display Equation");
    public static string EditEquation => Pick("编辑公式", "Edit Equation");
    public static string InlineEquationWps => Pick("行内\n公式", "Inline \nEquation");
    public static string DisplayEquationWps => Pick("行间\n公式", "Display \nEquation");
    public static string EditEquationWps => Pick("编辑\n公式", "Edit \nEquation");
    public static string InsertAs(string format) => Pick($"插入为：{format}", $"Insert as: {format}");
    public static string HostEquationFormat(bool wps) => wps ? Pick("WPS 公式", "WPS Equation") : Pick("Word 公式", "Word Equation");
    public static string MathTypeFormat => "MathType";
    public static string Convert => Pick("转换", "Convert");
    public static string Selection => Pick("所选内容", "Selection");
    public static string WholeDocument => Pick("全文", "Whole Document");
    public static string ToHostEquation(bool wps, bool all) => To(HostEquationFormat(wps), all);
    public static string ToMathType(bool all) => To("MathType", all);
    private static string To(string target, bool all) =>
        all ? Pick($"全部转为 {target}", $"All to {target}") : Pick($"转为 {target}", $"To {target}");
    public static string Latex => "LaTeX";
    public static string LatexToEquations(bool all) =>
        all ? Pick("全部 LaTeX 转公式", "All LaTeX to Equations") : Pick("LaTeX 转公式", "LaTeX to Equations");
    public static string EquationsToLatex(bool all) =>
        all ? Pick("全部公式转 LaTeX", "All Equations to LaTeX") : Pick("公式转 LaTeX", "Equations to LaTeX");

    // Undo list entries.
    public static string UndoInsertEquation => Pick("插入公式", "Insert Equation");
    public static string UndoEditEquation => Pick("编辑公式", "Edit Equation");
    public static string UndoConvert => Pick("转换公式", "Convert Equations");
    public static string UndoLatexToEquations => Pick("LaTeX 转公式", "LaTeX to Equations");

    // Messages.
    public static string AppNotRunning => Pick("TexType 没有运行，请先启动 TexType。", "TexType is not running. Start TexType first.");
    public static string AppClosedConnection => Pick("TexType 关闭了连接。", "TexType closed the connection.");
    public static string MessageTooLarge => Pick("公式太大，无法交给 TexType 编辑。", "The equation is too large for TexType to edit.");
    public static string NoEquationSelected => Pick("请先选中一个公式。", "Select an equation first.");
    public static string SelectOneEquation => Pick("所选内容不是一个公式，请只选中一个公式。", "The selection is not one equation. Select one equation.");
    public static string EquationChanged => Pick("公式在编辑期间被删除或修改，未写入。", "The equation was removed or changed while it was being edited; nothing was written.");
    public static string NoTextSize => Pick("无法读取插入位置的字号。", "The text size at the insertion point cannot be read.");
    public static string NoEquationCreated => Pick("Word 没有生成公式。", "Word did not create the equation.");
    public static string NoObjectCreated => Pick("Word 没有插入 MathType 公式。", "Word did not insert the MathType equation.");
    public static string SelectContentFirst => Pick("请先选中要转换的内容。", "Select what to convert first.");
    public static string ConvertDocumentQuestion => Pick("转换全文所有公式？", "Convert every equation of the document?");
    public static string LatexDocumentQuestion => Pick("把全文的 LaTeX 代码转为公式？", "Turn all LaTeX code in the document into equations?");
    public static string NothingToConvert => Pick("没有需要转换的公式。", "There is no equation to convert.");
    public static string NoLatexFound => Pick("没有找到 LaTeX 代码。", "No LaTeX code was found.");
    public static string ConvertedCount(int count) => Pick($"已转换 {count} 个公式。", $"{count} equation(s) converted.");
    public static string BatchStopped => Pick("一个公式无法恢复原样，已停止，其余公式没有处理（撤销可还原全部）。", "A formula could not be put back as it was, so the rest were not processed (Undo restores everything).");
    public static string NotConverted(int count) => Pick($"{count} 个公式没有转换：", $"{count} equation(s) not converted:");
    public static string Failed(string reason) => Pick($"TexType：{reason}", $"TexType: {reason}");
}
