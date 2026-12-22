using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text.Json;
using System.Xml.Linq;
using TexType.Shared;
using TexType.Word;

// Equation number formats against MathType 6.9's own (testing/corpus/mathtype/numbers.jsonl): the field the add-in writes
// for a format is the one MathType's Insert Number writes, its numbers read the same, and what MathType's dialog shows for
// the format is known. Then what the user may not enter, Word's counting styles, the frame
// of a Word equation's number, and which chapter / section breaks a document lacks.
// Usage: Numbering <testing/corpus/mathtype/numbers.jsonl>. Exits with 1 when a check failed.

if (args.Length != 1)
{
    Console.Error.WriteLine("usage: Numbering <testing/corpus/mathtype/numbers.jsonl>");
    return 2;
}

var failures = 0;
void Check(bool ok, string what)
{
    if (ok) return;
    failures++;
    Console.WriteLine($"wrong: {what}");
}
void Same(string actual, string expected, string what) => Check(actual == expected, $"{what}: {actual}, not {expected}");

// the counters of the row's four numbers: the first two, one after a section break, one after a chapter break
(int Chapter, int Section, int Equation)[] counts = [(1, 1, 1), (1, 1, 2), (1, 2, 1), (2, 1, 1)];
var rows = File.ReadAllLines(args[0]);
foreach (var row in rows)
{
    using var json = JsonDocument.Parse(row);
    string Text(string name) => json.RootElement.GetProperty(name).GetString()!;
    var text = Text("format");
    var format = NumberPattern.Of(text);
    if (format is null)
    {
        Check(false, $"{text} is not read");
        continue;
    }
    Same(Code(MathTypeNumber.Runs(format)), Text("code"), $"{text}, the field");
    var shown = json.RootElement.GetProperty("shown").EnumerateArray().Select(number => number.GetString()!).ToArray();
    for (var k = 0; k < counts.Length; k++)
        Same(format.Format(counts[k].Chapter, counts[k].Section, counts[k].Equation), shown[k], $"{text}, number {k + 1}");
    var (simple, dialog) = NumberPattern.MathTypeShows(text);
    Same(dialog, Text("dialog"), $"{text}, MathType's dialog");
    Check(simple == json.RootElement.GetProperty("simple").GetBoolean(), $"{text}: simple is {simple}");
    // the user cannot have a format MathType would show as another one
    Check(NumberPattern.Problem(text) is null == (dialog == text), $"{text}: {NumberPattern.Problem(text) ?? "allowed"}");
}
Check(rows.Length == 30, $"{rows.Length} formats measured, not 30");

foreach (var text in new[]
{
    "", " (#E1)", "(#E1) ", "(#C1-)", "(#E1#)", "(#E1.#E1)", "(#Cx-#E1)", "(\\#E1)", "(#E1\t)", "#", "#E",
})
    Check(NumberPattern.Problem(text) is not null, $"the user may enter '{text}'");
foreach (var text in new[] { "(#C1)", "(#E1.#E1)", "#(#E1)", "(#c1.#e1)" })
    Check(NumberPattern.Of(text) is null, $"a Word equation would be numbered in {text}");

foreach (var (value, roman, letter) in new[] { (0, "0", "0"), (1, "I", "A"), (4, "IV", "D"), (26, "XXVI", "Z"), (27, "XXVII", "AA"), (53, "LIII", "AAA") })
{
    Same(NumberPattern.Written(value, CounterStyle.UpperRoman), roman, $"{value} in roman");
    Same(NumberPattern.Written(value, CounterStyle.LowerRoman), roman.ToLowerInvariant(), $"{value} in lower roman");
    Same(NumberPattern.Written(value, CounterStyle.UpperLetter), letter, $"{value} as a letter");
    Same(NumberPattern.Written(value, CounterStyle.LowerLetter), letter.ToLowerInvariant(), $"{value} as a lower letter");
}
// the appendix's format until the user chooses one
foreach (var (main, appendix) in new[]
{
    ("(#C1.#E1)", "(#CA.#E1)"), ("(#C1-#E1)", "(#CA-#E1)"), ("(#C1.#S1.#E1)", "(#CA.#S1.#E1)"), ("(#C1.#S1-#E1)", "(#CA.#S1-#E1)"),
    ("(#E1)", "(#CA#E1)"), ("（#CI-#Ea）", "（#CA-#Ea）"), ("(#S1.#E1)", "(#CA.#E1)"), ("式#C1-#E1", "式#CA-#E1"),
})
    Same(NumberPattern.Of(main)!.ForAppendix().Text, appendix, $"the appendix's format for {main}");
foreach (CounterStyle style in Enum.GetValues(typeof(CounterStyle)))
    Check(NumberPattern.StyleOf(NumberPattern.SwitchOf(style)) == style, $"the switch of {style} reads as {NumberPattern.StyleOf(NumberPattern.SwitchOf(style))}");

