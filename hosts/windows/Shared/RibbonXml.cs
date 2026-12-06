using System;
using System.Linq;
using System.Xml.Linq;

namespace TexType.Shared;

/// <summary>
/// The parts of the TexType tab both add-ins have: the equations group (inline equation, display equation, edit
/// equation, and the format new equations are inserted in: a menu whose label shows the current one) and the
/// conversions group (the conversions between the host's equations and MathType in one menu, LaTeX both ways in the
/// other, each for the selection or the whole document / presentation). WPS gets its own variant: it shows a large
/// button's label on one line unless the button says enableLineBreak (Office's schema does not allow it), it draws only
/// its own icons for some commands (Office's names show "?"), and its own equations are called WPS equations.
/// </summary>
public static class RibbonXml
{
    public const string InlineButton = "InlineEquation";
    public const string DisplayButton = "DisplayEquation";
    public const string ObjectButton = "InsertObjectEquation";
    public const string EditButton = "EditEquation";
    public const string InsertFormatMenu = "InsertFormat";
    public const string HostFormatToggle = "InsertHostEquation";
    public const string MathTypeToggle = "InsertMathType";
    private const string ConvertPrefix = "Convert";
    private const string LatexPrefix = "LatexToEquations";
    private const string Selection = "Selection";
    private const string Whole = "Document";

    public static readonly XNamespace Ui = "http://schemas.microsoft.com/office/2009/07/customui";

    /// <summary>The ribbon: the TexType tab after Home, with <paramref name="groups"/>, its texts in the current language.</summary>
    public static XElement Tab(params XElement[] groups) =>
        new(Ui + "customUI",
            new XAttribute("onLoad", nameof(IRibbonCallbacks.OnRibbonLoad)),
            new XElement(Ui + "ribbon",
                new XElement(Ui + "tabs",
                    new XElement(Ui + "tab",
                        new XAttribute("id", "TexTypeTab"),
                        new XAttribute("label", Texts.Caption),
                        new XAttribute("insertAfterMso", "TabHome"),
                        groups))));

    // each written text, the attribute that asks for it instead, and the callback that answers
    private static readonly (string Text, string Asking, string Callback)[] AskedTexts =
    [
        ("label", "getLabel", nameof(IRibbonCallbacks.GetLabel)),
        ("screentip", "getScreentip", nameof(IRibbonCallbacks.GetScreentip)),
        ("title", "getTitle", nameof(IRibbonCallbacks.GetTitle)),
    ];

    /// <summary>
    /// The ribbon XML as Office gets it: every label, screentip and menu title is asked for (getLabel, getScreentip,
    /// getTitle) instead of written, so the texts follow the language setting once the app has answered and the
    /// ribbon is invalidated (<see cref="SettingsCache.Changed"/>).
    /// </summary>
    public static string Asking(XElement ribbon)
    {
        var copy = new XElement(ribbon);
        foreach (var element in copy.Descendants())
        {
            foreach (var (text, asking, callback) in AskedTexts)
            {
                if (element.Attribute(text) is not { } written) continue;
                written.Remove();
                element.SetAttributeValue(asking, callback);
            }
        }
        return copy.ToString(SaveOptions.DisableFormatting);
    }

    /// <summary>The <paramref name="text"/> ("label", "screentip", "title") of the control <paramref name="id"/> in <paramref name="ribbon"/>.</summary>
    public static string TextOf(XElement ribbon, string id, string text) =>
        ribbon.Descendants().FirstOrDefault(element => (string?)element.Attribute("id") == id)?.Attribute(text)?.Value
            ?? throw new InvalidOperationException($"the ribbon has no {text} for the control {id}");

    /// <summary>
    /// Inline, display, edit, and the "Insert as" menu; <paramref name="hostEquation"/> names the host's equations.
    /// With <paramref name="oneObjectButton"/> (slides: a MathType object is a shape of its own, neither inline nor
    /// display) one insert button stands for both while MathType is the insert format (<see cref="Visible"/>).
    /// </summary>
    public static XElement EquationsGroup(string hostEquation, bool wps, bool oneObjectButton = false) =>
        new(Ui + "group",
            new XAttribute("id", "TexTypeEquations"),
            new XAttribute("label", Texts.Caption),
            Button(InlineButton, Texts.InlineEquation, Texts.InlineEquationWps, "EquationScriptGallery", wps, oneObjectButton),
            Button(DisplayButton, Texts.DisplayEquation, Texts.DisplayEquationWps, "EquationInsertGallery", wps, oneObjectButton),
            oneObjectButton
                ? Button(ObjectButton, Texts.InsertEquation, Texts.InsertEquationWps, "EquationInsertGallery", wps, visibility: true)
                : null,
            Button(EditButton, Texts.EditEquation, Texts.EditEquationWps,
                wps ? "KSEquationEditor" : "EquationProfessional", wps),
            new XElement(Ui + "menu",
                new XAttribute("id", InsertFormatMenu),
                new XAttribute("getLabel", nameof(IRibbonCallbacks.GetLabel)),
                Toggle(HostFormatToggle, hostEquation),
                Toggle(MathTypeToggle, Texts.MathTypeFormat)));

