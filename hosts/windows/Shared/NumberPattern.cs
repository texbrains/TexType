using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using System.Text;

namespace TexType.Shared;

/// <summary>
/// An equation number format in MathType's notation, as a document keeps it (MathType's property MTEquationNumber2):
/// #C, #S and #E followed by 1, I, i, A or a are the chapter, section and equation numbers in that style, every other
/// character is text: "(#C1.#E1)" numbers (1.1), "【附#CA-#E1】" 【附A-1】. The notation is read here only; the app gets a
/// number's parts. Read and written as MathType 6.9 and 7.9 do (their macros InsertEquationNumber, InitFormatSettings and
/// GetFormat), checked against MathType 6.9 on 30 formats (testing/corpus/mathtype/numbers.jsonl).
/// </summary>
public sealed class NumberPattern
{
    // in the order of Counter and CounterStyle
    private const string Counters = "CSE";
    private const string Styles = "1IiAa";

    private NumberPattern(string text, NumberPart[] parts)
    {
        Text = text;
        Parts = parts;
    }

    /// <summary>The five formats the numbering menu offers: (1), (1.1), (1-1), (1.1.1) and (1.1-1).</summary>
    public static readonly NumberPattern[] Presets =
        new[] { "(#E1)", "(#C1.#E1)", "(#C1-#E1)", "(#C1.#S1.#E1)", "(#C1.#S1-#E1)" }.Select(text => Of(text)!).ToArray();

    /// <summary>The format in MathType's notation.</summary>
    public string Text { get; }

    /// <summary>What a number in it is made of, in order; two texts never follow each other.</summary>
    public NumberPart[] Parts { get; }

    /// <summary>The text before the first counter and after the last: what a reference to a number has around it.</summary>
    public string Opening => Parts[0] is NumberText first ? first.Text : string.Empty;

    public string Closing => Parts[Parts.Length - 1] is NumberText last ? last.Text : string.Empty;

    public bool Uses(Counter counter) => Parts.OfType<NumberCounter>().Any(part => part.Counter == counter);

    /// <summary>
    /// The format written as <paramref name="text"/>; null for one a Word equation cannot be numbered in: it counts no
    /// equation or a counter twice (each field of a Word equation's series counts one on), or it has a "#" as text (what a
    /// Word equation has before its number).
    /// </summary>
    public static NumberPattern? Of(string text)
    {
        var parts = Read(text);
        var counters = parts.OfType<NumberCounter>().Select(part => part.Counter).ToList();
        return counters.Contains(Counter.Equation) && counters.Distinct().Count() == counters.Count
            && !parts.OfType<NumberText>().Any(part => part.Text.Contains("#"))
                ? new NumberPattern(text, parts)
                : null;
    }

    /// <summary>
    /// Why the user cannot have <paramref name="text"/> as a format, in the user's language, or null: MathType must read
    /// and show it as it is, and a number must be told from the text around it.
    /// </summary>
    public static string? Problem(string text)
    {
        var parts = Read(text);
        var counters = parts.OfType<NumberCounter>().Select(part => part.Counter).ToList();
        if (parts.OfType<NumberText>().Any(part => part.Text.Contains("#"))) return Texts.PatternToken;
        if (!counters.Contains(Counter.Equation)) return Texts.PatternNeedsEquation;
        if (counters.Distinct().Count() < counters.Count) return Texts.PatternCounterTwice;
        if (text.Trim() != text) return Texts.PatternEdgeSpace;
        if (text.Any(c => char.IsControl(c) || c == '\\')) return Texts.PatternCharacter;
        var (_, shown) = MathTypeShows(text);
        return shown == text ? null : Texts.PatternMathTypeShows(shown);
    }

    /// <summary>A counter as the notation writes it: #CA.</summary>
    public static string Token(Counter counter, CounterStyle style) => $"#{Counters[(int)counter]}{Styles[(int)style]}";

    /// <summary>
    /// The format of an appendix until the user chooses one: this one with the chapter as a letter, (A.1) for (1.1) and
    /// (A-1) for (1-1); a format by section alone counts chapters there, and (1), which counts neither, gives (A1).
    /// </summary>
    public NumberPattern ForAppendix()
    {
        var letter = new NumberCounter(Counter.Chapter, CounterStyle.UpperLetter);
        var first = Uses(Counter.Chapter) ? Counter.Chapter : Uses(Counter.Section) ? Counter.Section : Counter.Equation;
        var parts = Parts.SelectMany(part => part is not NumberCounter counter || counter.Counter != first ? [part]
            : first == Counter.Equation ? new[] { letter, part } : [letter]);
        return Of(string.Concat(parts.Select(part => part is NumberCounter counter ? Token(counter.Counter, counter.Style) : ((NumberText)part).Text)))!;
    }

    /// <summary>The number for these values of the counters, as the host shows it.</summary>
    public string Format(int chapter, int section, int equation) => string.Concat(Parts.Select(part => part switch
    {
        NumberCounter { Counter: Counter.Chapter } counter => Written(chapter, counter.Style),
        NumberCounter { Counter: Counter.Section } counter => Written(section, counter.Style),
        NumberCounter counter => Written(equation, counter.Style),
        _ => ((NumberText)part).Text,
    }));

