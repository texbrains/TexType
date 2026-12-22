using System;
using System.Collections.Generic;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Xml;
using System.Xml.Linq;
using Microsoft.Office.Interop.Word;
using TexType.Shared;
using WordApplication = Microsoft.Office.Interop.Word.Application;

namespace TexType.Word;

/// <summary>
/// Equation numbers written by Word made right when WPS opens the document. Word saves the instructions of the fields
/// inside an equation (a number's SEQ fields) as math text; WPS reads their "*" as U+2217 and evaluates them wrongly
/// (a chapter one too high, "Error! Bookmark not defined"), and it exports such an equation as XML that is not
/// well-formed, so no command can rewrite it from the document. Writing the field's code again through Code.Text does
/// not last: WPS evaluates it the old way at the next update (12.1.0.29690, measured). So right after the document
/// opens, its equations are taken from the file (still what Word wrote, one for one with the document's), each one with
/// such an instruction is written over itself with the instructions in WPS's form (<see cref="XmlImport"/>), the
/// references are bound to it again, and every number is updated. That is not an edit of the user's: nothing is left to
/// undo and the document stays as saved. A file that does not match the document is left alone.
/// </summary>
internal static class WpsWordNumbers
{
    private static readonly XNamespace Compatibility = "http://schemas.openxmlformats.org/markup-compatibility/2006";

    /// <summary>
    /// Repairs <paramref name="document"/> (WPS only); <paramref name="justOpened"/> when WPS has just opened it, otherwise
    /// only a document unchanged since it was opened or saved is repaired.
    /// </summary>
    public static void Repair(WordApplication word, Document document, bool justOpened)
    {
        if (!OfficeHost.IsWps) return;
        var saved = document.Saved;
        if (!justOpened && !saved) return;
        var fromFile = FileEquations(document.FullName);
        if (fromFile is null) return;
        var repaired = fromFile.Select(equation =>
        {
            var copy = new XElement(equation);
            return XmlImport.InstructionsAsMathText(copy) ? copy : null;
        }).ToList();
        if (repaired.All(equation => equation is null)) return;

        List<FoundEquation> live;
        var content = document.Content;
        try { live = DocumentEquations.WordEquations(content).ToList(); }
        finally { ComObjects.Release(content); }
        try
        {
            // the file is what the document was opened from: the same equations, numbered where it is numbered
            if (live.Count != fromFile.Count
                || live.Where((equation, index) => (equation.Range.Text ?? string.Empty).Contains("#") != Text(fromFile[index]).Contains("#")).Any())
                return;
            int start, end;
            var selection = word.Selection;
            try { (start, end) = (selection.Start, selection.End); }
            finally { ComObjects.Release(selection); }
            var count = 0;
            var last = repaired.FindLastIndex(equation => equation is not null);
            // One import per equation: WPS takes about 25 ms for each, whatever its size (12.1.0.29690, measured: 40 numbered
            // equations in 1.5 s); copying the equations from one import of them all (FormattedText) was slower and
            // broke the document.
            using (new DocumentWrite(word, Texts.UndoUpdateNumbers, live[last].Range))
            {
                var changes = new List<ReferenceChange>();
                for (var index = last; index >= 0; index--)
                {
                    if (repaired[index] is not { } equation) continue;
                    var frame = NumberFrame.InEquation(equation);
                    var marks = new NumberMarks(EquationReferences.BookmarksIn(live[index].Range), frame);
                    // the bookmarks over its number are set again by Rebind
                    equation.Descendants().Where(element => element.Name == EquationXml.W + "bookmarkStart" || element.Name == EquationXml.W + "bookmarkEnd").Remove();
                    var written = EquationWriter.Write(live[index].Range, equation,
                        live[index].Display ? WdOMathType.wdOMathDisplay : WdOMathType.wdOMathInline);
                    try { changes.AddRange(EquationReferences.Rebind(document, marks, written, mathType: false, frame)); }
                    finally { ComObjects.Release(written); }
                    count++;
                }
                EquationReferences.Rewrite(document, changes);
                // the numbers only: a table of contents is not rebuilt when a document opens
                NumberUpdate.Numbers(document);
            }
            document.UndoClear();
            document.Saved = saved;
            selection = word.Selection;
            try { selection.SetRange(start, end); }
            finally { ComObjects.Release(selection); }
            word.StatusBar = Texts.Status(Texts.WpsNumbersRepaired(count));
        }
        finally
        {
            live.ForEach(equation => equation.Dispose());
        }
    }

    // The equations of the file's main text in document order, as Word's own list counts them; null when the file is not
    // a Word package that can be read.
    private static List<XElement>? FileEquations(string path)
    {
        var extension = Path.GetExtension(path).ToLowerInvariant();
        if (extension is not (".docx" or ".docm" or ".dotx" or ".dotm") || !File.Exists(path)) return null;
        try
        {
            using var file = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete);
            using var package = new ZipArchive(file, ZipArchiveMode.Read);
            var part = package.GetEntry("word/document.xml");
            if (part is null) return null;
            XDocument xml;
            using (var stream = part.Open()) xml = XDocument.Load(stream, LoadOptions.PreserveWhitespace);
            var body = xml.Root?.Element(EquationXml.W + "body");
            if (body is null) return null;
            // text boxes are stories of their own; a fallback repeats its choice's content
            return body.Descendants(EquationXml.M + "oMath")
                .Where(math => !math.Ancestors().Any(ancestor =>
                    ancestor.Name == EquationXml.M + "oMath" || ancestor.Name == EquationXml.W + "txbxContent" || ancestor.Name == Compatibility + "Fallback"))
                .ToList();
        }
        catch (Exception error) when (error is IOException or InvalidDataException or XmlException or UnauthorizedAccessException)
        {
            return null;
        }
    }

    private static string Text(XElement equation) => string.Concat(equation.Descendants(EquationXml.M + "t").Select(text => text.Value));
}
