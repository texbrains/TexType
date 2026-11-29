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
}
