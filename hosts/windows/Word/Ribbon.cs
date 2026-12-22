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
/// numbering the selection or the document, removing a number, the five usual formats and the user's own, and the chapter
/// / section breaks).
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
    /// <summary>The user's own number format; pressed while the document's is none of the five.</summary>
    public const string CustomFormatToggle = "CustomNumberFormat";
    private const string NumberFormatPrefix = "NumberFormat.";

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
                    NumberFormatToggles(),
                    Toggle(CustomFormatToggle, Texts.CustomNumberFormat),
                    new XElement(Ui + "menuSeparator", new XAttribute("id", "BreaksTitle"), new XAttribute("title", Texts.BreaksTitle)),
                    Item(ChapterBreakButton, Texts.ChapterBreak),
                    Item(SectionBreakButton, Texts.SectionBreak))),
            ConversionsGroup(Texts.HostEquationFormat(wps), Texts.WholeDocument, wps));

    /// <summary>The number format a toggle of the numbering menu stands for (none: another control, or the user's own).</summary>
    public static NumberPattern? NumberFormatOf(string controlId) =>
        controlId.StartsWith(NumberFormatPrefix, StringComparison.Ordinal)
            ? NumberPattern.Presets[int.Parse(controlId.Substring(NumberFormatPrefix.Length), CultureInfo.InvariantCulture)]
            : null;

    private static XElement[] NumberFormatToggles() =>
        NumberPattern.Presets.Select((format, index) => Toggle($"{NumberFormatPrefix}{index}", format.Format(1, 1, 1))).ToArray();
}
