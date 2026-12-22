using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;

namespace TexType.Shared;

/// <summary>
/// The JSON form of the messages, as core/protocol (serde) writes it: camelCase fields, the body's kind in "type" (a
/// formula's in "format"), the enums as their names below. Reading is strict: a missing field, a null where the protocol
/// has none, a wrong type or an unknown message is refused (<see cref="FormatException"/>); unknown fields are ignored.
/// Both directions of both kinds of message are here, so that tests/ProtocolCorpus can read and write back every
/// stored message; the add-ins write requests and read responses.
/// </summary>
internal static class MessageJson
{
    private static readonly (Counter Value, string Name)[] Counters =
    [
        (Counter.Chapter, "chapter"),
        (Counter.Section, "section"),
        (Counter.Equation, "equation"),
    ];

    private static readonly (CounterStyle Value, string Name)[] CounterStyles =
    [
        (CounterStyle.Arabic, "arabic"),
        (CounterStyle.UpperRoman, "upperRoman"),
        (CounterStyle.LowerRoman, "lowerRoman"),
        (CounterStyle.UpperLetter, "upperLetter"),
        (CounterStyle.LowerLetter, "lowerLetter"),
    ];

    private static readonly (EquationFormat Value, string Name)[] EquationFormats =
    [
        (EquationFormat.WordEquation, "wordEquation"),
        (EquationFormat.MathType, "mathType"),
    ];

    private static readonly (ConvertTarget Value, string Name)[] ConvertTargets =
    [
        (ConvertTarget.WordEquation, "wordEquation"),
        (ConvertTarget.MathType, "mathType"),
        (ConvertTarget.Latex, "latex"),
    ];

    private static readonly (PanelMark Value, string Name)[] PanelMarks =
    [
        (PanelMark.Inline, "inline"),
        (PanelMark.Display, "display"),
        (PanelMark.Numbered, "numbered"),
    ];

    private static readonly (Host Value, string Name)[] Hosts =
    [
        (Host.Word, "word"),
        (Host.PowerPoint, "powerpoint"),
        (Host.WpsWriter, "wps-writer"),
        (Host.WpsPresentation, "wps-presentation"),
    ];

    private static readonly (ErrorCode Value, string Name)[] ErrorCodes =
    [
        (ErrorCode.ProtocolMismatch, "protocol-mismatch"),
        (ErrorCode.BadRequest, "bad-request"),
        (ErrorCode.EditorFailed, "editor-failed"),
        (ErrorCode.SettingsUnreadable, "settings-unreadable"),
        (ErrorCode.ConversionFailed, "conversion-failed"),
    ];

    // ---- requests

