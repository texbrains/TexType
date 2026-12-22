using System;
using System.Xml.Linq;
using Microsoft.Office.Interop.Word;
using TexType.Shared;
using WordApplication = Microsoft.Office.Interop.Word.Application;

namespace TexType.Word;

/// <summary>What goes into a target: a Word equation, a MathType object, or plain text (an equation turned into LaTeX).</summary>
internal abstract class WriteItem
{
    /// <summary>The item for the app's formula; <paramref name="number"/> numbers a MathType object (a Word equation's number is in its OMML).</summary>
    public static WriteItem Of(Formula formula, NumberPattern? number = null) => formula switch
    {
        WordEquationFormula equation => new EquationItem(EquationXml.Parse(equation.Omml), equation.FontSizePt),
        MathTypeFormula mathType => new MathTypeItem(mathType, number),
        _ => throw new ProtocolException($"the app sent a formula of type {formula.GetType().Name}"),
    };
}

/// <summary>One m:oMath and the size to give it (checked here, where the app's answer enters: before anything is written).</summary>
internal sealed class EquationItem(XElement omml, double fontSizePt) : WriteItem
{
    public XElement Omml { get; } = omml;
    public double FontSizePt { get; } = fontSizePt is > 0 and <= EquationLayout.MaxSize
        ? fontSizePt
        : throw new ProtocolException($"the app asked for an equation of {fontSizePt} pt");
}

/// <summary>
/// A MathType object; with <see cref="Number"/>, MathType's number field after it (a numbered display equation). The
/// picture's depth below the baseline is checked here: Word lowers a run by at most 1584 pt.
/// </summary>
internal sealed class MathTypeItem(MathTypeFormula formula, NumberPattern? number = null) : WriteItem
{
    public MathTypeFormula Formula { get; } = formula.DepthPt is >= 0 and <= 1584
        ? formula
        : throw new ProtocolException($"the app's MathType picture reaches {formula.DepthPt} pt below its baseline");
    public NumberPattern? Number { get; } = number;
}

internal sealed class TextItem(string text) : WriteItem
{
    public string Text { get; } = text;
}

/// <summary>A numbered Word equation gets a copy of another one's number (<see cref="NumberCopy"/>); its formula stays as it is.</summary>
internal sealed class NumberItem(NumberSource source) : WriteItem
{
    public NumberSource Source { get; } = source;
}

/// <summary>
/// How a written equation is placed. <see cref="Auto"/>: as the host places an equation typed there (inline among text,
/// display alone in its paragraph); <see cref="Keep"/>: the target's paragraph stays as it is (an edited MathType object).
/// </summary>
internal enum Shape
{
    Auto,
    Inline,
    Display,
    Keep,
}

/// <summary>Where the caret goes after a single write.</summary>
internal enum CaretPlace
{
    Unchanged,
    AfterFormula,
    AfterDisplay,
}

/// <summary>
/// How an item is placed: its shape; <see cref="OwnParagraph"/> splits a paragraph of its own off first (the target's
/// text removed: a new display equation, a display formula written in running text); <see cref="LeavesMathTypeDisplay"/>
/// says the target is a MathType display equation's paragraph, which gets the body style back when something else
/// replaces the object; <see cref="Caret"/> is used by the single path only.
/// </summary>
internal sealed class Placement(Shape shape, bool ownParagraph = false, bool leavesMathTypeDisplay = false,
    CaretPlace caret = CaretPlace.Unchanged)
{
    public Shape Shape { get; } = shape;
    public bool OwnParagraph { get; } = ownParagraph;
    public bool LeavesMathTypeDisplay { get; } = leavesMathTypeDisplay;
    public CaretPlace Caret { get; } = caret;
}

/// <summary>
/// The one way a formula, or the text that replaces one, gets into the document. <see cref="Write"/> is the core step,
/// shared by every command: one item into one target, with its format's writer and the layout rules (display
/// paragraph, size, centring, MathType's display layout, the body style after a MathType display equation). Around it
/// are two paths: <see cref="WriteOne"/> for one formula (insert, edit, join: no batch work), and
/// <see cref="FormulaBatch"/> for many (conversions, LaTeX to formulas). A command only says where, what, how it is
/// placed and the undo entry's name.
/// </summary>
internal static class FormulaWriter
{
    /// <summary>
    /// What the write needs from the document, read before the undo record starts (no reading inside it): MathType's
    /// display layout for a MathType display equation (<paramref name="earlier"/> shares one style check in a batch).
    /// </summary>
    public static MathTypeLayout.Plan? Prepare(Range target, WriteItem item, Placement placement, MathTypeLayout.Plan? earlier = null) =>
        item is MathTypeItem && placement.Shape == Shape.Display ? MathTypeLayout.Read(target, earlier) : null;

