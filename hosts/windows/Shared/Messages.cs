using System.Text.Json;
using System.Text.Json.Serialization;

namespace TexType.Shared;

// The messages of core/protocol (messages.rs), field for field. The stored messages in testing/corpus/protocol are
// the contract; tests/ProtocolCorpus reads every one of them through these types.

public sealed record Request(ulong Id, RequestBody Body);

[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(Hello), "hello")]
[JsonDerivedType(typeof(GetSettings), "getSettings")]
[JsonDerivedType(typeof(EditEquation), "editEquation")]
[JsonDerivedType(typeof(SetInsertFormat), "setInsertFormat")]
[JsonDerivedType(typeof(ConvertEquations), "convertEquations")]
[JsonDerivedType(typeof(LatexToEquations), "latexToEquations")]
public abstract record RequestBody;

/// <summary>The first message of every connection.</summary>
public sealed record Hello(uint Protocol, Host Host, string HostVersion, string AddinVersion) : RequestBody;

/// <summary>The user's settings.</summary>
public sealed record GetSettings : RequestBody;

/// <summary>
/// Opens the editor for one Word equation: <paramref name="WordOpenXml"/> is the edited equation's range as the host
/// exports it (the m:oMath, or the run holding a MathType object), or null for a new equation;
/// <paramref name="Format"/> is the edited equation's format, or null for a new one in the format the user inserts
/// in; <paramref name="FontSizePt"/> is the edited equation's size, or the text's where a new one goes (a MathType
/// equation's own size is read by the app). Answered when the user inserts it or closes the editor.
/// </summary>
public sealed record EditEquation(string? WordOpenXml, EquationFormat? Format, bool Display, string MathFont, double FontSizePt)
    : RequestBody;

/// <summary>Sets the format new equations are inserted in; answered with the settings.</summary>
public sealed record SetInsertFormat(EquationFormat Format) : RequestBody;

[JsonConverter(typeof(JsonStringEnumConverter<EquationFormat>))]
public enum EquationFormat
{
    [JsonStringEnumMemberName("wordEquation")] WordEquation,
    [JsonStringEnumMemberName("mathType")] MathType,
}

/// <summary>Converts equations of a document; answered with one result per equation, in order.</summary>
public sealed record ConvertEquations(ConvertEquation[] Equations, ConvertTarget Target, string MathFont) : RequestBody;

/// <summary>One equation to convert: its export, format, type and size (a MathType equation's own size is read by the app).</summary>
public sealed record ConvertEquation(string WordOpenXml, EquationFormat Format, bool Display, double FontSizePt);

[JsonConverter(typeof(JsonStringEnumConverter<ConvertTarget>))]
public enum ConvertTarget
{
    [JsonStringEnumMemberName("wordEquation")] WordEquation,
    [JsonStringEnumMemberName("mathType")] MathType,
    [JsonStringEnumMemberName("latex")] Latex,
}

/// <summary>Turns LaTeX written in paragraphs' text into equations of the format the user inserts in.</summary>
public sealed record LatexToEquations(TextParagraph[] Paragraphs, string MathFont) : RequestBody;

/// <summary>One paragraph's text (its Range.Text) and the size of its text.</summary>
public sealed record TextParagraph(string Text, double FontSizePt);

/// <summary>A formula found in a paragraph's text: where (UTF-16 units of the text), the text there, its type, its equation.</summary>
public sealed record FoundLatex(uint Start, uint End, string Source, bool Display, Converted Result);

/// <summary>One equation after a conversion, or why it was not converted (it stays as it is).</summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(ConvertedWordEquation), "wordEquation")]
[JsonDerivedType(typeof(ConvertedMathType), "mathType")]
[JsonDerivedType(typeof(ConvertedLatex), "latex")]
[JsonDerivedType(typeof(ConversionFailed), "failed")]
public abstract record Converted;

public sealed record ConvertedWordEquation(string Omml, double FontSizePt) : Converted;

public sealed record ConvertedMathType(string Object, string Picture, double WidthPt, double HeightPt, double DepthPt, double FontSizePt)
    : Converted
{
    /// <summary>The same object as the editor's answer, for the writer.</summary>
    public MathTypeEdited AsEdited() => new(Object, Picture, WidthPt, HeightPt, DepthPt, FontSizePt);
}

public sealed record ConvertedLatex(string Text) : Converted;

public sealed record ConversionFailed(string Message) : Converted;

[JsonConverter(typeof(JsonStringEnumConverter<Host>))]
public enum Host
{
    [JsonStringEnumMemberName("word")] Word,
    [JsonStringEnumMemberName("powerpoint")] PowerPoint,
    [JsonStringEnumMemberName("wps-writer")] WpsWriter,
    [JsonStringEnumMemberName("wps-presentation")] WpsPresentation,
}

public sealed record Response(ulong Id, ResponseBody Body);

[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(Welcome), "welcome")]
[JsonDerivedType(typeof(UserSettings), "settings")]
[JsonDerivedType(typeof(EquationEdited), "equationEdited")]
[JsonDerivedType(typeof(MathTypeEdited), "mathTypeEdited")]
[JsonDerivedType(typeof(EquationsConverted), "equationsConverted")]
[JsonDerivedType(typeof(LatexConverted), "latexConverted")]
[JsonDerivedType(typeof(Cancelled), "cancelled")]
[JsonDerivedType(typeof(AppError), "error")]
public abstract record ResponseBody;

public sealed record Welcome(uint Protocol, string AppVersion) : ResponseBody;

/// <summary>The settings are defined in core/settings; the add-ins read only a few of them (<see cref="SettingsView"/>), so they stay JSON.</summary>
public sealed record UserSettings(JsonElement Settings) : ResponseBody;

/// <summary>The edited equation: one m:oMath to import into the document, and the size the user chose for it.</summary>
public sealed record EquationEdited(string Omml, double FontSizePt) : ResponseBody;

/// <summary>
/// The edited equation as a MathType object: the object (an OLE compound file) and its picture (a placeable WMF), both
/// base64; the picture's size, and how far it reaches below the equation's baseline; the size the user chose.
/// </summary>
public sealed record MathTypeEdited(string Object, string Picture, double WidthPt, double HeightPt, double DepthPt, double FontSizePt)
    : ResponseBody;

/// <summary>The answer to <see cref="ConvertEquations"/>.</summary>
public sealed record EquationsConverted(Converted[] Equations) : ResponseBody;

/// <summary>The answer to <see cref="LatexToEquations"/>: per paragraph, the formulas found in it.</summary>
public sealed record LatexConverted(FoundLatex[][] Paragraphs) : ResponseBody;

/// <summary>The user closed the editor without inserting.</summary>
public sealed record Cancelled : ResponseBody;

public sealed record AppError(ErrorCode Code, string Message) : ResponseBody;

[JsonConverter(typeof(JsonStringEnumConverter<ErrorCode>))]
public enum ErrorCode
{
    [JsonStringEnumMemberName("protocol-mismatch")] ProtocolMismatch,
    [JsonStringEnumMemberName("bad-request")] BadRequest,
    /// <summary>Another formula is open in the editor; the app brings it to the front.</summary>
    [JsonStringEnumMemberName("busy")] Busy,
    [JsonStringEnumMemberName("unreadable-equation")] UnreadableEquation,
    [JsonStringEnumMemberName("editor-failed")] EditorFailed,
    [JsonStringEnumMemberName("settings-unreadable")] SettingsUnreadable,
    [JsonStringEnumMemberName("conversion-failed")] ConversionFailed,
}
