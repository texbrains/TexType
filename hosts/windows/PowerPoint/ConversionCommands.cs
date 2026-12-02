using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.InteropServices;
using Microsoft.Office.Interop.PowerPoint;
using TexType.Shared;
using Shape = Microsoft.Office.Interop.PowerPoint.Shape;
using Task = System.Threading.Tasks.Task;

namespace TexType.PowerPoint;

/// <summary>
/// The conversion commands, for the selection or the whole presentation (asked first): formulas into PowerPoint
/// equations, MathType objects or LaTeX text, and LaTeX written in text into formulas of the format the user inserts in.
/// Everything is read first (from one saved copy), the app converts it all in one request, and the answer is written in
/// one undo entry, in each text from the end backwards. A formula the app cannot convert, that the user changed
/// meanwhile, or whose write fails stays as it is and is listed. A MathType object is a shape of its own: a PowerPoint
/// equation becomes one only when it is its text box's whole text (the object takes the box's place); one sharing its
/// box with text, or in a table cell, stays. A result takes its source's place (an object, or a box made for it, is
/// centred where the source was; what belongs to the old shape moves to it: <see cref="ShapeReplacement"/>).
/// </summary>
internal sealed class ConversionCommands(Application application, OfficeDispatcher ui, Hello hello, HostFeedback feedback)
{
    public void Convert(ConvertTarget target, bool whole)
    {
        if (whole && !feedback.Confirm(Texts.ConvertPresentationQuestion)) return;
        var scope = SlideFormulas.Of(application, whole);
        List<FoundFormula> formulas;
        var skipped = new List<string>();
        try
        {
            formulas = scope.Formulas();
            if (scope.Grouped > 0) skipped.Add(Texts.SkippedInGroups(scope.Grouped));
        }
        catch
        {
            scope.Dispose();
            throw;
        }
        formulas = formulas.Where(formula => formula switch
        {
            FoundEquation => target != ConvertTarget.WordEquation,
            FoundObject => target != ConvertTarget.MathType,
            _ => false,
        }).ToList();
        foreach (var formula in formulas.ToList())
        {
            var reason = formula switch
            {
                FoundEquation { Host.IsCell: true } when target == ConvertTarget.MathType => Texts.NoObjectInCell,
                FoundEquation { Alone: false } when target == ConvertTarget.MathType => Texts.EquationSharesText,
                FoundObject { Turned: true } => Texts.RotatedMathType,
                _ => null,
            };
            if (reason is null) continue;
            skipped.Add(reason);
            formulas.Remove(formula);
        }
        if (formulas.Count == 0)
        {
            scope.Dispose();
            feedback.Summary(0, skipped, Texts.NothingToConvert);
            return;
        }
        var request = new ConvertEquations(formulas.Select(formula => formula switch
        {
            FoundEquation equation => new ConvertEquation(equation.Omml, EquationFormat.WordEquation, equation.Display,
                equation.SizePt, null),
            FoundObject found => new ConvertEquation(string.Empty, EquationFormat.MathType, false, EquationBox.DefaultSizePt, null)
            {
                MathTypeObject = System.Convert.ToBase64String(found.Storage),
            },
            _ => throw new InvalidOperationException(),
        }).ToArray(), target, Equations.MathFont);
        _ = RunAsync(request, scope, answer =>
        {
            var converted = (answer as EquationsConverted)?.Equations
                ?? throw new ProtocolException($"the app answered convertEquations with {answer.GetType().Name}");
            if (converted.Length != formulas.Count)
                throw new ProtocolException($"the app converted {converted.Length} of {formulas.Count} formulas");
            WriteConversions(scope, formulas, converted, skipped);
        });
    }