// a Word equation as Word exports it: the number's brackets are its delimiter's or text, words stand in the text
foreach (var (number, opening, closing) in new[]
{
    ("<m:r><m:t>#</m:t></m:r><m:d><m:dPr/><m:e>{0}</m:e></m:d>", "(", ")"),
    ("<m:r><m:t>#</m:t></m:r><m:r><m:t>式</m:t></m:r><m:d><m:dPr><m:begChr m:val=\"[\"/><m:endChr m:val=\"]\"/></m:dPr><m:e><m:r><m:t>附</m:t></m:r>{0}</m:e></m:d><m:r><m:t>a</m:t></m:r>", "式[附", "]a"),
    ("<m:r><m:t>+c#（</m:t></m:r>{0}<m:r><m:t>）</m:t></m:r>", "（", "）"),
    ("<m:r><m:t>#</m:t></m:r>{0}", "", ""),
})
{
    const string field = "<m:r><w:fldChar w:fldCharType=\"begin\"/></m:r><m:r><m:t> SEQ {0} </m:t></m:r><m:r><w:fldChar w:fldCharType=\"separate\"/></m:r><m:r><m:t>1</m:t></m:r><m:r><w:fldChar w:fldCharType=\"end\"/></m:r>";
    var counters = string.Format(field, "MTChap \\c") + "<m:r><m:t>.</m:t></m:r>" + string.Format(field, "Equation");
    var equation = "<m:oMath xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\" xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><m:eqArr><m:e><m:d><m:e><m:r><m:t>a#b</m:t></m:r></m:e></m:d>"
        + string.Format(number, counters) + "</m:e></m:eqArr></m:oMath>";
    var frame = NumberFrame.InEquation(XElement.Parse(equation));
    Check(frame == new NumberFrame(opening, closing), $"the frame {opening} {closing} reads as {frame.Opening} {frame.Closing}");
}

// Which breaks a document lacks. C a chapter heading, S a section heading, t text, c a chapter break, s a section break;
// A the appendix's break (its format follows the main text's); a break text has pushed away from its heading is put back
// under it.
foreach (var (format, document, expected) in new[]
{
    // chapter 1 begins at the document's start, every further chapter after its heading
    ("(#C1.#E1)", "CtCt", "cCtCct"),
    ("(#C1.#E1)", "tCtCt", "ctCtCct"),
    ("(#C1.#E1)", "t", "ct"),
    ("(#C1.#E1)", "cCtCctCct", "cCtCctCct"),
    // the user's break before a heading or in it (a heading of its own here), an empty chapter
    ("(#C1.#E1)", "cCtcCt", "cCtcCt"),
    ("(#C1.#E1)", "cCtCcCt", "cCtCcCct"),
    // text typed between a heading and its break, and a break of MathType's below the heading's first paragraph
    ("(#C1.#E1)", "cCtCttctCct", "cCtCctttCct"),
    ("(#C1.#E1)", "CtctCt", "CtctCct"),
    // a chapter break in a chapter whose heading has its own stays the user's
    ("(#C1.#E1)", "cCtCctct", "cCtCctct"),
    // sections: every one but the first of its chapter
    ("(#C1.#S1.#E1)", "CStStCSt", "cCStSstCcSt"),
    ("(#C1.#S1.#E1)", "cCStStstCcStSst", "cCStSsttCcStSst"),
    // by section alone the user places the breaks; without a chapter or section none are needed
    ("(#S1.#E1)", "CtCt", "cCtCt"),
    ("(#S1.#E1)", "CtsCt", "CtsCt"),
    // the appendix: its break counts the heading right after it, or the one whose own break it follows, or (marked in the
    // text) the first one after it; every further chapter has a break
    ("(#C1.#E1)", "cCtCctACtCt", "cCtCctACtCct"),
    ("(#C1.#E1)", "cCtCcAtCt", "cCtCcAtCct"),
    ("(#C1.#E1)", "cCtAtCtCt", "cCtAtCtCct"),
    ("(#C1.#E1)", "cCtCAtCt", "cCtCAtCct"),
    ("(#C1.#E1)", "CtCtACt", "cCtCctACt"),
    ("(#C1.#E1)", "cCtCtctACtCttct", "cCtCcttACtCcttt"),
    ("(#C1.#S1.#E1)", "cCSttACStStCSt", "cCSttACStSstCcSt"),
    ("(#E1)", "CtCtACtCt", "CtCtACtCct"),
    ("(#S1.#E1)", "CtACtCt", "cCtACtCct"),
})
{
    const int width = 10;
    var breaks = new List<Break>();
    var headings = new List<Heading>();
    int? appendix = document.IndexOf('A') is var at and >= 0 ? at * width : null;
    for (var k = 0; k < document.Length; k++)
    {
        var (start, end) = (k * width, (k + 1) * width);
        if (document[k] is 'c' or 's' or 'A') breaks.Add(new Break(start, end, document[k] != 's'));
        else if (document[k] is 'C' or 'S') headings.Add(new Heading(start, end, Math.Max(0, start - width), document[k] == 'C'));
    }
    var made = document.Select(letter => letter.ToString()).ToList();
    foreach (var place in BreakPlaces.Missing(breaks, headings, new NumberFormats(NumberPattern.Of(format)!, appendix, null)).OrderByDescending(place => place.Position))
    {
        if (place.Astray is { } astray) made.RemoveAt(astray.Start / width);
        made.Insert(place.Position / width, place.Kind == BreakKind.Section ? "s" : "c");
    }
    Same(string.Concat(made), expected, $"the breaks of {document} for {format}");
}

Console.WriteLine(failures == 0 ? "numbering: ok" : $"numbering: {failures} failure(s)");
return failures == 0 ? 0 : 1;

// A field's code as Word's Field.Code gives it: the fields in it between U+0013 and U+0015, their results left out.
static string Code(IEnumerable<XElement> runs)
{
    XNamespace w = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
    var code = string.Empty;
    var inResult = false;
    foreach (var run in runs)
    {
        switch ((string?)run.Element(w + "fldChar")?.Attribute(w + "fldCharType"))
        {
            case "begin": code += '\u0013'; break;
            case "separate": inResult = true; break;
            case "end": code += '\u0015'; inResult = false; break;
            default: if (!inResult) code += run.Element(w + "instrText")!.Value; break;
        }
    }
    return code.Substring(1, code.Length - 2);
}
