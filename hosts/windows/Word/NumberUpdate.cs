using Microsoft.Office.Interop.Word;
using TexType.Shared;

namespace TexType.Word;

/// <summary>
/// Equation numbers brought up to date the way MathType's Update Equation Numbers does it: one update of every field
/// of the document's text (WordCmds.dot, MTUpdateFields: Fields.Update per story). It reaches the fields inside Word
/// equations too (measured in Word 16 with TexType's numbered equations), and it is what a collaborator's Ctrl+A, F9
/// does, so numbers written by TexType and by anyone else end in one order.
/// </summary>
internal static class NumberUpdate
{
    public static void All(Document document)
    {
        var content = document.Content;
        var fields = content.Fields;
        try { fields.Update(); }
        finally
        {
            ComObjects.Release(fields);
            ComObjects.Release(content);
        }
    }
}
