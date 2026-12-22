using System;
using System.Collections.Generic;
using System.Linq;
using Microsoft.Office.Interop.Word;
using TexType.Shared;
using WordApplication = Microsoft.Office.Interop.Word.Application;

namespace TexType.Word;

/// <summary>
/// An equation in the document the panel edits: its export goes to the app, and the answer replaces it in place, keeps
/// its type and stays selected. A numbered equation keeps its number: the app numbers the edited formula in the same
/// series and the document's format, and the number's fields are updated in the same undo entry.
/// </summary>
internal sealed class ExistingEquation : IEquationEdit
{
    private readonly WordApplication word;
    // The equation's range; Word moves it along with edits elsewhere while the app makes the formula.
    private readonly Range range;
    private readonly bool display;
    // the format its number is written in again (null: it has none)
    private readonly NumberPattern? numberFormat;

    private ExistingEquation(WordApplication word, Range range, bool display, NumberPattern? numberFormat, EditEquation request)
    {
        this.word = word;
        this.range = range;
        this.display = display;
        this.numberFormat = numberFormat;
        Request = request;
    }

    public EditEquation Request { get; }

    /// <summary>
    /// The equation <paramref name="selection"/> is in, or null when it is in none; a caret at an equation's start or
    /// end is in it where <paramref name="atEdge"/> says so (<see cref="EquationLocator.AtCaret"/>).
    /// <paramref name="numberFormat"/> is the format of a document that has none.
    /// </summary>
    public static ExistingEquation? At(WordApplication word, Selection selection, NumberPattern numberFormat, Func<bool> atEdge)
    {
        var selected = selection.Range;
        OMath? math = null;
        Range? range = null;
        try
        {
            math = selected.Start == selected.End ? EquationLocator.AtCaret(selected, atEdge) : EquationLocator.Containing(selected);
            if (math is null) return null;
            range = math.Range;
            var display = math.Type == WdOMathType.wdOMathDisplay;
            var number = Numbering(range, numberFormat);
            var request = new EditEquation(
                EquationXml.ForApp(Export(range)), EquationFormat.WordEquation, display,
                number is { } numbered ? new EquationNumbering(numbered.Series, numbered.Format.Parts) : null,
                EquationLayout.MathFont(range),
                EquationLayout.EquationSize(range));
            var equation = new ExistingEquation(word, range, display, number?.Format, request);
            range = null;
            return equation;
        }
        finally
        {
            ComObjects.Release(range);
            ComObjects.Release(math);
            ComObjects.Release(selected);
        }
    }

    public void Apply(Formula formula)
    {
        if (formula is not WordEquationFormula)
            throw new ProtocolException($"the app answered a Word equation edit with a {formula.GetType().Name}");
        EnsureStillThere();
        var marks = numberFormat is null ? NumberMarks.None : EquationReferences.MarksOnEquation(range, () => Request.WordOpenXml!);
        Action<Range>? updateNumber = numberFormat is null ? null : written =>
        {
            var document = written.Document;
            try
            {
                // WPS left other equations' numbers wrong after rewriting one (12.1.0.29690: the next chapter's
                // number on an equation of chapter 1); an update of every number puts them right
                if (OfficeHost.IsWps) NumberUpdate.Numbers(document);
                else NumberUpdate.Fields(written);
                EquationReferences.Rewrite(document,
                    EquationReferences.Rebind(document, marks, written, mathType: false, NumberFrame.Of(numberFormat)));
            }
            finally
            {
                ComObjects.Release(document);
            }
        };
        FormulaWriter.WriteOne(word, Texts.UndoEditEquation, range, WriteItem.Of(formula),
            new Placement(display ? Shape.Display : Shape.Inline, caret: display ? CaretPlace.AfterDisplay : CaretPlace.AfterFormula),
            after: updateNumber);
    }

    // A numbered equation's series and the number format of its place (the user's when the document has none); none for an
    // equation without a number.
    private static (string Series, NumberPattern Format)? Numbering(Range equation, NumberPattern fallback)
    {
        if (!(equation.Text ?? string.Empty).Contains("#") || DocumentNumbering.SeriesIn(equation) is not { } series) return null;
        var document = equation.Document;
        try { return (series, NumberFormats.Of(document, fallback).At(equation)); }
        finally { ComObjects.Release(document); }
    }

    public void Dispose() => ComObjects.Release(range);

    /// <summary>
    /// A package holding the equation alone. Word exports an equation inside a hyperlink as plain text unless its whole
    /// paragraph is exported (Word 16, measured: a range one character wider does not always do), so there the
    /// equation is taken out of its paragraph's export. Word now and then exports an equation's range as an empty
    /// paragraph (Word 16: one of sixty display equations numbered in a document that had seen long conversions); that
    /// equation, too, is taken out of its paragraph's export.
    /// </summary>
    public static string Export(Range equation)
    {
        var links = equation.Hyperlinks;
        try
        {
            if (links.Count == 0)
            {
                var export = equation.WordOpenXML;
                if (EquationXml.MainBody(EquationXml.ParsePackage(export)).Descendants(EquationXml.M + "oMath").Any())
                    return export;
            }
        }
        finally
        {
            ComObjects.Release(links);
        }
        var paragraph = RangeQueries.ParagraphOf(equation);
        try
        {
            var package = EquationXml.ParsePackage(paragraph.WordOpenXML);
            var alone = EquationXml.EquationAt(package, EquationsBefore(paragraph, equation));
            return EquationXml.Write(EquationXml.SingleEquationPackage(alone, null));
        }
        finally
        {
            ComObjects.Release(paragraph);
        }
    }

    // How many equations of the paragraph come before the equation (as m:oMath elements of its export: Word also lists
    // the rows of a matrix and other nested math zones, which are not counted).
    private static int EquationsBefore(Range paragraph, Range equation)
    {
        var maths = paragraph.OMaths;
        try
        {
            var zones = new List<(int Start, int End)>();
            for (var i = 1; i <= maths.Count; i++)
            {
                var math = maths[i];
                var range = math.Range;
                zones.Add((range.Start, range.End));
                ComObjects.Release(range);
                ComObjects.Release(math);
            }
            return zones.Count(zone => zone.Start < equation.Start
                && !zones.Any(other => other != zone && other.Start <= zone.Start && zone.End <= other.End));
        }
        finally
        {
            ComObjects.Release(maths);
        }
    }

    // The range must still be exactly one equation: the user may have deleted or retyped it meanwhile.
    private void EnsureStillThere()
    {
        if (range.Start == range.End) throw new InvalidOperationException(Texts.EquationChanged);
        var math = EquationLocator.Containing(range) ?? throw new InvalidOperationException(Texts.EquationChanged);
        var current = math.Range;
        try
        {
            if (current.Start != range.Start || current.End != range.End)
                throw new InvalidOperationException(Texts.EquationChanged);
        }
        finally
        {
            ComObjects.Release(current);
            ComObjects.Release(math);
        }
    }
}