    /// <summary>
    /// The conversion menus; <paramref name="hostEquation"/> names the host's equations, <paramref name="whole"/> the
    /// whole document or presentation.
    /// </summary>
    public static XElement ConversionsGroup(string hostEquation, string whole, bool wps) =>
        new(Ui + "group",
            new XAttribute("id", "TexTypeConversions"),
            new XAttribute("label", Texts.Convert),
            new XElement(Ui + "menu",
                new XAttribute("id", "ConvertMenu"),
                new XAttribute("label", Texts.Convert),
                new XAttribute("size", "large"),
                new XAttribute("imageMso", "EquationLinearFormat"),
                ConvertItems(hostEquation, wholeScope: false, whole),
                ConvertItems(hostEquation, wholeScope: true, whole)),
            new XElement(Ui + "menu",
                new XAttribute("id", "LatexMenu"),
                new XAttribute("label", Texts.Latex),
                new XAttribute("size", "large"),
                new XAttribute("imageMso", wps ? "EquationTransferLaTex" : "EquationNormalText"),
                LatexItems(wholeScope: false, whole),
                LatexItems(wholeScope: true, whole)));

    /// <summary>The conversion a menu item stands for: its target and whether it is for the whole document or presentation.</summary>
    public static (ConvertTarget Target, bool Whole)? ConversionOf(string controlId)
    {
        if (!controlId.StartsWith(ConvertPrefix, StringComparison.Ordinal)) return null;
        var parts = controlId.Substring(ConvertPrefix.Length).Split('.');
        return parts.Length == 2 && Enum.TryParse<ConvertTarget>(parts[1], out var target)
            ? (target, parts[0] == Whole)
            : null;
    }

    /// <summary>Whether a LaTeX menu item turns LaTeX into equations, and for the whole document or presentation; null for other controls.</summary>
    public static bool? LatexToEquationsOf(string controlId) => controlId switch
    {
        LatexPrefix + Selection => false,
        LatexPrefix + Whole => true,
        _ => null,
    };

    /// <summary>The "Insert as" menu's label: the format new equations are inserted in.</summary>
    public static string InsertFormatLabel(EquationFormat format, string hostEquation) =>
        Texts.InsertAs(format == EquationFormat.MathType ? Texts.MathTypeFormat : hostEquation);

    /// <summary>Whether a control shows while <paramref name="format"/> is the insert format (the one object button or the two others).</summary>
    public static bool Visible(string controlId, EquationFormat format) => controlId switch
    {
        ObjectButton => format == EquationFormat.MathType,
        InlineButton or DisplayButton => format != EquationFormat.MathType,
        _ => true,
    };

    /// <summary>The format a toggle of the "Insert as" menu stands for.</summary>
    public static EquationFormat? FormatOf(string controlId) => controlId switch
    {
        HostFormatToggle => EquationFormat.WordEquation,
        MathTypeToggle => EquationFormat.MathType,
        _ => null,
    };

    private static XElement[] ConvertItems(string hostEquation, bool wholeScope, string whole) =>
    [
        Title(ConvertPrefix, wholeScope, whole),
        Item(ConvertId(ConvertTarget.WordEquation, wholeScope), Texts.To(hostEquation, wholeScope)),
        Item(ConvertId(ConvertTarget.MathType, wholeScope), Texts.To(Texts.MathTypeFormat, wholeScope)),
    ];

    private static XElement[] LatexItems(bool wholeScope, string whole) =>
    [
        Title(LatexPrefix, wholeScope, whole),
        Item(LatexPrefix + Scope(wholeScope), Texts.LatexToEquations(wholeScope)),
        Item(ConvertId(ConvertTarget.Latex, wholeScope), Texts.EquationsToLatex(wholeScope)),
    ];

    private static string Scope(bool wholeScope) => wholeScope ? Whole : Selection;

    private static string ConvertId(ConvertTarget target, bool wholeScope) =>
        $"{ConvertPrefix}{Scope(wholeScope)}.{target}";

    private static XElement Title(string menu, bool wholeScope, string whole) =>
        new(Ui + "menuSeparator",
            new XAttribute("id", $"{menu}{Scope(wholeScope)}Title"),
            new XAttribute("title", wholeScope ? whole : Texts.Selection));

    /// <summary>A menu item.</summary>
    public static XElement Item(string id, string label) =>
        new(Ui + "button",
            new XAttribute("id", id),
            new XAttribute("label", label),
            new XAttribute("onAction", nameof(IRibbonCallbacks.OnAction)));

    /// <summary>
    /// A large button; WPS shows <paramref name="wpsLabel"/>, broken where it has "\n"; with
    /// <paramref name="visibility"/> it asks whether to show (<see cref="IRibbonCallbacks.GetVisible"/>).
    /// </summary>
    public static XElement Button(string id, string label, string wpsLabel, string image, bool wps, bool visibility = false) =>
        new(Ui + "button",
            new XAttribute("id", id),
            new XAttribute("label", wps ? wpsLabel : label),
            new XAttribute("screentip", label),
            new XAttribute("size", "large"),
            new XAttribute("imageMso", image),
            wps ? new XAttribute("enableLineBreak", "true") : null,
            visibility ? new XAttribute("getVisible", nameof(IRibbonCallbacks.GetVisible)) : null,
            new XAttribute("onAction", nameof(IRibbonCallbacks.OnAction)));

    /// <summary>A toggle in a menu.</summary>
    public static XElement Toggle(string id, string label) =>
        new(Ui + "toggleButton",
            new XAttribute("id", id),
            new XAttribute("label", label),
            new XAttribute("getPressed", nameof(IRibbonCallbacks.GetPressed)),
            new XAttribute("onAction", nameof(IRibbonCallbacks.OnToggle)));
}
