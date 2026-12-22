using System;
using System.Text.RegularExpressions;
using Microsoft.Office.Interop.Word;
using TexType.Shared;

namespace TexType.Word;

/// <summary>
/// The number formats of a document: the main text's (MathType's, <see cref="DocumentNumbering"/>) and, from the chapter
/// break its appendix starts with to its end, the appendix's, whose chapters count A, B, C. MathType has one format for a
/// document, so the appendix is marked in that break, beside MathType's own fields: an ADDIN field with the format the user
/// chose for the appendix, or without one while it follows the main text's (<see cref="NumberPattern.ForAppendix"/>), and a
/// bookmark over that field, both named by appendix_mark in product.toml. Word, WPS and MathType leave the field alone when
/// they update numbers, save or copy the break (measured 2026-12-21); deleting the break ends the appendix. The bookmark
/// finds it without a search: the numbering menu asks while Word draws it, and a menu during whose drawing the add-in
/// searches the document (or only counts its tracked changes) comes up with items missing (Word 16, measured).
/// </summary>
/// <param name="Main">The main text's format.</param>
/// <param name="AppendixStart">Where the appendix begins: a place in its break. Null: there is none.</param>
/// <param name="Chosen">The format the user chose for the appendix. Null: it follows the main text's.</param>
internal sealed record NumberFormats(NumberPattern Main, int? AppendixStart, NumberPattern? Chosen)
{
    // the mark's code: the format the user chose is what follows its name
    private static readonly Regex Mark = new(@"^\s*ADDIN\s+" + Regex.Escape(Product.AppendixMark) + @"(?:\s+(?<format>\S.*?))?\s*$", RegexOptions.Singleline);

    public NumberPattern Appendix => Chosen ?? Main.ForAppendix();

    /// <summary>Of <paramref name="document"/>; <paramref name="fallback"/> is the main text's format when it has none.</summary>
    public static NumberFormats Of(Document document, NumberPattern fallback)
    {
        var formats = new NumberFormats(DocumentNumbering.Format(document, fallback), null, null);
        WithMark(document, mark =>
        {
            formats = formats with { AppendixStart = mark.Start };
            WithCode(mark, code => formats = formats with { Chosen = NumberPattern.Of(Mark.Match(code.Text).Groups["format"].Value) });
        });
        return formats;
    }

    /// <summary>Writes the format the user chose for the appendix into its mark.</summary>
    public static void Choose(Document document, NumberPattern format) =>
        WithMark(document, mark => WithCode(mark, code => code.Text = MarkCode(format)));

    /// <summary>Puts the bookmark over the mark's field in <paramref name="paragraph"/>, the break the appendix begins with.</summary>
    public static void SetBookmark(Document document, Range paragraph) => WithCode(paragraph, code =>
    {
        var bookmarks = document.Bookmarks;
        var field = document.Range(code.Start - 1, code.End + 1);
        object at = field;
        try { ComObjects.Release(bookmarks.Add(Product.AppendixMark, ref at)); }
        finally
        {
            ComObjects.Release(field);
            ComObjects.Release(bookmarks);
        }
    });

    // Calls <use> with the bookmark's range, when the document has an appendix.
    private static void WithMark(Document document, Action<Range> use)
    {
        var bookmarks = document.Bookmarks;
        Bookmark? bookmark = null;
        Range? mark = null;
        try
        {
            if (!bookmarks.Exists(Product.AppendixMark)) return;
            object name = Product.AppendixMark;
            bookmark = bookmarks[ref name];
            mark = bookmark.Range;
            use(mark);
        }
        finally
        {
            ComObjects.Release(mark);
            ComObjects.Release(bookmark);
            ComObjects.Release(bookmarks);
        }
    }

    // Calls <use> with the code of the mark's field in <range>.
    private static void WithCode(Range range, Action<Range> use)
    {
        var fields = range.Fields;
        var done = false;
        try
        {
            foreach (Field field in fields)
            {
                Range? code = null;
                try
                {
                    if (done || field.Type != WdFieldType.wdFieldAddin) continue;
                    code = field.Code;
                    if (!Mark.IsMatch(code.Text ?? string.Empty)) continue;
                    use(code);
                    done = true;
                }
                finally
                {
                    ComObjects.Release(code);
                    ComObjects.Release(field);
                }
            }
        }
        finally
        {
            ComObjects.Release(fields);
        }
    }

    /// <summary>The mark's field code for a format chosen for the appendix (null: it follows the main text's).</summary>
    public static string MarkCode(NumberPattern? chosen) => $" ADDIN {Product.AppendixMark}{(chosen is null ? string.Empty : " " + chosen.Text)} ";

    /// <summary>Whether <paramref name="place"/> is in the appendix (text boxes and notes count as main text).</summary>
    public bool InAppendix(Range place) =>
        AppendixStart is { } start && place.StoryType == WdStoryType.wdMainTextStory && place.Start >= start;

    /// <summary>The format of a number at <paramref name="place"/>.</summary>
    public NumberPattern At(Range place) => InAppendix(place) ? Appendix : Main;
}
