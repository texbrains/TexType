using System;
using System.Globalization;
using System.Runtime.InteropServices;
using Microsoft.Office.Core;
using Microsoft.Office.Interop.PowerPoint;
using TexType.Shared;
using Shape = Microsoft.Office.Interop.PowerPoint.Shape;
using TextFrame = Microsoft.Office.Interop.PowerPoint.TextFrame;
using TextFrame2 = Microsoft.Office.Interop.PowerPoint.TextFrame2;
using TextRange = Microsoft.Office.Interop.PowerPoint.TextRange;

namespace TexType.PowerPoint;

/// <summary>
/// Writes one PowerPoint equation into text: PowerPoint's own clipboard package (<see cref="EquationPackage"/>), placed
/// with the user's clipboard saved and put back, pasted over the target characters. Inline, the equation goes after a
/// word joiner removed afterwards (PowerPoint's paste also removes a space before it; one after it stays, measured);
/// display, it gets a
/// paragraph of its own, centred and without a bullet, and a list item it splits goes on without a new bullet. The
/// caret ends after the equation. Text is never deleted with <c>Delete</c>, which also removes a space next to it:
/// empty text is assigned instead (measured with the earlier add-in).
/// </summary>
internal static class EquationWriter
{
    private const char WordJoiner = '\u2060';
    private const int Attempts = 5;

    /// <summary>
    /// Writes <paramref name="omml"/> over characters <paramref name="start"/> (1-based) to
    /// <paramref name="start"/> + <paramref name="length"/> of <paramref name="shape"/>'s text; <paramref name="zone"/>
    /// is the edited equation's saved zone (an edit stays in it: no paragraphs are added), null for a new equation.
    /// </summary>
    public static void IntoText(Application application, Shape shape, int start, int length, string omml, double sizePt,
        bool display, string? zone)
    {
        if (OfficeHost.IsWps)
        {
            IntoTextInWps(application, shape, start, length, omml, sizePt, display && zone is null, zone);
            return;
        }
        var frame = shape.TextFrame;
        TextRange? text = null;
        try
        {
            text = frame.TextRange;
            var original = text.Text ?? string.Empty;
            if (start < 1 || length < 0 || start - 1 + length > original.Length)
                throw new InvalidOperationException(Texts.EquationChanged);
            var language = Language(shape, start, length);
            display &= zone is null;
            var package = zone is null
                ? EquationPackage.New(omml, sizePt, display, language)
                : EquationPackage.Edit(omml, sizePt, zone, language);
            var continuesList = false;
            if (display)
            {
                // a paragraph of its own: breaks where the text around it goes on
                var before = start > 1 && original[start - 2] != '\r';
                var after = start - 1 + length < original.Length && original[start - 1 + length] != '\r';
                continuesList = after && BulletVisible(text, start);
                ComObjects.Release(text);
                text = null;
                if (before || after)
                {
                    Assign(frame, start, length, (before ? "\r" : string.Empty) + (after ? "\r" : string.Empty));
                    if (before) start++;
                }
                else
                {
                    Assign(frame, start, length, string.Empty);
                }
                length = 0;
            }
            else
            {
                ComObjects.Release(text);
                text = null;
            }
            var joined = !display && TextLength(frame) > 0;
            if (joined)
            {
                Assign(frame, start, length, new string(WordJoiner, 1));
                start++;
                length = 0;
            }
            Views.Show(application, shape);
            int pastedStart, pastedLength;
            using (Clipboard.Preserve())
                (pastedStart, pastedLength) = Paste(frame, start, length, package);
            if (joined)
            {
                RemoveJoiners(frame, pastedStart, pastedLength);
                pastedStart--;
            }
            if (!HasMath(shape, pastedStart, pastedLength))
                throw new InvalidOperationException(Texts.NoPresentationEquation);
            if (display) Center(frame, pastedStart, pastedLength, continuesList);
            Caret(frame, pastedStart + pastedLength);
        }
        finally
        {
            ComObjects.Release(text);
            ComObjects.Release(frame);
        }
    }