    public void LatexToEquations(bool whole)
    {
        if (whole && !feedback.Confirm(Texts.LatexPresentationQuestion)) return;
        var scope = SlideFormulas.Of(application, whole);
        List<FoundText> texts;
        try
        {
            texts = scope.TextsWithLatex();
        }
        catch
        {
            scope.Dispose();
            throw;
        }
        var skipped = new List<string>();
        if (scope.GroupedLatex > 0) skipped.Add(Texts.LatexSkippedInGroups(scope.GroupedLatex));
        if (texts.Count == 0)
        {
            scope.Dispose();
            if (skipped.Count > 0) feedback.Summary(0, skipped, Texts.NoLatexFound);
            else feedback.Tell(Texts.NoLatexFound);
            return;
        }
        var request = new LatexToEquations(texts.Select(text => new TextParagraph(text.Text, text.SizePt)).ToArray(), Equations.MathFont);
        _ = RunAsync(request, scope, answer =>
        {
            var found = (answer as LatexConverted)?.Paragraphs
                ?? throw new ProtocolException($"the app answered latexToEquations with {answer.GetType().Name}");
            if (found.Length != texts.Count) throw new ProtocolException($"the app answered for {found.Length} of {texts.Count} texts");
            WriteLatex(scope, texts, found, skipped);
        });
    }

    private async Task RunAsync(RequestBody request, SlideFormulas scope, Action<ResponseBody> write)
    {
        try
        {
            var answer = await AppClient.SendAsync(hello, request).ConfigureAwait(false);
            await ui.InvokeAsync(() => write(answer)).ConfigureAwait(false);
        }
        catch (Exception error)
        {
            await ui.InvokeAsync(() => feedback.Report(error)).ConfigureAwait(false);
        }
        finally
        {
            await ui.InvokeAsync(scope.Dispose).ConfigureAwait(false);
        }
    }

    // Each result over its formula, in one undo entry: per text from the end backwards, so the formulas not yet written
    // keep their places. A text that changed while the app worked is left whole.
    private void WriteConversions(SlideFormulas scope, List<FoundFormula> formulas, Converted[] converted, List<string> failures)
    {
        var written = 0;
        var changed = scope.Changed();
        var order = Enumerable.Range(0, formulas.Count)
            .OrderBy(index => formulas[index] is FoundEquation equation ? equation.Host.GetHashCode() : index)
            .ThenByDescending(index => formulas[index] is FoundEquation equation ? equation.Start : 0)
            .ToList();
        SlideWrite.Run(application, () =>
        {
            using var check = WpsWriteCheck.Begin(scope.EquationCounts);
            foreach (var index in order)
            {
                var (formula, result) = (formulas[index], converted[index]);
                if (result is ConversionFailed failed)
                {
                    failures.Add(failed.Message);
                    continue;
                }
                if (formula is FoundEquation { Host: var host } && changed.Contains(host))
                {
                    failures.Add(Texts.ChangedMeanwhile);
                    continue;
                }
                try
                {
                    Write(scope, formula, result);
                    written++;
                }
                catch (Exception error) when (error is COMException or InvalidOperationException or System.IO.InvalidDataException)
                {
                    failures.Add(error.Message);
                }
            }
            written -= Unproved(check, scope, failures);
        });
        feedback.Summary(written, failures);
    }

    private void Write(SlideFormulas scope, FoundFormula formula, Converted result)
    {
        var slide = Slides.Find(scope.Presentation, formula.SlideId) ?? throw new InvalidOperationException(Texts.ChangedMeanwhile);
        var source = scope.Find(formula.SlideId, formula.ShapeId) ?? throw new InvalidOperationException(Texts.ChangedMeanwhile);
        try
        {
            switch (formula, result)
            {
                case (FoundEquation equation, ConvertedLatex latex):
                    var text = equation.Host.IsCell ? equation.Host.Find(scope.Presentation) : null;
                    try { LatexText.Replace(text ?? source, equation.Start, equation.Length, latex.Text); }
                    finally { ComObjects.Release(text); }
                    break;
                case (FoundEquation, ConvertedFormula { Formula: MathTypeFormula mathType }):
                    ReplaceWith(slide, source, MathTypeShapes.Make(application, slide, mathType));
                    break;
                case (FoundObject found, ConvertedFormula { Formula: WordEquationFormula equation }):
                    ReplaceWith(slide, source, EquationBox.Make(application, slide, equation.Omml, equation.FontSizePt, display: true));
                    break;
                case (FoundObject, ConvertedLatex latex):
                    ReplaceWith(slide, source, EquationBox.Text(slide, latex.Text, EquationBox.DefaultSizePt));
                    break;
                default:
                    throw new ProtocolException($"the app's result is {result.GetType().Name}");
            }
        }
        finally
        {
            ComObjects.Release(source);
            ComObjects.Release(slide);
        }
    }

