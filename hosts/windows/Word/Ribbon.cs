using System;
using System.Xml.Linq;
using TexType.Shared;

namespace TexType.Word;

/// <summary>
/// The TexType tab: inline equation, display equation, edit equation, the format new equations are inserted in (a menu
/// whose label shows the current one); numbering (a numbered display equation, update numbers); the conversions
/// between Word equations and MathType (one menu), and LaTeX both ways: LaTeX in the text to equations and equations to
/// LaTeX text (one menu). Each conversion menu acts on the selection or the whole document. WPS Writer gets its own
/// variant: WPS shows a large button's label on
/// one line unless the button says enableLineBreak (Word's schema does not allow it), it draws only its own icons for
/// editing an equation, captions, cross-references and lists (Office's names show "?"), and its own equations are
/// called WPS equations.
/// </summary>
internal static class Ribbon
{
    public const string InlineButton = "InlineEquation";
    public const string DisplayButton = "DisplayEquation";
    public const string EditButton = "EditEquation";
    public const string InsertFormatMenu = "InsertFormat";
    public const string HostFormatToggle = "InsertHostEquation";
    public const string MathTypeToggle = "InsertMathType";
    public const string NumberedButton = "NumberedEquation";
    public const string UpdateNumbersButton = "UpdateNumbers";
    public const string InsertReferenceButton = "InsertReference";
    public const string NumberSelectedButton = "NumberSelected";
    public const string NumberAllButton = "NumberAll";
    public const string RemoveNumbersButton = "RemoveNumbers";
    public const string ChapterBreakButton = "ChapterBreak";
    public const string SectionBreakButton = "SectionBreak";
    private const string NumberFormatPrefix = "NumberFormat.";
    private const string ConvertPrefix = "Convert";
    private const string LatexPrefix = "LatexToEquations";

    private static readonly XNamespace Ui = "http://schemas.microsoft.com/office/2009/07/customui";

    public static string Xml(bool wps) =>
        new XElement(Ui + "customUI",
            new XAttribute("onLoad", nameof(IRibbonCallbacks.OnRibbonLoad)),
            new XElement(Ui + "ribbon",
                new XElement(Ui + "tabs",
                    new XElement(Ui + "tab",
                        new XAttribute("id", "TexTypeTab"),
                        new XAttribute("label", Texts.Caption),
                        new XAttribute("insertAfterMso", "TabHome"),
                        new XElement(Ui + "group",
                            new XAttribute("id", "TexTypeEquations"),
                            new XAttribute("label", Texts.Caption),
                            Button(InlineButton, Texts.InlineEquation, Texts.InlineEquationWps, "EquationScriptGallery", wps),
                            Button(DisplayButton, Texts.DisplayEquation, Texts.DisplayEquationWps, "EquationInsertGallery", wps),
                            Button(EditButton, Texts.EditEquation, Texts.EditEquationWps,
                                wps ? "KSEquationEditor" : "EquationProfessional", wps),
                            new XElement(Ui + "menu",
                                new XAttribute("id", InsertFormatMenu),
                                new XAttribute("getLabel", nameof(IRibbonCallbacks.GetLabel)),
                                Toggle(HostFormatToggle, Texts.HostEquationFormat(wps)),
                                Toggle(MathTypeToggle, Texts.MathTypeFormat))),
                        new XElement(Ui + "group",
                            new XAttribute("id", "TexTypeNumbering"),
                            new XAttribute("label", Texts.Numbering),
                            Button(NumberedButton, Texts.NumberedEquation, Texts.NumberedEquationWps,
                                wps ? "insert_caption_kd" : "CaptionInsert", wps),
                            Button(InsertReferenceButton, Texts.InsertReference, Texts.InsertReferenceWps,
                                wps ? "cross_reference_kd" : "CrossReferenceInsert", wps),
                            Button(UpdateNumbersButton, Texts.UpdateNumbers, Texts.UpdateNumbersWps, "RefreshAll", wps),
                            new XElement(Ui + "menu",
                                new XAttribute("id", "NumberMenu"),
                                new XAttribute("label", Texts.Numbering),
                                new XAttribute("size", "large"),
                                new XAttribute("imageMso", wps ? "list_ordered_number_kd" : "NumberingGallery"),
                                Item(NumberSelectedButton, Texts.NumberSelected),
                                Item(NumberAllButton, Texts.NumberAll),
                                Item(RemoveNumbersButton, Texts.RemoveNumbers),
                                new XElement(Ui + "menuSeparator", new XAttribute("id", "NumberFormatTitle"), new XAttribute("title", Texts.NumberFormatTitle)),
                                NumberFormatToggles(),
                                new XElement(Ui + "menuSeparator", new XAttribute("id", "BreaksTitle"), new XAttribute("title", Texts.BreaksTitle)),
                                Item(ChapterBreakButton, Texts.ChapterBreak),
                                Item(SectionBreakButton, Texts.SectionBreak))),
                        new XElement(Ui + "group",
                            new XAttribute("id", "TexTypeConversions"),
                            new XAttribute("label", Texts.Convert),
                            new XElement(Ui + "menu",
                                new XAttribute("id", "ConvertMenu"),
                                new XAttribute("label", Texts.Convert),
                                new XAttribute("size", "large"),
                                new XAttribute("imageMso", "EquationLinearFormat"),
                                ConvertItems(wholeDocument: false, wps),
                                ConvertItems(wholeDocument: true, wps)),
                            new XElement(Ui + "menu",
                                new XAttribute("id", "LatexMenu"),
                                new XAttribute("label", Texts.Latex),
                                new XAttribute("size", "large"),
                                new XAttribute("imageMso", wps ? "EquationTransferLaTex" : "EquationNormalText"),
                                LatexItems(wholeDocument: false),
                                LatexItems(wholeDocument: true)))))))
            .ToString(SaveOptions.DisableFormatting);