    // WPS (WpsEquations): no joiners (WPS keeps the spaces next to a pasted equation); a display equation's breaks one
    // at a time (WPS turns only the last CR of an assigned string into a paragraph break); the size set on the pasted
    // equation (WPS drops the package's run sizes when it pastes into an empty text); the paste proved by WPS's saved text.
    private static void IntoTextInWps(Application application, Shape shape, int start, int length, string omml, double sizePt,
        bool display, string? zone)
    {
        var frame = shape.TextFrame;
        try
        {
            var original = Text(frame);
            if (start < 1 || length < 0 || start - 1 + length > original.Length) throw new InvalidOperationException(Texts.EquationChanged);
            var paragraph = EquationPackage.Paragraph(omml, sizePt, display, zone, Language(shape, start, length));
            var check = WpsWriteCheck.Current;
            check?.Writing(shape, original);
            var continuesList = false;
            if (display)
            {
                var before = start > 1 && original[start - 2] != '\r';
                var after = start - 1 + length < original.Length && original[start - 1 + length] != '\r';
                var text = frame.TextRange;
                try { continuesList = after && BulletVisible(text, start); }
                finally { ComObjects.Release(text); }
                if (before)
                {
                    Assign(frame, start, length, "\r");
                    start++;
                    length = 0;
                }
                if (after)
                {
                    Assign(frame, start, length, "\r");
                    length = 0;
                }
            }
            Views.Show(application, shape);
            (int Start, int Length) pasted;
            using (Clipboard.Preserve()) pasted = WpsEquations.Paste(application, shape, start, length, paragraph);
            // (a batch proves its writes at its end)
            if (check is not null) check.Added(shape);
            else if (!HasMath(shape, pasted.Start, pasted.Length)) throw new InvalidOperationException(Texts.NoPresentationEquation);
            var range = frame.TextRange.Characters(pasted.Start, pasted.Length);
            // (set even when WPS reports the size already: it reports the box's size for runs that have none)
            try { range.Font.Size = (float)sizePt; }
            catch (COMException) { /* the equation keeps WPS's size */ }
            finally { ComObjects.Release(range); }
            if (display) Center(frame, pasted.Start, pasted.Length, continuesList);
            Caret(frame, pasted.Start + pasted.Length);
        }
        finally
        {
            ComObjects.Release(frame);
        }
    }

    // The package pasted over the target, as (start, length) of what was pasted. A clipboard listener (an input
    // method, a clipboard history) still reading the new data makes the paste insert nothing: its requests are served
    // and the paste tried again; one that inserted nothing must have removed nothing either.
    private static (int Start, int Length) Paste(TextFrame frame, int start, int length, byte[] package)
    {
        var original = Text(frame);
        for (var attempt = 1; ; attempt++)
        {
            TextRange? text = null;
            TextRange? target = null;
            TextRange? pasted = null;
            try
            {
                Clipboard.Place(EquationPackage.Format, package);
                Clipboard.ServeSentMessages(attempt == 1 ? 40 : 150 * attempt);
                text = frame.TextRange;
                // an empty text has no character range to paste over
                target = text.Length == 0 ? text : text.Characters(start, length);
                pasted = target.Paste();
                if (pasted is not null && pasted.Length > 0) return (pasted.Start, pasted.Length);
            }
            catch (COMException error) when (attempt >= Attempts)
            {
                throw new InvalidOperationException($"{error.Message} ({Texts.ClipboardHeldBy(Clipboard.Holder())})", error);
            }
            catch (COMException)
            {
                // tried again below
            }
            finally
            {
                ComObjects.Release(pasted);
                if (!ReferenceEquals(target, text)) ComObjects.Release(target);
                ComObjects.Release(text);
            }
            if (Text(frame) != original) throw new InvalidOperationException(Texts.NoPresentationEquation);
            if (attempt >= Attempts)
                throw new InvalidOperationException($"{Texts.NoPresentationEquation} ({Texts.ClipboardHeldBy(Clipboard.Holder())})");
        }
    }

    // The joiner before the pasted equation taken out.
    private static void RemoveJoiners(TextFrame frame, int pastedStart, int pastedLength)
    {
        var text = Text(frame);
        var before = pastedStart - 2;
        if (before < 0 || text[before] != WordJoiner) throw new InvalidOperationException(Texts.NoPresentationEquation);
        Assign(frame, before + 1, 1, string.Empty);
    }

    // A display equation's paragraph centred without a bullet; the paragraph after it goes on with the list item it
    // split, without a bullet of its own.
    private static void Center(TextFrame frame, int start, int length, bool continuesList)
    {
        TextRange? text = null, equation = null, next = null;
        try
        {
            text = frame.TextRange;
            equation = text.Characters(start, length);
            var paragraph = equation.ParagraphFormat;
            paragraph.Alignment = PpParagraphAlignment.ppAlignCenter;
            paragraph.Bullet.Visible = MsoTriState.msoFalse;
            ComObjects.Release(paragraph);
            if (!continuesList) return;
            var value = text.Text ?? string.Empty;
            var mark = value.IndexOf('\r', Math.Min(value.Length, start - 1 + length));
            if (mark < 0 || mark + 1 >= value.Length) return;
            next = text.Characters(mark + 2, 1);
            var format = next.ParagraphFormat;
            format.Bullet.Visible = MsoTriState.msoFalse;
            ComObjects.Release(format);
        }
        catch (COMException)
        {
            // the equation is written; its paragraph keeps PowerPoint's alignment
        }
        finally
        {
            ComObjects.Release(next);
            ComObjects.Release(equation);
            ComObjects.Release(text);
        }
    }

    private static void Caret(TextFrame frame, int position)
    {
        TextRange? text = null, caret = null;
        try
        {
            text = frame.TextRange;
            caret = text.Characters(position, 0);
            caret.Select();
        }
        catch (COMException)
        {
            // the equation is written; the caret stays where PowerPoint left it
        }
        finally
        {
            ComObjects.Release(caret);
            ComObjects.Release(text);
        }
    }

