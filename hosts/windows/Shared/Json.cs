using System;
using System.Collections.Generic;
using System.Globalization;
using System.Text;

namespace TexType.Shared;

// JSON (RFC 8259) for the protocol, written here instead of taken from System.Text.Json: Office loads every COM add-in
// into one AppDomain, where a library is loaded once under its name, so the add-in ships no library another add-in may
// ship in another version (with another add-in that ships System.Text.Json loaded too, one of them got the other's copy
// and failed, measured 2026-11-30). A value read is null, a bool, a string, a JsonNumber, a JsonArray or a JsonObject.

/// <summary>A JSON number as it was written; the protocol's readers take the type a field needs from it.</summary>
public sealed class JsonNumber(string text)
{
    public string Text { get; } = text;
}

/// <summary>A JSON array: its values in order.</summary>
public sealed class JsonArray : List<object?>
{
}

/// <summary>A JSON object: its fields in the order they were written; a name appears once.</summary>
public sealed class JsonObject
{
    private readonly List<KeyValuePair<string, object?>> fields = [];
    private readonly Dictionary<string, int> index = new(StringComparer.Ordinal);

    public IReadOnlyList<KeyValuePair<string, object?>> Fields => fields;

    public void Add(string name, object? value)
    {
        if (index.ContainsKey(name)) throw new FormatException($"the field '{name}' appears twice");
        index[name] = fields.Count;
        fields.Add(new KeyValuePair<string, object?>(name, value));
    }

    public bool TryGet(string name, out object? value)
    {
        if (index.TryGetValue(name, out var at))
        {
            value = fields[at].Value;
            return true;
        }
        value = null;
        return false;
    }
}

/// <summary>Reads JSON; malformed JSON is refused with a <see cref="FormatException"/>.</summary>
public static class Json
{
    private const int MaxDepth = 64;
    private static readonly UTF8Encoding StrictUtf8 = new(encoderShouldEmitUTF8Identifier: false, throwOnInvalidBytes: true);

    public static object? Parse(byte[] utf8)
    {
        string text;
        try
        {
            text = StrictUtf8.GetString(utf8);
        }
        catch (DecoderFallbackException)
        {
            throw new FormatException("the message is not valid UTF-8");
        }
        return Parse(text);
    }

    public static object? Parse(string text)
    {
        var reader = new Reader(text);
        var value = reader.Value(0);
        reader.End();
        return value;
    }

    private sealed class Reader(string text)
    {
        private int at;

        public object? Value(int depth)
        {
            if (depth > MaxDepth) throw Error("the JSON is nested too deeply");
            SkipSpace();
            if (at >= text.Length) throw Error("the JSON ends early");
            switch (text[at])
            {
                case '{': return Object(depth);
                case '[': return Array(depth);
                case '"': return String();
                case 't': Word("true"); return true;
                case 'f': Word("false"); return false;
                case 'n': Word("null"); return null;
                default: return Number();
            }
        }

        public void End()
        {
            SkipSpace();
            if (at < text.Length) throw Error("text follows the JSON value");
        }

        private JsonObject Object(int depth)
        {
            at++;
            var result = new JsonObject();
            SkipSpace();
            if (Next('}')) return result;
            while (true)
            {
                SkipSpace();
                if (at >= text.Length || text[at] != '"') throw Error("a field name is missing");
                var name = String();
                SkipSpace();
                Expect(':');
                result.Add(name, Value(depth + 1));
                SkipSpace();
                if (Next(',')) continue;
                Expect('}');
                return result;
            }
        }

        private JsonArray Array(int depth)
        {
            at++;
            var result = new JsonArray();
            SkipSpace();
            if (Next(']')) return result;
            while (true)
            {
                result.Add(Value(depth + 1));
                SkipSpace();
                if (Next(',')) continue;
                Expect(']');
                return result;
            }
        }

        private string String()
        {
            at++;
            StringBuilder? built = null;
            var start = at;
            while (true)
            {
                if (at >= text.Length) throw Error("a string is not closed");
                var c = text[at];
                if (c == '"')
                {
                    var tail = text.Substring(start, at - start);
                    at++;
                    return built is null ? tail : built.Append(tail).ToString();
                }
                if (c < ' ') throw Error("a control character in a string");
                if (c != '\\')
                {
                    at++;
                    continue;
                }
                built ??= new StringBuilder();
                built.Append(text, start, at - start);
                at++;
                if (at >= text.Length) throw Error("a string is not closed");
                switch (text[at++])
                {
                    case '"': built.Append('"'); break;
                    case '\\': built.Append('\\'); break;
                    case '/': built.Append('/'); break;
                    case 'b': built.Append('\b'); break;
                    case 'f': built.Append('\f'); break;
                    case 'n': built.Append('\n'); break;
                    case 'r': built.Append('\r'); break;
                    case 't': built.Append('\t'); break;
                    case 'u': built.Append(Hex()); break;
                    default: throw Error("an unknown escape in a string");
                }
                start = at;
            }
        }

