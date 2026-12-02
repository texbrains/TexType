using System;
using Microsoft.Office.Interop.PowerPoint;
using TexType.Shared;
using Shape = Microsoft.Office.Interop.PowerPoint.Shape;
using TextRange = Microsoft.Office.Interop.PowerPoint.TextRange;

namespace TexType.PowerPoint;

/// <summary>
/// A PowerPoint equation turned into LaTeX text in its place: the equation taken out by assigning empty text (text typed
/// over an equation would stay math; Delete would also remove a space next to it), then the code typed there, taking the
/// text's formatting around it. It must not be in a math zone afterwards.
/// </summary>
internal static class LatexText
{
    public static void Replace(Shape shape, int start, int length, string code)
    {
        // (a WPS batch proves its writes at its end)
        var check = WpsWriteCheck.Current;
        check?.Writing(shape, WpsEquations.Live(shape));
        var text = shape.TextFrame.TextRange;
        TextRange? range = null;
        try
        {
            range = text.Characters(start, length);
            range.Text = string.Empty;
            ComObjects.Release(range);
            range = null;
            ComObjects.Release(text);
            text = shape.TextFrame.TextRange;
            if (text.Length == 0) text.Text = code;
            else
            {
                range = text.Characters(start, 0);
                range.Text = code;
            }
        }
        finally
        {
            ComObjects.Release(range);
            ComObjects.Release(text);
        }
        if (check is not null) check.Removed(shape);
        else if (EquationWriter.HasMath(shape, start, code.Length)) throw new InvalidOperationException(Texts.LatexStayedMath);
    }
}
