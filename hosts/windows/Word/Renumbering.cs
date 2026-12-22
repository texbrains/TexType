using System;
using System.Collections.Generic;
using System.Linq;
using System.Xml.Linq;
using Microsoft.Office.Interop.Word;
using TexType.Shared;
using Task = System.Threading.Tasks.Task;
using WordApplication = Microsoft.Office.Interop.Word.Application;

namespace TexType.Word;

/// <summary>An equation and the format its number is written in; without one its number is taken off.</summary>
internal sealed record Renumbered(FoundEquation Equation, NumberPattern? Format);

/// <summary>
/// Numbers written, written again or taken off, as one undo entry that ends with every number updated. A Word equation's
/// number is changed by the app from the equation's own OMML (numberEquations, never through LaTeX); of several equations
/// in Word whose numbers are written again in one format the app makes one, and the others get a copy of its number
/// (<see cref="NumberCopy"/>). A MathType number is MathType's field, written here. The references to a number keep
/// pointing at it and follow its brackets.
/// </summary>
internal sealed class Renumbering(WordApplication word, OfficeDispatcher ui, Hello hello, Action changed)
{
    /// <summary>
    /// Writes <paramref name="numbers"/>, which count in <paramref name="series"/> (none: only the changes around them run).
    /// <paramref name="before"/> runs before them (the document's format). Whatever inserts or deletes text next to an
    /// equation (MathType numbers, breaks) runs after the Word equations are written, the caller's in
    /// <paramref name="after"/>: an insertion right before an equation's range drags the range's start along (Word 16,
    /// measured: a rewritten MathType number in the paragraph before made the next equation's range start inside it). Last,
    /// <paramref name="update"/> brings the numbers up to date. A Word equation the user changed while the app worked is
    /// left as it is and listed. The document, the equations and <paramref name="held"/> (a range the steps work on) are
    /// released at the end; the ribbon is told (the format menus show the document's formats).
    /// </summary>
    public void Run(Document document, string series, List<Renumbered> numbers, string undoName, Action before, Action after, Action update,
        Range? held = null)
    {
        var equations = numbers.Where(number => number.Equation.Format == EquationFormat.WordEquation).ToList();
        var mathTypes = numbers.Where(number => number.Equation.Format == EquationFormat.MathType).ToList();
        void Release()
        {
            numbers.ForEach(number => number.Equation.Dispose());
            ComObjects.Release(held);
            ComObjects.Release(document);
        }

        // <made>: what the app answered for the equations it was sent, with their exports; <sources>: the equations whose
        // number is copied into each of the others
        void Write(Dictionary<Renumbered, (Converted Result, string Export)> made, Dictionary<Renumbered, NumberSource> sources)
        {
            // the layout of every object that gets its first number, read before the write
            List<MathTypeLayout.Plan?> Plans()
            {
                MathTypeLayout.Plan? shared = null;
                return mathTypes.Select(number => number.Format is null || MathTypeNumber.EndOf(number.Equation.Range) is not null
                    ? null
                    : shared = MathTypeLayout.Read(number.Equation.Range, shared)).ToList();
            }
            var plans = Plans();
            using var batch = new FormulaBatch(word, undoName);
            foreach (var number in mathTypes) batch.Hold(number.Equation.Range);
            if (held is not null) batch.Hold(held);
            // the bookmarks references point at, put back over each rewritten number (none when the number is removed)
            var written = new List<(Renumbered Number, NumberMarks Marks)>();
            var changes = new List<ReferenceChange>();
            foreach (var number in equations)
            {
                var range = number.Equation.Range;
                var copied = !made.TryGetValue(number, out var answer);
                if (answer.Result is ConversionFailed failed) batch.Skip(failed.Message);
                else if (number.Equation.Changed) batch.Skip(Texts.ChangedMeanwhile);
                else
                {
                    var item = copied ? new NumberItem(sources[number]) : answer.Result is ConvertedFormula formula
                        ? WriteItem.Of(formula.Formula)
                        : throw new ProtocolException($"the app's result is {answer.Result.GetType().Name}");
                    written.Add((number, number.Format is null ? NumberMarks.None
                        : EquationReferences.MarksOnEquation(range, () => copied ? number.Equation.Export() : answer.Export)));
                    batch.Add(range.Duplicate, item, new Placement(Shape.Display), originalPackage: answer.Export);
                }
            }
            batch.Run(before: before, after: () =>
            {
                for (var index = mathTypes.Count - 1; index >= 0; index--)
                    changes.AddRange(WriteMathType(document, mathTypes[index].Equation.Range, mathTypes[index].Format, plans[index]));
                after();
                EquationReferences.Rewrite(document, changes);
                update();
            }, each: (index, range) =>
            {
                var (number, marks) = written[index];
                if (made.ContainsKey(number) && sources.TryGetValue(number, out var source)) source.Set(range);
                if (number.Format is { } format)
                    changes.AddRange(EquationReferences.Rebind(document, marks, range, mathType: false, NumberFrame.Of(format)));
            }, restart: () =>
            {
                changes.Clear();
                plans = Plans();
            });
            foreach (var source in sources.Values) source.Dispose();
            changed();
        }

        // the equations sent to the app: all, or with <copying> the ones whose number is not copied from another
        void Start(bool copying)
        {
            Dictionary<Renumbered, NumberSource> sources = copying ? Sources(document, equations) : [];
            var sent = equations.Where(number => !sources.TryGetValue(number, out var source) || source.Of == number).ToList();
            var exports = sent.Select(number => number.Equation.Export()).ToList();
            var request = new NumberEquations(
                sent.Select((number, index) => new NumberEquation(EquationXml.ForApp(exports[index]),
                    EquationLayout.EquationSize(number.Equation.Range),
                    number.Format is { } format ? new EquationNumbering(series, format.Parts) : null)).ToArray(),
                EquationLayout.MathFont(sent[0].Equation.Range));
            var again = false;
            _ = RunAsync(request, answer =>
            {
                var converted = (answer as EquationsConverted)?.Equations
                    ?? throw new ProtocolException($"the app answered numberEquations with {answer.GetType().Name}");
                if (converted.Length != sent.Count)
                    throw new ProtocolException($"the app numbered {converted.Length} of {sent.Count} equations");
                // an equation the others wait for that the app cannot number, or that the user has changed: each on its own
                if (sent.Where((number, index) => sources.ContainsKey(number) && (converted[index] is ConversionFailed || number.Equation.Changed)).Any())
                {
                    Start(copying: false);
                    again = true;
                    return;
                }
                Write(sent.Select((number, index) => (number, index)).ToDictionary(item => item.number, item => (converted[item.index], exports[item.index])), sources);
            }, () => { if (!again) Release(); });
        }

        try
        {
            if (equations.Count > 0)
            {
                Start(copying: true);
                return;
            }
            Write([], []);
        }
        catch
        {
            Release();
            throw;
        }
        Release();
    }