    /// <summary>A counter's value in <paramref name="style"/> as Word's fields show it (0, a counter not begun, as 0).</summary>
    public static string Written(int value, CounterStyle style) => value <= 0
        ? value.ToString(CultureInfo.InvariantCulture)
        : style switch
        {
            CounterStyle.UpperRoman => Roman(value),
            CounterStyle.LowerRoman => Roman(value).ToLowerInvariant(),
            CounterStyle.UpperLetter => Letter(value),
            CounterStyle.LowerLetter => Letter(value).ToLowerInvariant(),
            _ => value.ToString(CultureInfo.InvariantCulture),
        };

    /// <summary>The style's name in a field's \* switch, as MathType writes it.</summary>
    public static string SwitchOf(CounterStyle style) => style switch
    {
        CounterStyle.UpperRoman => "Roman",
        CounterStyle.LowerRoman => "roman",
        CounterStyle.UpperLetter => "Alphabetic",
        CounterStyle.LowerLetter => "alphabetic",
        _ => "Arabic",
    };

    /// <summary>The style a \* switch names, or null for another switch; the case of its first letter is the result's.</summary>
    public static CounterStyle? StyleOf(string name) => name.ToUpperInvariant() switch
    {
        "ARABIC" => CounterStyle.Arabic,
        "ROMAN" => char.IsUpper(name[0]) ? CounterStyle.UpperRoman : CounterStyle.LowerRoman,
        "ALPHABETIC" => char.IsUpper(name[0]) ? CounterStyle.UpperLetter : CounterStyle.LowerLetter,
        _ => null,
    };

    /// <summary>
    /// What MathType's Format Equation Numbers dialog shows for a document with the format <paramref name="text"/>: its
    /// simple format, put together again from the dialog's boxes (which can be another one), or its advanced format, the
    /// text as it is.
    /// </summary>
    public static (bool Simple, string Shown) MathTypeShows(string text)
    {
        const string starts = "([{<";
        const string ends = ")]}>";
        var start = text.Length > 0 ? starts.IndexOf(text[0]) : -1;
        var enclosed = start >= 0 && text[text.Length - 1] == ends[start];
        var styles = new char?[Counters.Length];
        string? separator = null;
        var read = false;
        // (without the closing bracket MathType goes on after as many characters as the opening one's place in its list)
        var position = enclosed ? 1 : start + 1;
        while (position < text.Length)
        {
            var token = text.IndexOf('#', position);
            if (token < 0)
            {
                if (!enclosed || position < text.Length - 1) read = false;
                break;
            }
            var between = text.Substring(position, token - position);
            if (separator is null && between.Length > 0) separator = between;
            else if (between != (separator ?? string.Empty)) return (false, text);
            var counter = token + 1 < text.Length ? Counters.IndexOf(text[token + 1]) : -1;
            if (counter < 0 || token + 2 >= text.Length || Styles.IndexOf(text[token + 2]) < 0) return (false, text);
            styles[counter] = text[token + 2];
            read = true;
            position = token + 3;
        }
        if (!read) return (false, text);
        var numbers = styles.Select((style, k) => style is { } known ? $"#{Counters[k]}{known}" : null).Where(number => number is not null);
        var shown = string.Join(separator ?? string.Empty, numbers);
        return (true, enclosed ? starts[start] + shown + ends[start] : shown);
    }

    // The counters and the text between them; a "#" that begins no counter is text, as in MathType.
    private static NumberPart[] Read(string text)
    {
        var parts = new List<NumberPart>();
        var literal = new StringBuilder();
        void EndLiteral()
        {
            if (literal.Length > 0) parts.Add(new NumberText(literal.ToString()));
            literal.Clear();
        }
        for (var position = 0; position < text.Length; position++)
        {
            var counter = text[position] == '#' && position + 2 < text.Length ? Counters.IndexOf(text[position + 1]) : -1;
            var style = counter < 0 ? -1 : Styles.IndexOf(text[position + 2]);
            if (style < 0)
            {
                literal.Append(text[position]);
                continue;
            }
            EndLiteral();
            parts.Add(new NumberCounter((Counter)counter, (CounterStyle)style));
            position += 2;
        }
        EndLiteral();
        return parts.ToArray();
    }

    private static string Roman(int value)
    {
        (int Value, string Numeral)[] numerals =
        [
            (1000, "M"), (900, "CM"), (500, "D"), (400, "CD"), (100, "C"), (90, "XC"), (50, "L"), (40, "XL"), (10, "X"),
            (9, "IX"), (5, "V"), (4, "IV"), (1, "I"),
        ];
        var text = new StringBuilder();
        foreach (var (amount, numeral) in numerals)
            for (; value >= amount; value -= amount) text.Append(numeral);
        return text.ToString();
    }

    // A to Z, then AA, BB, ...: the letter repeated
    private static string Letter(int value) => new((char)('A' + (value - 1) % 26), (value - 1) / 26 + 1);
}