    public static byte[] Write(Request request)
    {
        var json = new JsonWriter().StartObject().Name("id").Integer(request.Id).Name("body").StartObject();
        switch (request.Body)
        {
            case Hello hello:
                Type(json, "hello").Name("protocol").Integer(hello.Protocol).Name("host").String(Name(hello.Host, Hosts))
                    .Name("hostVersion").String(hello.HostVersion).Name("addinVersion").String(hello.AddinVersion);
                break;
            case GetSettings:
                Type(json, "getSettings");
                break;
            case Panel panel:
                Rect(Type(json, "panel").Name("window").Integer(panel.Window).Name("caret"), panel.Caret)
                    .Name("place").StartObject();
                switch (panel.Place)
                {
                    case NewPlace place:
                        json.Name("kind").String("new").Name("mark").String(Name(place.Mark, PanelMarks));
                        break;
                    case EquationPlace place:
                        json.Name("kind").String("equation").Name("equation");
                        Equation(json, place.Equation);
                        break;
                    default:
                        throw new ArgumentException($"no JSON form for {panel.Place.GetType().Name}");
                }
                json.EndObject().Name("focus").Bool(panel.Focus);
                break;
            case PanelWait wait:
                Type(json, "panelWait").Name("after");
                switch (wait.After)
                {
                    case null: json.Null(); break;
                    case PanelWritten written: json.StartObject().Name("kind").String("written").Name("close").Bool(written.Close).EndObject(); break;
                    case PanelRefused refused: json.StartObject().Name("kind").String("refused").Name("message").String(refused.Message).EndObject(); break;
                    default: throw new ArgumentException($"no JSON form for {wait.After.GetType().Name}");
                }
                break;
            case WriteFormula write:
                Type(json, "writeFormula").Name("latex").String(write.Latex).Name("equation");
                Equation(json, write.Equation);
                break;
            case SetInsertFormat set:
                Type(json, "setInsertFormat").Name("format").String(Name(set.Format, EquationFormats));
                break;
            case SetNumberPattern set:
                Type(json, "setNumberPattern").Name("pattern").String(set.Pattern);
                break;
            case ConvertEquations convert:
                Type(json, "convertEquations").Name("equations").StartArray();
                foreach (var equation in convert.Equations)
                {
                    json.StartObject().Name("wordOpenXml").String(equation.WordOpenXml);
                    if (equation.MathTypeObject is { } convertedObject) json.Name("mathTypeObject").String(convertedObject);
                    json.Name("format").String(Name(equation.Format, EquationFormats)).Name("display").Bool(equation.Display)
                        .Name("fontSizePt").Number(equation.FontSizePt).Name("number");
                    Numbering(json, equation.Number).EndObject();
                }
                json.EndArray().Name("target").String(Name(convert.Target, ConvertTargets)).Name("mathFont").String(convert.MathFont);
                break;
            case LatexToEquations latex:
                Type(json, "latexToEquations").Name("paragraphs").StartArray();
                foreach (var paragraph in latex.Paragraphs)
                    json.StartObject().Name("text").String(paragraph.Text).Name("fontSizePt").Number(paragraph.FontSizePt).EndObject();
                json.EndArray().Name("mathFont").String(latex.MathFont);
                break;
            case NumberEquations number:
                Type(json, "numberEquations").Name("equations").StartArray();
                foreach (var equation in number.Equations)
                {
                    json.StartObject().Name("wordOpenXml").String(equation.WordOpenXml).Name("fontSizePt").Number(equation.FontSizePt).Name("number");
                    Numbering(json, equation.Number).EndObject();
                }
                json.EndArray().Name("mathFont").String(number.MathFont);
                break;
            default:
                throw new ArgumentException($"no JSON form for {request.Body.GetType().Name}");
        }
        return json.EndObject().EndObject().ToUtf8();
    }

    public static Request ReadRequest(object? root)
    {
        var message = AsObject(root, "the request");
        var body = Object(message, "body");
        RequestBody read = String(body, "type") switch
        {
            "hello" => new Hello(UInt(body, "protocol"), Enum(body, "host", Hosts), String(body, "hostVersion"), String(body, "addinVersion")),
            "getSettings" => new GetSettings(),
            "panel" => new Panel(ULong(body, "window"), Field(body, "caret") is null ? null : ReadRect(Object(body, "caret")), ReadPlace(Object(body, "place")), Bool(body, "focus")),
            "panelWait" => new PanelWait(Field(body, "after") is null ? null : ReadAfter(Object(body, "after"))),
            "writeFormula" => new WriteFormula(String(body, "latex"), ReadEquation(Object(body, "equation"))),
            "setInsertFormat" => new SetInsertFormat(Enum(body, "format", EquationFormats)),
            "setNumberPattern" => new SetNumberPattern(String(body, "pattern")),
            "convertEquations" => new ConvertEquations(
                Items(body, "equations", item =>
                {
                    var e = AsObject(item, "an equation");
                    return new ConvertEquation(String(e, "wordOpenXml"), Enum(e, "format", EquationFormats), Bool(e, "display"),
                        Double(e, "fontSizePt"), NumberingOrNull(e, "number"))
                    {
                        MathTypeObject = OptionalString(e, "mathTypeObject"),
                    };
                }),
                Enum(body, "target", ConvertTargets), String(body, "mathFont")),
            "latexToEquations" => new LatexToEquations(
                Items(body, "paragraphs", item =>
                {
                    var p = AsObject(item, "a paragraph");
                    return new TextParagraph(String(p, "text"), Double(p, "fontSizePt"));
                }),
                String(body, "mathFont")),
            "numberEquations" => new NumberEquations(
                Items(body, "equations", item =>
                {
                    var e = AsObject(item, "an equation");
                    return new NumberEquation(String(e, "wordOpenXml"), Double(e, "fontSizePt"), NumberingOrNull(e, "number"));
                }),
                String(body, "mathFont")),
            var other => throw new FormatException($"an unknown request '{other}'"),
        };
        return new Request(ULong(message, "id"), read);
    }

    // ---- responses