    /// <summary>The conversion a menu item stands for: its target and whether it is for the whole document.</summary>
    public static (ConvertTarget Target, bool WholeDocument)? ConversionOf(string controlId)
    {
        if (!controlId.StartsWith(ConvertPrefix, StringComparison.Ordinal)) return null;
        var parts = controlId.Substring(ConvertPrefix.Length).Split('.');
        return parts.Length == 2 && Enum.TryParse<ConvertTarget>(parts[1], out var target)
            ? (target, parts[0] == Document)
            : null;
    }

    /// <summary>Whether a LaTeX menu item turns LaTeX into equations, and for the whole document; null for other controls.</summary>
    public static bool? LatexToEquationsOf(string controlId) => controlId switch
    {
        LatexPrefix + Selection => false,
        LatexPrefix + Document => true,
        _ => null,
    };

    private const string Selection = "Selection";
    private const string Document = "Document";

    private static XElement[] ConvertItems(bool wholeDocument, bool wps) =>
    [
        Title(ConvertPrefix, wholeDocument),
        Item(ConvertId(ConvertTarget.WordEquation, wholeDocument), Texts.ToHostEquation(wps, wholeDocument)),
        Item(ConvertId(ConvertTarget.MathType, wholeDocument), Texts.ToMathType(wholeDocument)),
    ];

    private static XElement[] LatexItems(bool wholeDocument) =>
    [
        Title(LatexPrefix, wholeDocument),
        Item(LatexPrefix + Scope(wholeDocument), Texts.LatexToEquations(wholeDocument)),
        Item(ConvertId(ConvertTarget.Latex, wholeDocument), Texts.EquationsToLatex(wholeDocument)),
    ];

    private static string Scope(bool wholeDocument) => wholeDocument ? Document : Selection;

    private static string ConvertId(ConvertTarget target, bool wholeDocument) =>
        $"{ConvertPrefix}{Scope(wholeDocument)}.{target}";

    private static XElement Title(string menu, bool wholeDocument) =>
        new(Ui + "menuSeparator",
            new XAttribute("id", $"{menu}{Scope(wholeDocument)}Title"),
            new XAttribute("title", wholeDocument ? Texts.WholeDocument : Texts.Selection));

    private static XElement Item(string id, string label) =>
        new(Ui + "button",
            new XAttribute("id", id),
            new XAttribute("label", label),
            new XAttribute("onAction", nameof(IRibbonCallbacks.OnAction)));

    /// <summary>The number format a toggle of the numbering menu stands for.</summary>
    public static NumberFormat? NumberFormatOf(string controlId) =>
        controlId.StartsWith(NumberFormatPrefix, StringComparison.Ordinal)
        && Enum.TryParse<NumberFormat>(controlId.Substring(NumberFormatPrefix.Length), out var format)
            ? format
            : null;

    private static XElement[] NumberFormatToggles() =>
    [
        Toggle(NumberFormatPrefix + NumberFormat.Continuous, "(1)"),
        Toggle(NumberFormatPrefix + NumberFormat.ChapterDot, "(1.1)"),
        Toggle(NumberFormatPrefix + NumberFormat.ChapterDash, "(1-1)"),
        Toggle(NumberFormatPrefix + NumberFormat.SectionDot, "(1.1.1)"),
        Toggle(NumberFormatPrefix + NumberFormat.SectionDash, "(1.1-1)"),
    ];

    /// <summary>The menu's label: the format new equations are inserted in.</summary>
    public static string InsertFormatLabel(EquationFormat format, bool wps) =>
        Texts.InsertAs(format == EquationFormat.MathType ? Texts.MathTypeFormat : Texts.HostEquationFormat(wps));

    /// <summary>The format a toggle in the menu stands for.</summary>
    public static EquationFormat? FormatOf(string controlId) => controlId switch
    {
        HostFormatToggle => EquationFormat.WordEquation,
        MathTypeToggle => EquationFormat.MathType,
        _ => null,
    };

    private static XElement Button(string id, string label, string wpsLabel, string image, bool wps) =>
        new(Ui + "button",
            new XAttribute("id", id),
            new XAttribute("label", wps ? wpsLabel : label),
            new XAttribute("screentip", label),
            new XAttribute("size", "large"),
            new XAttribute("imageMso", image),
            wps ? new XAttribute("enableLineBreak", "true") : null,
            new XAttribute("onAction", nameof(IRibbonCallbacks.OnAction)));

    private static XElement Toggle(string id, string label) =>
        new(Ui + "toggleButton",
            new XAttribute("id", id),
            new XAttribute("label", label),
            new XAttribute("getPressed", nameof(IRibbonCallbacks.GetPressed)),
            new XAttribute("onAction", nameof(IRibbonCallbacks.OnToggle)));
}
