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
/// An equation the panel edits, or the place of a new one (<see cref="Panel"/>, <see cref="WriteFormula"/>):
/// <paramref name="WordOpenXml"/> is the equation's range as the host exports it (the m:oMath, or the run holding a
/// MathType object), or null for a new one; <paramref name="Format"/> is the equation's format, or null for a new one
/// in the format the user inserts in; <paramref name="FontSizePt"/> is the equation's size, or the text's where a new
/// one goes (a MathType equation's own size is read by the app).
/// </summary>
public sealed record EditEquation(
    string? WordOpenXml, EquationFormat? Format, bool Display, EquationNumbering? Number, string MathFont, double FontSizePt)
{
    /// <summary>A MathType object on a slide being edited: the object itself (base64), which a slide does not export.</summary>
    public string? MathTypeObject { get; init; }
}

/// <summary>
/// Shows the formula panel under the caret of the host window <paramref name="Window"/> (its handle), for what the caret
/// is at; with <paramref name="Focus"/> the panel comes to the front with the focus. Answered with <see cref="Shown"/>.
/// <paramref name="Caret"/> is null where the host gives no place for the caret (out of view): the panel appears under
/// the window's middle, and a shown panel stays where it is.
/// </summary>
public sealed record Panel(ulong Window, ScreenRect? Caret, PanelPlace Place, bool Focus) : RequestBody;

/// <summary>A rectangle on the screen in physical pixels: the caret's line.</summary>
public sealed record ScreenRect(int Left, int Top, int Right, int Bottom);

/// <summary>What the caret is at.</summary>
public abstract record PanelPlace;

/// <summary>Text: a new formula goes there in the shape <paramref name="Mark"/>.</summary>
public sealed record NewPlace(PanelMark Mark) : PanelPlace;

/// <summary>An equation: the panel shows it to edit.</summary>
public sealed record EquationPlace(EditEquation Equation) : PanelPlace;

/// <summary>The shape a new formula is inserted in.</summary>
public enum PanelMark
{
    Inline,
    Display,
    Numbered,
}

/// <summary>
/// Waits for what the user does in the panel for this add-in (<see cref="PanelInsert"/>, <see cref="PanelClosed"/>,
/// <see cref="PanelSummon"/>); <paramref name="After"/> says how the previous insert ended.
/// </summary>
public sealed record PanelWait(PanelAfter? After) : RequestBody;

/// <summary>How the add-in's last <see cref="PanelInsert"/> ended.</summary>
public abstract record PanelAfter;

/// <summary>
/// Written: the panel empties (a new formula) or keeps the updated equation; with <paramref name="Close"/> it closes
/// (a MathType object on a slide).
/// </summary>
public sealed record PanelWritten(bool Close) : PanelAfter;

/// <summary>Not written: the panel keeps the formula and shows why.</summary>
public sealed record PanelRefused(string Message) : PanelAfter;

/// <summary>
/// Makes the formula for <paramref name="Latex"/>, inserted from the panel, for the place <paramref name="Equation"/>
/// describes; answered with <see cref="FormulaEdited"/>.
/// </summary>
public sealed record WriteFormula(string Latex, EditEquation Equation) : RequestBody;

/// <summary>
/// How a Word equation is numbered: the series its number counts in (Word's caption label for equations, or the one the
/// document uses) and the number's parts, in order (<see cref="NumberPattern.Parts"/> of the document's number format). A
/// MathType object's number is fields the add-in writes itself.
/// </summary>
public sealed record EquationNumbering(string Label, NumberPart[] Parts);

/// <summary>A part of a number: text, or a counter's value.</summary>
public abstract record NumberPart;

public sealed record NumberText(string Text) : NumberPart;

public sealed record NumberCounter(Counter Counter, CounterStyle Style) : NumberPart;

/// <summary>The chapter and the section come from the document's chapter / section breaks, the equation counts in its series.</summary>
public enum Counter
{
    Chapter,
    Section,
    Equation,
}

/// <summary>1, I, i, A or a.</summary>
public enum CounterStyle
{
    Arabic,
    UpperRoman,
    LowerRoman,
    UpperLetter,
    LowerLetter,
}

/// <summary>Sets the format new equations are inserted in; answered with the settings.</summary>
public sealed record SetInsertFormat(EquationFormat Format) : RequestBody;

/// <summary>
/// Remembers the number format the user chose last, in MathType's notation (<see cref="NumberPattern"/>): a document
/// without numbers starts with it. Answered with the settings.
/// </summary>
public sealed record SetNumberPattern(string Pattern) : RequestBody;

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
/// Numbers Word equations again from their own OMML (never through LaTeX). Answered with one result per equation, in
/// order (<see cref="EquationsConverted"/>).
/// </summary>
public sealed record NumberEquations(NumberEquation[] Equations, string MathFont) : RequestBody;

/// <summary>One Word equation to number: its export, its size, and the number it gets (null: it loses the one it has).</summary>
public sealed record NumberEquation(string WordOpenXml, double FontSizePt, EquationNumbering? Number);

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

/// <summary>The answer to <see cref="WriteFormula"/>: the formula to write.</summary>
public sealed record FormulaEdited(Formula Formula) : ResponseBody;

/// <summary>The answer to <see cref="ConvertEquations"/>.</summary>
public sealed record EquationsConverted(Converted[] Equations) : ResponseBody;

/// <summary>The answer to <see cref="LatexToEquations"/>: per paragraph, the formulas found in it.</summary>
public sealed record LatexConverted(FoundLatex[][] Paragraphs) : ResponseBody;

/// <summary>A <see cref="PanelWait"/> that no longer waits: the add-in sent another one.</summary>
public sealed record Cancelled : ResponseBody;

/// <summary>The answer to <see cref="Panel"/>.</summary>
public sealed record Shown : ResponseBody;

/// <summary>The user inserted from the panel: the LaTeX, and the shape chosen there (for a new formula).</summary>
public sealed record PanelInsert(string Latex, PanelMark Mark) : ResponseBody;

/// <summary>The user closed the panel: the add-in stops following the caret until it is opened again.</summary>
public sealed record PanelClosed : ResponseBody;

/// <summary>The panel's shortcut was pressed in this add-in's host: the add-in answers with a <see cref="Panel"/> with the focus.</summary>
public sealed record PanelSummon : ResponseBody;

public sealed record AppError(ErrorCode Code, string Message) : ResponseBody;

public enum ErrorCode
{
    ProtocolMismatch,
    BadRequest,
    EditorFailed,
    SettingsUnreadable,
    ConversionFailed,
}