    public static byte[] Write(Response response)
    {
        var json = new JsonWriter().StartObject().Name("id").Integer(response.Id).Name("body").StartObject();
        switch (response.Body)
        {
            case Welcome welcome:
                Type(json, "welcome").Name("protocol").Integer(welcome.Protocol).Name("appVersion").String(welcome.AppVersion);
                break;
            case UserSettings settings:
                Type(json, "settings").Name("settings").Value(settings.Settings);
                break;
            case FormulaEdited edited:
                Type(json, "formulaEdited").Name("formula");
                Formula(json, edited.Formula);
                break;
            case EquationsConverted converted:
                Type(json, "equationsConverted").Name("equations").StartArray();
                foreach (var equation in converted.Equations) Converted(json, equation);
                json.EndArray();
                break;
            case LatexConverted latex:
                Type(json, "latexConverted").Name("paragraphs").StartArray();
                foreach (var paragraph in latex.Paragraphs)
                {
                    json.StartArray();
                    foreach (var found in paragraph)
                    {
                        json.StartObject().Name("start").Integer(found.Start).Name("end").Integer(found.End)
                            .Name("source").String(found.Source).Name("display").Bool(found.Display).Name("result");
                        Converted(json, found.Result);
                        json.EndObject();
                    }
                    json.EndArray();
                }
                json.EndArray();
                break;
            case Cancelled:
                Type(json, "cancelled");
                break;
            case Shown:
                Type(json, "shown");
                break;
            case PanelInsert insert:
                Type(json, "panelInsert").Name("latex").String(insert.Latex).Name("mark").String(Name(insert.Mark, PanelMarks));
                break;
            case PanelClosed:
                Type(json, "panelClosed");
                break;
            case PanelSummon:
                Type(json, "panelSummon");
                break;
            case AppError error:
                Type(json, "error").Name("code").String(Name(error.Code, ErrorCodes)).Name("message").String(error.Message);
                break;
            default:
                throw new ArgumentException($"no JSON form for {response.Body.GetType().Name}");
        }
        return json.EndObject().EndObject().ToUtf8();
    }

    public static Response ReadResponse(object? root)
    {
        var message = AsObject(root, "the response");
        var body = Object(message, "body");
        ResponseBody read = String(body, "type") switch
        {
            "welcome" => new Welcome(UInt(body, "protocol"), String(body, "appVersion")),
            "settings" => new UserSettings(Object(body, "settings")),
            "formulaEdited" => new FormulaEdited(ReadFormula(Object(body, "formula"))),
            "equationsConverted" => new EquationsConverted(Items(body, "equations", item => ReadConverted(AsObject(item, "an equation")))),
            "latexConverted" => new LatexConverted(Items(body, "paragraphs", paragraph =>
                AsArray(paragraph, "a paragraph").Select(found => ReadFound(AsObject(found, "a formula"))).ToArray())),
            "cancelled" => new Cancelled(),
            "shown" => new Shown(),
            "panelInsert" => new PanelInsert(String(body, "latex"), Enum(body, "mark", PanelMarks)),
            "panelClosed" => new PanelClosed(),
            "panelSummon" => new PanelSummon(),
            "error" => new AppError(Enum(body, "code", ErrorCodes), String(body, "message")),
            var other => throw new FormatException($"an unknown message '{other}'"),
        };
        return new Response(ULong(message, "id"), read);
    }

    /// <summary>A setting's value as one of the protocol's enums (core/settings writes them with the same names).</summary>
    public static EquationFormat EquationFormatOf(object? value, string name) => EnumOf(value, name, EquationFormats);

    private static FoundLatex ReadFound(JsonObject found) =>
        new(UInt(found, "start"), UInt(found, "end"), String(found, "source"), Bool(found, "display"), ReadConverted(Object(found, "result")));

    private static Converted ReadConverted(JsonObject converted) => String(converted, "type") switch
    {
        "formula" => new ConvertedFormula(ReadFormula(Object(converted, "formula"))),
        "latex" => new ConvertedLatex(String(converted, "text")),
        "failed" => new ConversionFailed(String(converted, "message")),
        var other => throw new FormatException($"an unknown conversion result '{other}'"),
    };

    private static Formula ReadFormula(JsonObject formula) => String(formula, "format") switch
    {
        "wordEquation" => new WordEquationFormula(String(formula, "omml"), Double(formula, "fontSizePt")),
        "mathType" => new MathTypeFormula(String(formula, "object"), String(formula, "picture"), Double(formula, "widthPt"),
            Double(formula, "heightPt"), Double(formula, "depthPt"), Double(formula, "fontSizePt")),
        var other => throw new FormatException($"an unknown formula format '{other}'"),
    };

