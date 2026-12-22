using System;
using Microsoft.Office.Interop.Word;
using TexType.Shared;

namespace TexType.Word;

/// <summary>The equation whose number others get a copy of, once it is written.</summary>
internal sealed class NumberSource(Renumbered of) : IDisposable
{
    public Renumbered Of { get; } = of;
    public Range? Equation { get; private set; }

    public void Set(Range written)
    {
        Dispose();
        Equation = written.Duplicate;
    }

    public void Dispose()
    {
        ComObjects.Release(Equation);
        Equation = null;
    }
}

/// <summary>
/// A numbered Word equation's number replaced by a copy of another one's: what follows the "#", with its fields; the
/// formula before it is not touched. Writing the equation again takes Word about a third of a second, a copy a few
/// hundredths (Word 16, 60 equations: 21.5 s and 2.5 s, measured). Word only: WPS writes an equation in a few hundredths
/// itself.
/// </summary>
internal static class NumberCopy
{
    /// <summary>The number of <paramref name="equation"/> copied from <paramref name="source"/>, in the equation's own size.</summary>
    public static Range Write(Range equation, NumberSource source)
    {
        var model = source.Equation ?? throw new InvalidOperationException(Texts.NumberNotCopied);
        var size = EquationLayout.EquationSize(equation);
        var (to, from) = (Number(equation), Number(model));
        Range? copy = null;
        Range? written = null;
        try
        {
            copy = from.FormattedText;
            to.FormattedText = copy;
            written = Number(equation);
            if (EquationLayout.EquationSize(written) != size) EquationLayout.ApplySize(written, size);
            return equation.Duplicate;
        }
        finally
        {
            ComObjects.Release(written);
            ComObjects.Release(copy);
            ComObjects.Release(from);
            ComObjects.Release(to);
        }
    }

    // What follows the "#" in the only row of the equation array a numbered equation is.
    private static Range Number(Range equation)
    {
        var maths = equation.OMaths;
        OMath? math = null;
        OMathFunctions? functions = null;
        OMathFunction? function = null;
        OMathEqArray? array = null;
        OMathArgs? rows = null;
        OMath? row = null;
        try
        {
            math = maths[1];
            functions = math.Functions;
            function = functions[1];
            array = function.EqArray;
            rows = array.E;
            row = rows.Item(1);
            var number = row.Range;
            // the "#" is where the text has it or a little further on: the text leaves out some of a formula's marks, as a
            // root's empty degree (Word 16, measured)
            var place = number.Start + (number.Text ?? string.Empty).LastIndexOf('#');
            while (RangeQueries.TextAt(number, place, place + 1) != "#")
                if (++place >= number.End) throw new InvalidOperationException(Texts.NumberNotCopied);
            number.Start = place + 1;
            return number;
        }
        finally
        {
            ComObjects.Release(row);
            ComObjects.Release(rows);
            ComObjects.Release(array);
            ComObjects.Release(function);
            ComObjects.Release(functions);
            ComObjects.Release(math);
            ComObjects.Release(maths);
        }
    }
}