    // The new shape centred where the old one was, in its place (what belongs to it moved to the new one).
    private static void ReplaceWith(Slide slide, Shape source, Shape made)
    {
        try
        {
            made.Left = source.Left + (source.Width - made.Width) / 2;
            made.Top = source.Top + (source.Height - made.Height) / 2;
            ShapeReplacement.Replace(slide, source, made);
        }
        catch
        {
            try { made.Delete(); }
            catch (COMException) { /* the undo entry takes it back */ }
            throw;
        }
        finally
        {
            ComObjects.Release(made);
        }
    }

    // The formulas found in each text over their LaTeX, in one undo entry, from the end of each text backwards. A
    // display formula in running text gets a paragraph of its own; a MathType object replaces only a text box holding
    // nothing but its LaTeX.
    private void WriteLatex(SlideFormulas scope, List<FoundText> texts, FoundLatex[][] found, List<string> skipped)
    {
        var written = 0;
        var failures = new List<string>(skipped);
        var changed = scope.Changed();
        SlideWrite.Run(application, () =>
        {
            using var check = WpsWriteCheck.Begin(scope.EquationCounts);
            for (var index = 0; index < texts.Count; index++)
            {
                if (found[index].Length == 0) continue;
                if (changed.Contains(texts[index].Host))
                {
                    failures.Add(Texts.ChangedMeanwhile);
                    continue;
                }
                foreach (var formula in found[index].OrderByDescending(formula => formula.Start))
                {
                    if (formula.Result is ConversionFailed failed)
                    {
                        failures.Add($"{formula.Source}: {failed.Message}");
                        continue;
                    }
                    try
                    {
                        WriteFound(scope, texts[index], formula);
                        written++;
                    }
                    catch (Exception error) when (error is COMException or InvalidOperationException or System.IO.InvalidDataException)
                    {
                        failures.Add($"{formula.Source}: {error.Message}");
                    }
                }
            }
            written -= Unproved(check, scope, failures);
        });
        feedback.Summary(written, failures, Texts.NoLatexFound);
    }

    // WPS: the batch's writes not proved by one saved copy at its end (no equation made, an equation left math under its
    // LaTeX), each listed as a failure.
    private static int Unproved(WpsWriteCheck? check, SlideFormulas scope, List<string> failures)
    {
        var (missing, stayed) = check?.Verify(scope.Presentation) ?? (0, 0);
        for (var index = 0; index < missing; index++) failures.Add(Texts.NoPresentationEquation);
        for (var index = 0; index < stayed; index++) failures.Add(Texts.LatexStayedMath);
        return missing + stayed;
    }

    private void WriteFound(SlideFormulas scope, FoundText text, FoundLatex formula)
    {
        var host = text.Host;
        var (start, length) = ((int)formula.Start + 1, (int)(formula.End - formula.Start));
        switch (formula.Result)
        {
            case ConvertedFormula { Formula: WordEquationFormula equation }:
                var shape = host.Find(scope.Presentation) ?? throw new InvalidOperationException(Texts.ChangedMeanwhile);
                try
                {
                    if (host.IsCell) CellEquations.Write(application, shape, start, length, equation.Omml, equation.FontSizePt, formula.Display);
                    else EquationWriter.IntoText(application, shape, start, length, equation.Omml, equation.FontSizePt, formula.Display, zone: null);
                }
                finally
                {
                    ComObjects.Release(shape);
                }
                break;
            case ConvertedFormula { Formula: MathTypeFormula mathType }:
                // only a text box holding nothing but this formula's LaTeX becomes the object
                if (host.IsCell) throw new InvalidOperationException(Texts.NoObjectInCell);
                if (text.Text.Trim() != formula.Source.Trim()) throw new InvalidOperationException(Texts.LatexSharesText);
                var slide = Slides.Find(scope.Presentation, host.SlideId) ?? throw new InvalidOperationException(Texts.ChangedMeanwhile);
                var box = scope.Find(host.SlideId, host.ShapeId) ?? throw new InvalidOperationException(Texts.ChangedMeanwhile);
                try { ReplaceWith(slide, box, MathTypeShapes.Make(application, slide, mathType)); }
                finally
                {
                    ComObjects.Release(box);
                    ComObjects.Release(slide);
                }
                break;
            default:
                throw new ProtocolException($"the app's result is {formula.Result.GetType().Name}");
        }
    }

}
