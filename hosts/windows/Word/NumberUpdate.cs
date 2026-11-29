using System;
using Microsoft.Office.Interop.Word;
using TexType.Shared;

namespace TexType.Word;

/// <summary>
/// Equation numbers brought up to date the way MathType's Update Equation Numbers does it: every field of every story
/// of the document updated, the main text first (WordCmds.dot, MTUpdateFields: Fields.Update per story), so references
/// in notes, text boxes, headers and footers follow too. It reaches the fields inside Word equations (measured in Word
/// 16 with TexType's numbered equations), and it is what a collaborator's Ctrl+A, F9 does for the main text, so numbers
/// written by TexType and by anyone else end in one order.
/// </summary>
internal static class NumberUpdate
{
    public static void All(Document document) => EachStory(document, story =>
    {
        var fields = story.Fields;
        try { fields.Update(); }
        finally { ComObjects.Release(fields); }
    });

    /// <summary>Every story of the document (the main text first) and the linked parts of each, such as further text boxes.</summary>
    public static void EachStory(Document document, Action<Range> visit)
    {
        var stories = document.StoryRanges;
        try
        {
            foreach (Range first in stories)
            {
                var story = first;
                while (story is not null)
                {
                    try { visit(story); }
                    catch
                    {
                        ComObjects.Release(story);
                        throw;
                    }
                    var next = story.NextStoryRange;
                    ComObjects.Release(story);
                    story = next;
                }
            }
        }
        finally
        {
            ComObjects.Release(stories);
        }
    }
}
