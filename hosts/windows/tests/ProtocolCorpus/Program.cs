using System;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.Json;
using TexType.Shared;

// The stored messages in testing/corpus/protocol are the contract between the app and the add-ins: every one is read
// through the add-ins' message types and JSON code (Shared/MessageJson.cs) and written back to the same JSON, compared
// with System.Text.Json as an independent reader (numbers compared by value: 12.0 is 12).
// Usage: ProtocolCorpus <testing/corpus/protocol>. Exits with 1 on the first difference.

if (args.Length != 1)
{
    Console.Error.WriteLine("usage: ProtocolCorpus <testing/corpus/protocol>");
    return 2;
}

var failures = 0;
void Check(string kind, Func<byte[], byte[]> roundTrip)
{
    var files = Directory.GetFiles(Path.Combine(args[0], kind), "*.json").OrderBy(name => name, StringComparer.Ordinal).ToList();
    if (files.Count == 0) throw new InvalidOperationException($"no messages in {kind}");
    foreach (var file in files)
    {
        var stored = File.ReadAllBytes(file);
        string result;
        try
        {
            using var expected = JsonDocument.Parse(stored);
            using var written = JsonDocument.Parse(roundTrip(stored));
            result = Same(expected.RootElement, written.RootElement) ? "ok" : $"written back as {Encoding.UTF8.GetString(roundTrip(stored))}";
        }
        catch (Exception error)
        {
            result = error.Message;
        }
        if (result != "ok") failures++;
        Console.WriteLine($"{kind}/{Path.GetFileName(file)}: {result}");
    }
}

Check("requests", bytes => Protocol.Encode(Protocol.DecodeRequest(bytes)));
Check("responses", bytes => Protocol.Encode(Protocol.DecodeResponse(bytes)));

// The protocol's version and size limit are core/protocol's (its tests compare them with the same file).
using (var constants = JsonDocument.Parse(File.ReadAllBytes(Path.Combine(args[0], "constants.json"))))
{
    var version = constants.RootElement.GetProperty("protocol").GetUInt32();
    var size = constants.RootElement.GetProperty("maxMessageBytes").GetInt32();
    var ok = version == Protocol.Version && size == Protocol.MaxMessageBytes;
    if (!ok) failures++;
    Console.WriteLine($"constants: {(ok ? "ok" : $"the app has protocol {version}, {size} bytes")}");
}

// Every error code the add-ins know is one the app sends: a stored response has it.
var stored = Directory.GetFiles(Path.Combine(args[0], "responses"), "*.json")
    .Select(file => Protocol.DecodeResponse(File.ReadAllBytes(file)).Body)
    .OfType<AppError>()
    .Select(error => error.Code)
    .ToHashSet();
foreach (var code in Enum.GetValues(typeof(ErrorCode)).Cast<ErrorCode>().Where(code => !stored.Contains(code)))
{
    failures++;
    Console.WriteLine($"no stored response with {code}");
}

// Strings that need escapes, and numbers, written as JSON that reads back the same.
var awkward = new FormulaEdited(new WordEquationFormula("q\"b\\s/n\nr\rt\tc\u0001\u001f eé 公式 𝑥", 10.5));
var written = Protocol.Encode(new Response(7, awkward));
using (var parsed = JsonDocument.Parse(written))
{
    var omml = parsed.RootElement.GetProperty("body").GetProperty("formula").GetProperty("omml").GetString();
    var back = (WordEquationFormula)((FormulaEdited)Protocol.DecodeResponse(written).Body).Formula;
    var ok = omml == ((WordEquationFormula)awkward.Formula).Omml && back.Omml == omml && back.FontSizePt == 10.5;
    if (!ok) failures++;
    Console.WriteLine($"escapes: {(ok ? "ok" : Encoding.UTF8.GetString(written))}");
}

// A response that is not valid UTF-8 is refused.
try
{
    Protocol.DecodeResponse([.. Encoding.UTF8.GetBytes("""{"id":3,"body":{"type":"error","code":"editor-failed","message":"""), 0xC3, 0x28, .. Encoding.UTF8.GetBytes("\"}}")]);
    failures++;
    Console.WriteLine("accepted: invalid UTF-8");
}
catch (ProtocolException)
{
    Console.WriteLine("refused: invalid UTF-8");
}

// A response that leaves out a field, has null where the protocol has none, a wrong type, an unknown message or
// malformed JSON is refused.
foreach (var broken in new[]
{
    """{"id":4,"body":{"type":"formulaEdited","formula":{"format":"wordEquation","omml":"x","fontSizePt":"12"}}}""",
    """{"id":-4,"body":{"type":"cancelled"}}""",
    """{"id":4.5,"body":{"type":"cancelled"}}""",
    """{"id":4,"body":{"type":"error","code":"melted","message":"x"}}""",
    """{"id":4,"body":{"type":"cancelled"}} x""",
    """{"id":4,"id":5,"body":{"type":"cancelled"}}""",
    """{"id":4,"body":{"type":"cancelled",}}""",
    """{"id":4,"body":{"type":"error","code":"editor-failed","message":"a\qb"}}""",
    """{"id":4,"body":{"type":"welcome","protocol":2}}""",
    """{"id":4,"body":{"type":"formulaEdited","formula":{"format":"wordEquation","fontSizePt":12.0}}}""",
    """{"id":4,"body":{"type":"formulaEdited","formula":{"format":"wordEquation","omml":null,"fontSizePt":12.0}}}""",
    """{"id":4,"body":{"type":"formulaEdited","formula":null}}""",
    """{"id":4,"body":{"type":"formatDisk"}}""",
})
{
    try
    {
        Protocol.DecodeResponse(Encoding.UTF8.GetBytes(broken));
        failures++;
        Console.WriteLine($"accepted: {broken}");
    }
    catch (ProtocolException error)
    {
        Console.WriteLine($"refused: {broken} ({error.Message})");
    }
}

Console.WriteLine(failures == 0 ? "protocol corpus: ok" : $"protocol corpus: {failures} failure(s)");
return failures == 0 ? 0 : 1;

static bool Same(JsonElement a, JsonElement b) => (a.ValueKind, b.ValueKind) switch
{
    (JsonValueKind.Object, JsonValueKind.Object) =>
        a.EnumerateObject().Count() == b.EnumerateObject().Count()
        && a.EnumerateObject().All(property => b.TryGetProperty(property.Name, out var other) && Same(property.Value, other)),
    (JsonValueKind.Array, JsonValueKind.Array) =>
        a.GetArrayLength() == b.GetArrayLength() && a.EnumerateArray().Zip(b.EnumerateArray(), Same).All(same => same),
    (JsonValueKind.Number, JsonValueKind.Number) => a.GetDecimal() == b.GetDecimal(),
    (JsonValueKind.String, JsonValueKind.String) => a.GetString() == b.GetString(),
    var (x, y) => x == y,
};