    // For each equation whose number is copied, and for the one it is copied from, that one: in Word, when the numbers of
    // several equations are written again in one format. It is the last of them, which the batch writes first; not one in a
    // content control, which may refuse the write. Not with Track Changes on, which would keep the old number in the
    // equation beside the new one.
    private static Dictionary<Renumbered, NumberSource> Sources(Document document, List<Renumbered> equations)
    {
        var sources = new Dictionary<Renumbered, NumberSource>();
        if (OfficeHost.IsWps || document.TrackRevisions) return sources;
        foreach (var group in equations.Where(number => number.Format is not null && DocumentNumbering.IsNumbered(number.Equation))
                     .GroupBy(number => number.Format!.Text).Where(group => group.Count() > 1))
        {
            var last = group.Last();
            var control = last.Equation.Range.ParentContentControl;
            ComObjects.Release(control);
            if (control is not null) continue;
            var source = new NumberSource(last);
            foreach (var number in group) sources.Add(number, source);
        }
        return sources;
    }

    private async Task RunAsync(RequestBody request, Action<ResponseBody> write, Action release)
    {
        try
        {
            var answer = await AppClient.SendAsync(hello, request).ConfigureAwait(false);
            await ui.InvokeAsync(() => write(answer)).ConfigureAwait(false);
        }
        catch (Exception error)
        {
            await ui.InvokeAsync(() => Feedback.Report(word, error)).ConfigureAwait(false);
        }
        finally
        {
            await ui.InvokeAsync(release).ConfigureAwait(false);
        }
    }

    // The number of a MathType object: taken off (no format), its first one added (with the layout read for it), or written
    // again in another format. The references to write again.
    private static List<ReferenceChange> WriteMathType(Document document, Range shape, NumberPattern? format, MathTypeLayout.Plan? plan)
    {
        if (format is null) MathTypeNumber.Remove(shape);
        else if (plan is not null) Add(document, shape, format, plan);
        else return Replace(document, shape, format);
        return [];
    }

    // TAB and MathType's number after the object, and the paragraph laid out as a numbered display equation.
    private static void Add(Document document, Range shape, NumberPattern format, MathTypeLayout.Plan plan)
    {
        var after = document.Range(shape.End, shape.End);
        try
        {
            var runs = new List<XElement> { new(EquationXml.W + "r", new XElement(EquationXml.W + "tab")) };
            runs.AddRange(MathTypeNumber.Runs(format));
            using (var pending = XmlImport.ReplaceRange(after, EquationXml.SingleParagraphPackage(runs.ToArray())))
                XmlImport.Finish(after, pending);
            MathTypeLayout.ApplyDisplayParagraph(shape, plan);
        }
        finally
        {
            ComObjects.Release(after);
        }
    }

    // The number in another format, where it was.
    private static List<ReferenceChange> Replace(Document document, Range shape, NumberPattern format)
    {
        var marks = EquationReferences.MarksOnMathType(shape);
        if (MathTypeNumber.Delete(shape) is not { } start) return [];
        // WPS: where the number was, read again: deleting a number a reference points at changed the text before the
        // object (12.1.0.29690, measured: 32 characters), and the number ends the object's paragraph
        if (OfficeHost.IsWps) start = ParagraphEnd(shape) - 1;
        var at = RangeQueries.At(shape, start, start);
        try
        {
            using (var pending = XmlImport.ReplaceRange(at, EquationXml.SingleParagraphPackage(MathTypeNumber.Runs(format).ToArray())))
                XmlImport.Finish(at, pending);
            return EquationReferences.Rebind(document, marks, shape, mathType: true, NumberFrame.Of(format));
        }
        finally
        {
            ComObjects.Release(at);
        }
    }

    private static int ParagraphEnd(Range range)
    {
        var paragraph = RangeQueries.ParagraphOf(range);
        try { return paragraph.End; }
        finally { ComObjects.Release(paragraph); }
    }
}