    private static void Converted(JsonWriter json, Converted converted)
    {
        json.StartObject();
        switch (converted)
        {
            case ConvertedFormula formula:
                Type(json, "formula").Name("formula");
                Formula(json, formula.Formula);
                break;
            case ConvertedLatex latex:
                Type(json, "latex").Name("text").String(latex.Text);
                break;
            case ConversionFailed failed:
                Type(json, "failed").Name("message").String(failed.Message);
                break;
            default:
                throw new ArgumentException($"no JSON form for {converted.GetType().Name}");
        }
        json.EndObject();
    }

    private static void Formula(JsonWriter json, Formula formula)
    {
        json.StartObject();
        switch (formula)
        {
            case WordEquationFormula word:
                json.Name("format").String("wordEquation").Name("omml").String(word.Omml).Name("fontSizePt").Number(word.FontSizePt);
                break;
            case MathTypeFormula mathType:
                json.Name("format").String("mathType").Name("object").String(mathType.Object).Name("picture").String(mathType.Picture)
                    .Name("widthPt").Number(mathType.WidthPt).Name("heightPt").Number(mathType.HeightPt)
                    .Name("depthPt").Number(mathType.DepthPt).Name("fontSizePt").Number(mathType.FontSizePt);
                break;
            default:
                throw new ArgumentException($"no JSON form for {formula.GetType().Name}");
        }
        json.EndObject();
    }

    // ---- parts

    private static void Equation(JsonWriter json, EditEquation edit)
    {
        json.StartObject().Name("wordOpenXml").String(edit.WordOpenXml);
        if (edit.MathTypeObject is { } editedObject) json.Name("mathTypeObject").String(editedObject);
        json.Name("format").String(edit.Format is { } format ? Name(format, EquationFormats) : null)
            .Name("display").Bool(edit.Display).Name("number");
        Numbering(json, edit.Number).Name("mathFont").String(edit.MathFont).Name("fontSizePt").Number(edit.FontSizePt).EndObject();
    }

    private static EditEquation ReadEquation(JsonObject e) =>
        new(StringOrNull(e, "wordOpenXml"), Field(e, "format") is null ? null : Enum(e, "format", EquationFormats), Bool(e, "display"),
            NumberingOrNull(e, "number"), String(e, "mathFont"), Double(e, "fontSizePt"))
        {
            MathTypeObject = OptionalString(e, "mathTypeObject"),
        };

    private static ScreenRect ReadRect(JsonObject r) => new(Int(r, "left"), Int(r, "top"), Int(r, "right"), Int(r, "bottom"));

    private static PanelPlace ReadPlace(JsonObject place) => String(place, "kind") switch
    {
        "new" => new NewPlace(Enum(place, "mark", PanelMarks)),
        "equation" => new EquationPlace(ReadEquation(Object(place, "equation"))),
        var other => throw new FormatException($"an unknown panel place '{other}'"),
    };

    private static PanelAfter ReadAfter(JsonObject after) => String(after, "kind") switch
    {
        "written" => new PanelWritten(Bool(after, "close")),
        "refused" => new PanelRefused(String(after, "message")),
        var other => throw new FormatException($"an unknown panel outcome '{other}'"),
    };

    private static JsonWriter Type(JsonWriter json, string type) => json.Name("type").String(type);

    private static JsonWriter Rect(JsonWriter json, ScreenRect? rect) =>
        rect is null
            ? json.Null()
            : json.StartObject().Name("left").Integer((long)rect.Left).Name("top").Integer((long)rect.Top)
                .Name("right").Integer((long)rect.Right).Name("bottom").Integer((long)rect.Bottom).EndObject();

    private static JsonWriter Numbering(JsonWriter json, EquationNumbering? number)
    {
        if (number is null) return json.Null();
        json.StartObject().Name("label").String(number.Label).Name("parts").StartArray();
        foreach (var part in number.Parts)
        {
            json.StartObject().Name("kind");
            switch (part)
            {
                case NumberText text: json.String("text").Name("text").String(text.Text); break;
                case NumberCounter counter:
                    json.String("counter").Name("counter").String(Name(counter.Counter, Counters))
                        .Name("style").String(Name(counter.Style, CounterStyles));
                    break;
                default: throw new ArgumentException($"no JSON form for {part.GetType().Name}");
            }
            json.EndObject();
        }
        return json.EndArray().EndObject();
    }