    // Whether the paragraph at a position shows a bullet or a number.
    private static bool BulletVisible(TextRange text, int position)
    {
        TextRange? character = null;
        try
        {
            character = text.Characters(position, 0);
            return character.ParagraphFormat.Bullet.Visible == MsoTriState.msoTrue;
        }
        catch (COMException)
        {
            return false;
        }
        finally
        {
            ComObjects.Release(character);
        }
    }

    /// <summary>Whether characters of the shape's text hold an equation (PowerPoint's math zones).</summary>
    public static bool HasMath(Shape shape, int start, int length)
    {
        if (OfficeHost.IsWps)
        {
            foreach (var zone in WpsEquations.Zones(shape))
                if (zone.Start < start + Math.Max(1, length) && zone.Start + zone.Length > start) return true;
            return false;
        }
        TextFrame2? frame = null;
        TextRange2? text = null, range = null, zones = null;
        try
        {
            frame = shape.TextFrame2;
            text = frame.TextRange;
            range = text.Characters[start, length];
            zones = range.MathZones[-1, -1];
            return zones.Count > 0;
        }
        catch (COMException)
        {
            return false;
        }
        finally
        {
            ComObjects.Release(zones);
            ComObjects.Release(range);
            ComObjects.Release(text);
            ComObjects.Release(frame);
        }
    }

    /// <summary>
    /// The size of the text at a position: the caret's typing format, else the character after it, else the one before
    /// (not across a paragraph mark), else the whole text's; null when none can be read.
    /// </summary>
    public static double? Size(Shape shape, int start, int length)
    {
        var frame = shape.TextFrame;
        TextRange? text = null;
        try
        {
            text = frame.TextRange;
            var value = text.Text ?? string.Empty;
            if (SizeOf(text, start, length) is { } direct) return direct;
            foreach (var index in new[] { start, start - 1 })
            {
                if (index < 1 || index > value.Length || value[index - 1] is '\r' or '\n') continue;
                if (SizeOf(text, index, 1) is { } nearby) return nearby;
            }
            return SizeOf(text, 1, value.Length);
        }
        finally
        {
            ComObjects.Release(text);
            ComObjects.Release(frame);
        }
    }

    private static double? SizeOf(TextRange text, int start, int length)
    {
        TextRange? range = null;
        try
        {
            range = text.Characters(start, length);
            var size = range.Font.Size;
            return size is > 0 and <= 1000 ? size : null;
        }
        catch (COMException)
        {
            return null;
        }
        finally
        {
            ComObjects.Release(range);
        }
    }

    // The language PowerPoint's own Insert Equation gives an equation: the text's at the caret (the character before
    // it, else the one after the replaced text, else the whole text's, else the presentation's). Right-to-left
    // languages are left to PowerPoint.
    private static string? Language(Shape shape, int start, int length)
    {
        var frame = shape.TextFrame;
        TextRange? text = null;
        try
        {
            text = frame.TextRange;
            var value = text.Text ?? string.Empty;
            foreach (var index in new[] { start - 1, start + length })
            {
                if (index < 1 || index > value.Length || value[index - 1] is '\r' or '\v' or WordJoiner) continue;
                if (LanguageOf(text, index, 1) is { } language) return language;
            }
            return LanguageOf(text, 1, value.Length) ?? PresentationLanguage(shape);
        }
        catch (COMException)
        {
            return null;
        }
        finally
        {
            ComObjects.Release(text);
            ComObjects.Release(frame);
        }
    }

    private static string? LanguageOf(TextRange text, int start, int length)
    {
        TextRange? range = null;
        try
        {
            range = text.Characters(start, length);
            return Tag((int)range.LanguageID);
        }
        catch (COMException)
        {
            return null;
        }
        finally
        {
            ComObjects.Release(range);
        }
    }

    private static string? PresentationLanguage(Shape shape)
    {
        try
        {
            var presentation = Presentations.Of(shape);
            try { return Tag((int)presentation.DefaultLanguageID); }
            finally { ComObjects.Release(presentation); }
        }
        catch (COMException)
        {
            return null;
        }
    }

    private static string? Tag(int id)
    {
        if (id <= 0) return null; // mixed or none
        try
        {
            var culture = CultureInfo.GetCultureInfo(id);
            return string.IsNullOrEmpty(culture.Name) || culture.TextInfo.IsRightToLeft ? null : culture.Name;
        }
        catch (CultureNotFoundException)
        {
            return null;
        }
    }

    private static void Assign(TextFrame frame, int start, int length, string value)
    {
        TextRange? text = null, range = null;
        try
        {
            text = frame.TextRange;
            // an empty text has no character range to write into
            if (text.Length == 0)
            {
                text.Text = value;
                return;
            }
            range = text.Characters(start, length);
            range.Text = value;
        }
        finally
        {
            ComObjects.Release(range);
            ComObjects.Release(text);
        }
    }

    private static string Text(TextFrame frame)
    {
        var text = frame.TextRange;
        try { return text.Text ?? string.Empty; }
        finally { ComObjects.Release(text); }
    }

    private static int TextLength(TextFrame frame)
    {
        var text = frame.TextRange;
        try { return text.Length; }
        finally { ComObjects.Release(text); }
    }
}
