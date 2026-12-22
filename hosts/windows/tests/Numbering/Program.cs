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
// the format is known. Then what the user may not enter, Word's counting styles, and the frame of a Word equation's number.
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