    private static EquationNumbering? NumberingOrNull(JsonObject obj, string name)
    {
        if (Field(obj, name) is null) return null;
        var number = Object(obj, name);
        return new EquationNumbering(String(number, "label"), Items(number, "parts", item => ReadPart(AsObject(item, "a part"))));
    }

    private static NumberPart ReadPart(JsonObject part) => String(part, "kind") switch
    {
        "text" => new NumberText(String(part, "text")),
        "counter" => new NumberCounter(Enum(part, "counter", Counters), Enum(part, "style", CounterStyles)),
        var other => throw new FormatException($"an unknown part of a number '{other}'"),
    };

    private static string Name<T>(T value, (T Value, string Name)[] names) where T : struct, System.Enum
    {
        foreach (var (each, name) in names)
            if (EqualityComparer<T>.Default.Equals(each, value)) return name;
        throw new ArgumentException($"no JSON name for {typeof(T).Name}.{value}");
    }

    private static T Enum<T>(JsonObject obj, string name, (T Value, string Name)[] names) where T : struct, System.Enum =>
        EnumOf(Field(obj, name), name, names);

    private static T EnumOf<T>(object? value, string name, (T Value, string Name)[] names) where T : struct, System.Enum
    {
        var text = value as string ?? throw Wrong(name, "a name");
        foreach (var (each, known) in names)
            if (known == text) return each;
        throw new FormatException($"'{name}' has the unknown value '{text}'");
    }

    private static object? Field(JsonObject obj, string name) =>
        obj.TryGet(name, out var value) ? value : throw new FormatException($"the field '{name}' is missing");

    private static string String(JsonObject obj, string name) => Field(obj, name) as string ?? throw Wrong(name, "a string");

    private static string? StringOrNull(JsonObject obj, string name) => Field(obj, name) is null ? null : String(obj, name);

    // A field the protocol leaves out when it has no value.
    private static string? OptionalString(JsonObject obj, string name) =>
        obj.TryGet(name, out var value) && value is not null ? value as string ?? throw Wrong(name, "a string") : null;

    private static bool Bool(JsonObject obj, string name) => Field(obj, name) is bool value ? value : throw Wrong(name, "true or false");

    private static JsonObject Object(JsonObject obj, string name) => Field(obj, name) as JsonObject ?? throw Wrong(name, "an object");

    private static JsonObject AsObject(object? value, string what) => value as JsonObject ?? throw new FormatException($"{what} is not an object");

    private static JsonArray AsArray(object? value, string what) => value as JsonArray ?? throw new FormatException($"{what} is not an array");

    private static T[] Items<T>(JsonObject obj, string name, Func<object?, T> read) =>
        (Field(obj, name) as JsonArray ?? throw Wrong(name, "an array")).Select(read).ToArray();

    private static double Double(JsonObject obj, string name)
    {
        var number = Field(obj, name) as JsonNumber ?? throw Wrong(name, "a number");
        try
        {
            return double.Parse(number.Text, NumberStyles.Float, CultureInfo.InvariantCulture);
        }
        catch (OverflowException)
        {
            throw new FormatException($"'{name}' is out of range");
        }
    }

    private static ulong ULong(JsonObject obj, string name)
    {
        // a whole number without sign, fraction or exponent
        var number = Field(obj, name) as JsonNumber ?? throw Wrong(name, "a number");
        try
        {
            return ulong.Parse(number.Text, NumberStyles.None, CultureInfo.InvariantCulture);
        }
        catch (Exception error) when (error is OverflowException or FormatException)
        {
            throw new FormatException($"'{name}' is not a whole number in range");
        }
    }

    private static int Int(JsonObject obj, string name)
    {
        // a whole number, perhaps negative, without fraction or exponent
        var number = Field(obj, name) as JsonNumber ?? throw Wrong(name, "a number");
        try
        {
            return int.Parse(number.Text, NumberStyles.AllowLeadingSign, CultureInfo.InvariantCulture);
        }
        catch (Exception error) when (error is OverflowException or FormatException)
        {
            throw new FormatException($"'{name}' is not a whole number in range");
        }
    }

    private static uint UInt(JsonObject obj, string name) =>
        ULong(obj, name) is var value && value <= uint.MaxValue ? (uint)value : throw new FormatException($"'{name}' is out of range");

    private static FormatException Wrong(string name, string expected) => new($"'{name}' is not {expected}");
}