        private char Hex()
        {
            if (at + 4 > text.Length) throw Error("a string is not closed");
            var code = 0;
            for (var digit = 0; digit < 4; digit++)
            {
                var h = text[at++];
                code = code * 16 + h switch
                {
                    >= '0' and <= '9' => h - '0',
                    >= 'a' and <= 'f' => h - 'a' + 10,
                    >= 'A' and <= 'F' => h - 'A' + 10,
                    _ => throw Error("a malformed character escape"),
                };
            }
            return (char)code;
        }

        private JsonNumber Number()
        {
            var start = at;
            Next('-');
            if (!Next('0'))
            {
                if (at >= text.Length || text[at] is < '1' or > '9') throw Error("an unexpected character");
                Digits();
            }
            if (Next('.') && !Digits()) throw Error("a malformed number");
            if (Next('e') || Next('E'))
            {
                if (!Next('+')) Next('-');
                if (!Digits()) throw Error("a malformed number");
            }
            return new JsonNumber(text.Substring(start, at - start));
        }

        private bool Digits()
        {
            var start = at;
            while (at < text.Length && text[at] is >= '0' and <= '9') at++;
            return at > start;
        }

        private void Word(string word)
        {
            if (string.CompareOrdinal(text, at, word, 0, word.Length) != 0) throw Error("an unexpected character");
            at += word.Length;
        }

        private bool Next(char c)
        {
            if (at >= text.Length || text[at] != c) return false;
            at++;
            return true;
        }

        private void Expect(char c)
        {
            if (!Next(c)) throw Error($"'{c}' expected");
        }

        private void SkipSpace()
        {
            while (at < text.Length && text[at] is ' ' or '\t' or '\n' or '\r') at++;
        }

        private FormatException Error(string what) => new($"{what} at character {at}");
    }
}

/// <summary>Writes JSON: compact, UTF-8, strings escaped where JSON requires it.</summary>
public sealed class JsonWriter
{
    private readonly StringBuilder text = new();
    // a value was written at this level: the next one needs a comma
    private bool comma;

    public JsonWriter StartObject() => Open('{');

    public JsonWriter EndObject() => Close('}');

    public JsonWriter StartArray() => Open('[');

    public JsonWriter EndArray() => Close(']');

    public JsonWriter Name(string name)
    {
        Separate();
        Quote(name);
        text.Append(':');
        comma = false;
        return this;
    }

    public JsonWriter String(string? value)
    {
        Separate();
        if (value is null) text.Append("null");
        else Quote(value);
        comma = true;
        return this;
    }

    public JsonWriter Bool(bool value) => Literal(value ? "true" : "false");

    public JsonWriter Null() => Literal("null");

    public JsonWriter Integer(ulong value) => Literal(value.ToString(CultureInfo.InvariantCulture));

    /// <summary>A whole number that may be negative (a screen coordinate left of the main screen).</summary>
    public JsonWriter Integer(long value) => Literal(value.ToString(CultureInfo.InvariantCulture));

    public JsonWriter Number(double value) =>
        double.IsNaN(value) || double.IsInfinity(value)
            ? throw new ArgumentException($"JSON has no number for {value}")
            : Literal(value.ToString("R", CultureInfo.InvariantCulture));

    /// <summary>A value as <see cref="Json"/> reads it, written back unchanged (numbers as they were written).</summary>
    public JsonWriter Value(object? value)
    {
        switch (value)
        {
            case null: return Null();
            case bool flag: return Bool(flag);
            case string s: return String(s);
            case JsonNumber number: return Literal(number.Text);
            case JsonArray array:
                StartArray();
                foreach (var item in array) Value(item);
                return EndArray();
            case JsonObject obj:
                StartObject();
                foreach (var field in obj.Fields) Name(field.Key).Value(field.Value);
                return EndObject();
            default: throw new ArgumentException($"no JSON value is a {value.GetType().Name}");
        }
    }

    public byte[] ToUtf8() => Encoding.UTF8.GetBytes(text.ToString());

    private JsonWriter Open(char c)
    {
        Separate();
        text.Append(c);
        comma = false;
        return this;
    }

    private JsonWriter Close(char c)
    {
        text.Append(c);
        comma = true;
        return this;
    }

    private JsonWriter Literal(string literal)
    {
        Separate();
        text.Append(literal);
        comma = true;
        return this;
    }

    private void Separate()
    {
        if (comma) text.Append(',');
    }

    private void Quote(string value)
    {
        text.Append('"');
        var start = 0;
        for (var i = 0; i < value.Length; i++)
        {
            var c = value[i];
            if (c >= ' ' && c != '"' && c != '\\') continue;
            text.Append(value, start, i - start);
            text.Append(c switch
            {
                '"' => "\\\"",
                '\\' => "\\\\",
                '\n' => "\\n",
                '\r' => "\\r",
                '\t' => "\\t",
                _ => "\\u" + ((int)c).ToString("x4", CultureInfo.InvariantCulture),
            });
            start = i + 1;
        }
        text.Append(value, start, value.Length - start);
        text.Append('"');
    }
}
