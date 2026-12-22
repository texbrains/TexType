using System;
using System.Globalization;
using System.Linq;
using System.Xml.Linq;
using TexType.Shared;
using static TexType.Shared.RibbonXml;

namespace TexType.Word;

/// <summary>
/// The TexType tab in Word and WPS Writer: the equations group and the conversions group (<see cref="RibbonXml"/>)
/// with numbering between them (a numbered display equation, insert reference, update numbers, and a menu with
/// numbering the selection or the document, removing a number, the main text's number format and the appendix's, each one
/// of five usual ones or the user's own, where the appendix begins, and the chapter / section breaks).
/// WPS draws only its own icons for captions, cross-references and lists.
/// </summary>
internal static class Ribbon
{
    public const string NumberedButton = "NumberedEquation";
    public const string UpdateNumbersButton = "UpdateNumbers";
    public const string InsertReferenceButton = "InsertReference";
    public const string NumberSelectedButton = "NumberSelected";
    public const string NumberAllButton = "NumberAll";
    public const string RemoveNumbersButton = "RemoveNumbers";
    public const string ChapterBreakButton = "ChapterBreak";
    public const string SectionBreakButton = "SectionBreak";
    public const string BeginAppendixButton = "BeginAppendix";
    public const string CancelAppendixButton = "CancelAppendix";
    private const string NumberFormatPrefix = "NumberFormat.";
    private const string AppendixFormatPrefix = "AppendixFormat.";
    private const string Custom = "Custom";

    public static XElement Xml(bool wps) =>
        Tab(EquationsGroup(Texts.HostEquationFormat(wps), wps),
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
                    FormatToggles(appendix: false, Texts.CustomNumberFormat),
                    new XElement(Ui + "menuSeparator", new XAttribute("id", "AppendixTitle"), new XAttribute("title", Texts.AppendixTitle)),
                    Item(BeginAppendixButton, Texts.BeginAppendix),
                    new XElement(Ui + "menu",
                        new XAttribute("id", "AppendixFormatMenu"),
                        new XAttribute("label", Texts.AppendixFormat),
                        FormatToggles(appendix: true, Texts.CustomFormat)),
                    Item(CancelAppendixButton, Texts.CancelAppendix),
                    new XElement(Ui + "menuSeparator", new XAttribute("id", "BreaksTitle"), new XAttribute("title", Texts.BreaksTitle)),
                    Item(ChapterBreakButton, Texts.ChapterBreak),
                    Item(SectionBreakButton, Texts.SectionBreak))),
            ConversionsGroup(Texts.HostEquationFormat(wps), Texts.WholeDocument, wps));

    /// <summary>The five usual formats of the main text, or of the appendix.</summary>
    public static NumberPattern[] Presets(bool appendix) =>
        appendix ? NumberPattern.Presets.Select(format => format.ForAppendix()).ToArray() : NumberPattern.Presets;

    /// <summary>
    /// What a number format toggle stands for: the part of the document, and one of its five usual formats (null: the
    /// user's own). Null for another control.
    /// </summary>
    public static (bool Appendix, NumberPattern? Format)? FormatToggle(string controlId)
    {
        var appendix = controlId.StartsWith(AppendixFormatPrefix, StringComparison.Ordinal);
        if (!appendix && !controlId.StartsWith(NumberFormatPrefix, StringComparison.Ordinal)) return null;
        var which = controlId.Substring((appendix ? AppendixFormatPrefix : NumberFormatPrefix).Length);
        return (appendix, which == Custom ? null : Presets(appendix)[int.Parse(which, CultureInfo.InvariantCulture)]);
    }

    private static XElement[] FormatToggles(bool appendix, string custom)
    {
        var prefix = appendix ? AppendixFormatPrefix : NumberFormatPrefix;
        return Presets(appendix).Select((format, index) => Toggle($"{prefix}{index}", format.Format(1, 1, 1)))
            .Append(Toggle(prefix + Custom, custom)).ToArray();
    }
}
