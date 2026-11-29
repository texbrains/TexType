using System;
using System.Xml.Linq;
using TexType.Shared;

namespace TexType.Word;

/// <summary>
/// The TexType tab: inline equation, display equation, edit equation, the format new equations are inserted in (a menu
/// whose label shows the current one). WPS Writer gets its own variant: WPS shows a large button's label on one line
/// unless the button says enableLineBreak (Word's schema does not allow it), it has its own icon for editing
/// an equation, and its own equations are called WPS equations.
/// </summary>
internal static class Ribbon
{
    public const string InlineButton = "InlineEquation";
    public const string DisplayButton = "DisplayEquation";
    public const string EditButton = "EditEquation";
    public const string InsertFormatMenu = "InsertFormat";
    public const string HostFormatToggle = "InsertHostEquation";
    public const string MathTypeToggle = "InsertMathType";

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
                                Toggle(MathTypeToggle, Texts.MathTypeFormat)))))))
            .ToString(SaveOptions.DisableFormatting);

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
