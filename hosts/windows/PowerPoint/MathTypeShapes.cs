using System;
using Microsoft.Office.Interop.PowerPoint;
using TexType.Shared;

namespace TexType.PowerPoint;

/// <summary>MathType objects on slides (step 8b).</summary>
internal static class MathTypeShapes
{
    public static void Insert(Application application, Presentation presentation, int slideId, MathTypeFormula formula) =>
        throw new NotSupportedException("MathType objects on slides are not written yet.");
}