    /// <summary>
    /// One formula, as one undo entry; the caret placed as <paramref name="placement"/> says. <paramref name="before"/>
    /// and <paramref name="after"/> run inside the same undo entry, before the write and after it (with the written
    /// range): a numbered equation's chapter breaks and number update.
    /// </summary>
    public static void WriteOne(WordApplication word, string undoName, Range target, WriteItem item, Placement placement,
        Action? before = null, Action<Range>? after = null)
    {
        var plan = Prepare(target, item, placement);
        var leavesZone = placement.Caret == CaretPlace.AfterFormula && item is EquationItem && !OfficeHost.IsWps;
        var typing = leavesZone ? TypingFormat.Read(target) : null;
        using var write = new DocumentWrite(word, undoName, target);
        before?.Invoke();
        var written = Write(target, item, placement, plan);
        Selection? selection = null;
        try
        {
            after?.Invoke(written);
            selection = word.Selection;
            switch (placement.Caret)
            {
                case CaretPlace.AfterFormula:
                    selection.SetRange(written.End, written.End);
                    if (leavesZone)
                    {
                        LeaveMathZone(selection);
                        typing!.GiveTo(selection);
                    }
                    break;
                case CaretPlace.AfterDisplay: EquationLayout.CaretAfterDisplay(selection, written); break;
            }
        }
        finally
        {
            ComObjects.Release(selection);
            ComObjects.Release(written);
        }
    }

    // Word keeps two carets at the end of a math zone, at the same position: inside it (typing extends the equation)
    // and outside it (typing writes text). A caret set by position is inside; the → key at the zone's end is Word's
    // own way out, which keeps the position (measured 12-07, Word 16: Q typed after SetRange went into the equation,
    // after SetRange and MoveRight it went after it). WPS has one caret there, outside (Q typed after SetRange went
    // after the equation; a move right went past the paragraph mark), so it is not moved.
    private static void LeaveMathZone(Selection selection) => selection.MoveRight(WdUnits.wdCharacter, 1);

    /// <summary>
    /// What text typed at a caret looks like: bold, italic, colour. Out of an equation, Word types in its last run's look
    /// (a bold theta at the end made the text typed after it bold, a red one red; Word 16, measured 12-08), so a caret left
    /// after a new equation gets back the look typing had there before, and one after an edited equation the look of what
    /// follows it (the text, or the paragraph mark). Only setting the properties one by one does it: Font.Reset, and the
    /// font of the text before or a copy of the caret's font given back, all left the bold.
    /// </summary>
    private sealed class TypingFormat
    {
        private int bold;
        private int italic;
        private WdColor color;

        public static TypingFormat Read(Range target)
        {
            var caret = target.Start == target.End
                ? RangeQueries.At(target, target.Start, target.Start)
                : RangeQueries.At(target, target.End, target.End + 1);
            var font = caret.Font;
            try { return new TypingFormat { bold = font.Bold, italic = font.Italic, color = font.Color }; }
            finally
            {
                ComObjects.Release(font);
                ComObjects.Release(caret);
            }
        }

        public void GiveTo(Selection selection)
        {
            var font = selection.Font;
            try
            {
                if (font.Bold != bold) font.Bold = bold;
                if (font.Italic != italic) font.Italic = italic;
                if (font.Color != color) font.Color = color;
            }
            finally
            {
                ComObjects.Release(font);
            }
        }
    }

    /// <summary>
    /// The core step: <paramref name="item"/> over <paramref name="target"/> (a range, or a collapsed caret), inside an
    /// undo record the caller holds; <paramref name="plan"/> from <see cref="Prepare"/>. Returns the written range.
    /// </summary>
    public static Range Write(Range target, WriteItem item, Placement placement, MathTypeLayout.Plan? plan)
    {
        if (item is NumberItem number) return NumberCopy.Write(target, number.Source);
        if (placement.OwnParagraph)
        {
            if (target.Start != target.End) target.Text = string.Empty;
            EquationLayout.IsolateDisplayParagraph(target);
        }
        var written = item switch
        {
            EquationItem equation => EquationWriter.Write(target, equation.Omml, placement.Shape switch
            {
                Shape.Display => WdOMathType.wdOMathDisplay,
                Shape.Inline => WdOMathType.wdOMathInline,
                _ => null,
            }),
            MathTypeItem mathType => MathTypeWriter.Write(target, mathType.Formula, plan, mathType.Number),
            TextItem text => TextWriter.Write(target, text.Text),
            _ => throw new System.ArgumentException($"no writer for {item.GetType().Name}"),
        };
        if (item is EquationItem sized) EquationLayout.ApplySize(written, sized.FontSizePt);
        if (placement.LeavesMathTypeDisplay && item is not MathTypeItem) EquationLayout.BodyDisplayParagraph(written);
        else if (placement.Shape == Shape.Display && item is EquationItem) EquationLayout.CenterDisplayParagraph(written);
        return written;
    }
}

/// <summary>Plain text in a target's place, imported as an equation is (setting the range's text inside a math zone would leave it math).</summary>
internal static class TextWriter
{
    public static Range Write(Range target, string text)
    {
        var start = target.Start;
        using var pending = XmlImport.ReplaceRange(target, EquationXml.SingleTextPackage(text));
        var range = RangeQueries.At(target, start, start + text.Length);
        if (range.Text != text)
        {
            ComObjects.Release(range);
            throw new System.InvalidOperationException("Word did not write the text where the formula was.");
        }
        XmlImport.Finish(range, pending);
        return range;
    }
}
