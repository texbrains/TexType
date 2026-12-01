namespace TexType.Shared;

// The messages of core/protocol (messages.rs), field for field. The stored messages in testing/corpus/protocol are
// the contract; tests/ProtocolCorpus reads every one of them through these types. Their JSON form: MessageJson.

public sealed record Request(ulong Id, RequestBody Body);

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
public sealed record EditEquation(
    string? WordOpenXml, EquationFormat? Format, bool Display, EquationNumbering? Number, string MathFont, double FontSizePt)
    : RequestBody
{
    /// <summary>A MathType object on a slide being edited: the object itself (base64), which a slide does not export.</summary>
    public string? MathTypeObject { get; init; }
}

/// <summary>
/// How a Word equation is numbered: the series its number counts in (Word's caption label for equations, or the one the
/// document uses) and the document's number format. A MathType object's number is fields the add-in writes itself.
/// </summary>
public sealed record EquationNumbering(string Label, NumberFormat Format);

/// <summary>(1), (1.1), (1-1), (1.1.1), (1.1-1); chapter and section come from the document's chapter / section breaks.</summary>
public enum NumberFormat
{
    Continuous,
    ChapterDot,
    ChapterDash,
    SectionDot,
    SectionDash,
}

/// <summary>Sets the format new equations are inserted in; answered with the settings.</summary>
public sealed record SetInsertFormat(EquationFormat Format) : RequestBody;

/// <summary>Remembers the number format the user chose last (a document without numbers starts with it); answered with the settings.</summary>
public sealed record SetNumberFormat(NumberFormat Format) : RequestBody;

public enum EquationFormat
{
    WordEquation,
    MathType,
}

/// <summary>Converts equations of a document; answered with one result per equation, in order.</summary>
public sealed record ConvertEquations(ConvertEquation[] Equations, ConvertTarget Target, string MathFont) : RequestBody;

/// <summary>
/// One equation to convert: its export, format, type and size (a MathType equation's own size is read by the app);
/// <paramref name="Number"/> for a numbered equation converted into a Word equation (a MathType result's number is
/// fields the add-in writes).
/// </summary>
public sealed record ConvertEquation(string WordOpenXml, EquationFormat Format, bool Display, double FontSizePt, EquationNumbering? Number)
{
    /// <summary>A MathType object on a slide: the object itself (base64); <see cref="WordOpenXml"/> is empty then.</summary>
    public string? MathTypeObject { get; init; }
}

public enum ConvertTarget
{
    WordEquation,
    MathType,
    Latex,
}

/// <summary>Turns LaTeX written in paragraphs' text into equations of the format the user inserts in.</summary>
public sealed record LatexToEquations(TextParagraph[] Paragraphs, string MathFont) : RequestBody;

/// <summary>
/// Numbers Word equations again from their own OMML (never through LaTeX): each gets <paramref name="Number"/>, or loses
/// its number when it is null. Answered with one result per equation, in order (<see cref="EquationsConverted"/>).
/// </summary>
public sealed record NumberEquations(NumberEquation[] Equations, EquationNumbering? Number, string MathFont) : RequestBody;

/// <summary>One Word equation to number: its export and its size.</summary>
public sealed record NumberEquation(string WordOpenXml, double FontSizePt);

/// <summary>One paragraph's text (its Range.Text) and the size of its text.</summary>
public sealed record TextParagraph(string Text, double FontSizePt);

/// <summary>A formula found in a paragraph's text: where (UTF-16 units of the text), the text there, its type, its equation.</summary>
public sealed record FoundLatex(uint Start, uint End, string Source, bool Display, Converted Result);

/// <summary>A formula as the add-in writes it: the same for an inserted, edited or converted one.</summary>
public abstract record Formula;

/// <summary>One m:oMath to import, and the size to give it.</summary>
public sealed record WordEquationFormula(string Omml, double FontSizePt) : Formula;

/// <summary>
/// A MathType object (an OLE compound file) and its picture (a placeable WMF), both base64; the picture's size, and how
/// far it reaches below the equation's baseline; the equation's full size, which the object carries itself.
/// </summary>
public sealed record MathTypeFormula(string Object, string Picture, double WidthPt, double HeightPt, double DepthPt, double FontSizePt)
    : Formula;

/// <summary>One equation after a conversion, or why it was not converted (it stays as it is).</summary>
public abstract record Converted;

public sealed record ConvertedFormula(Formula Formula) : Converted;

public sealed record ConvertedLatex(string Text) : Converted;

public sealed record ConversionFailed(string Message) : Converted;

public enum Host
{
    Word,
    PowerPoint,
    WpsWriter,
    WpsPresentation,
}

public sealed record Response(ulong Id, ResponseBody Body);

public abstract record ResponseBody;

public sealed record Welcome(uint Protocol, string AppVersion) : ResponseBody;

/// <summary>The settings are defined in core/settings; the add-ins read only a few of them (<see cref="SettingsView"/>), so they stay JSON.</summary>
public sealed record UserSettings(JsonObject Settings) : ResponseBody;

/// <summary>The formula the user inserted in the editor, at the size chosen there.</summary>
public sealed record FormulaEdited(Formula Formula) : ResponseBody;

/// <summary>The answer to <see cref="ConvertEquations"/>.</summary>
public sealed record EquationsConverted(Converted[] Equations) : ResponseBody;

/// <summary>The answer to <see cref="LatexToEquations"/>: per paragraph, the formulas found in it.</summary>
public sealed record LatexConverted(FoundLatex[][] Paragraphs) : ResponseBody;

/// <summary>The user closed the editor without inserting.</summary>
public sealed record Cancelled : ResponseBody;

public sealed record AppError(ErrorCode Code, string Message) : ResponseBody;

public enum ErrorCode
{
    ProtocolMismatch,
    BadRequest,
    /// <summary>Another formula is open in the editor; the app brings it to the front.</summary>
    Busy,
    UnreadableEquation,
    EditorFailed,
    SettingsUnreadable,
    ConversionFailed,
}
