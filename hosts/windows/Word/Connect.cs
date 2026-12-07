using System;
using System.Runtime.InteropServices;
using Microsoft.Office.Interop.Word;
using TexType.Loader;
using TexType.Shared;
using WordApplication = Microsoft.Office.Interop.Word.Application;

namespace TexType.Word;

/// <summary>
/// The Word add-in (through mscoree; dev registration: tests/dev-register.ps1). WPS Writer reads the same add-in keys,
/// so it also finds this one, which does nothing there: WPS has its own, <see cref="WpsConnect"/>.
/// </summary>
[ComVisible(true)]
[Guid(Product.WordAddinClsid)]
[ProgId(Product.WordAddinProgid)]
[ClassInterface(ClassInterfaceType.None)]
[ComDefaultInterface(typeof(IRibbonCallbacks))]
public sealed class Connect : AddIn
{
    protected override bool ForWps => false;
}

/// <summary>
/// The WPS Writer add-in: the same add-in under its own class, so that WPS and Word each keep their own on/off state and
/// records. Word also finds it (both read the same keys) and it does nothing there.
/// </summary>
[ComVisible(true)]
[Guid(Product.WpsWriterAddinClsid)]
[ProgId(Product.WpsWriterAddinProgid)]
[ClassInterface(ClassInterfaceType.None)]
[ComDefaultInterface(typeof(IRibbonCallbacks))]
public sealed class WpsConnect : AddIn
{
    protected override bool ForWps => true;
}

/// <summary>
/// What Word and WPS Writer load: the ribbon, its commands and the double-click on an equation; only in the host of the
/// class (in the other host it connects to nothing and adds no ribbon).
/// </summary>
[ComVisible(true)]
[ClassInterface(ClassInterfaceType.None)]
public abstract class AddIn : IDTExtensibility2, IRibbonExtensibility, IRibbonCallbacks
{
    // Before any type of TexType.Shared is loaded.
    static AddIn() => DependencyResolver.Install();

    // the host this class is for: WPS Writer, or Word
    protected abstract bool ForWps { get; }

    private WordApplication? word;
    private OfficeDispatcher? dispatcher;
    private EquationCommands? commands;
    private ConversionCommands? conversions;
    private NumberingCommands? numbering;
    private SettingsCache? settings;
    private WpsNumberWatch? watch;
    // Passed in by Office when the ribbon loads: kept, never released.
    private IRibbonUI? ribbon;

    public void OnConnection(object application, int connectMode, object addInInstance, ref Array custom)
    {
        if (OfficeHost.IsWps != ForWps) return;
        // Passed in by Office: kept, never released.
        word = (WordApplication)application;
        dispatcher = new OfficeDispatcher();
        var hello = new Hello(Protocol.Version, OfficeHost.IsWps ? Host.WpsWriter : Host.Word, word.Version, Product.Version);
        commands = new EquationCommands(word, dispatcher, hello);
        conversions = new ConversionCommands(word, dispatcher, hello);
        numbering = new NumberingCommands(word, dispatcher, hello, () => ribbon?.Invalidate());
        word.DocumentChange += OnDocumentChange;
        settings = new SettingsCache(dispatcher, hello);
        settings.Changed += () => ribbon?.Invalidate();
        word.WindowBeforeDoubleClick += OnWindowBeforeDoubleClick;
        if (OfficeHost.IsWps)
        {
            word.DocumentOpen += OnDocumentOpen;
            watch = new WpsNumberWatch(word, dispatcher);
            // documents WPS opened before it connected the add-in
            var documents = word.Documents;
            try
            {
                for (var index = 1; index <= documents.Count; index++)
                {
                    var document = documents[index];
                    dispatcher.Post(() => RepairNumbers(document, justOpened: false));
                }
            }
            finally
            {
                ComObjects.Release(documents);
            }
        }
    }

    public void OnDisconnection(int removeMode, ref Array custom)
    {
        if (word is not null)
        {
            word.WindowBeforeDoubleClick -= OnWindowBeforeDoubleClick;
            word.DocumentChange -= OnDocumentChange;
            if (OfficeHost.IsWps) word.DocumentOpen -= OnDocumentOpen;
        }
        watch?.Dispose();
        watch = null;
        dispatcher?.Dispose();
        word = null;
        dispatcher = null;
        commands = null;
        conversions = null;
        numbering = null;
        settings = null;
        ribbon = null;
    }

    public void OnAddInsUpdate(ref Array custom) { }

    public void OnStartupComplete(ref Array custom) => settings?.Refresh();

    public void OnBeginShutdown(ref Array custom) { }

    // no ribbon in the other host (the add-in did not connect there)
    public string GetCustomUI(string ribbonId) => word is null ? "" : RibbonXml.Asking(Ribbon.Xml(OfficeHost.IsWps));

    public void OnRibbonLoad(IRibbonUI loaded) => ribbon = loaded;

    public void OnAction(IRibbonControl control)
    {
        var (app, edits) = (word!, commands!);
        // Called by Office: every failure is reported to the user instead of reaching Word.
        try
        {
            switch (control.Id)
            {
                case RibbonXml.InlineButton: edits.Insert(display: false); break;
                case RibbonXml.DisplayButton: edits.Insert(display: true); break;
                case RibbonXml.EditButton: edits.EditSelected(settings!.Current); break;
                case Ribbon.NumberedButton: edits.InsertNumbered(settings!.Current); break;
                case Ribbon.UpdateNumbersButton: numbering!.UpdateNumbers(settings!.Current); break;
                case Ribbon.InsertReferenceButton: numbering!.InsertReference(); break;
                case Ribbon.NumberSelectedButton: numbering!.NumberDisplay(wholeDocument: false, settings!.Current); break;
                case Ribbon.NumberAllButton: numbering!.NumberDisplay(wholeDocument: true, settings!.Current); break;
                case Ribbon.RemoveNumbersButton: numbering!.RemoveNumbers(settings!.Current); break;
                case Ribbon.ChapterBreakButton: numbering!.InsertBreak(chapter: true, settings!.Current); break;
                case Ribbon.SectionBreakButton: numbering!.InsertBreak(chapter: false, settings!.Current); break;
                default:
                    if (RibbonXml.ConversionOf(control.Id) is { } conversion)
                        conversions!.Convert(conversion.Target, conversion.Whole, settings!.Current);
                    else if (RibbonXml.LatexToEquationsOf(control.Id) is { } wholeDocument)
                        conversions!.LatexToEquations(wholeDocument);
                    break;
            }
        }
        catch (Exception error)
        {
            Feedback.Report(app, error);
        }
        settings!.Refresh();
    }

    public bool GetPressed(IRibbonControl control)
    {
        if (RibbonXml.FormatOf(control.Id) is { } format) return settings?.Current.InsertFormat == format;
        if (Ribbon.NumberFormatOf(control.Id) is not { } numberFormat || word is null) return false;
        // the active document's number format; none open: nothing pressed
        try
        {
            var documents = word.Documents;
            try { if (documents.Count == 0) return false; }
            finally { ComObjects.Release(documents); }
            var document = word.ActiveDocument;
            try { return DocumentNumbering.Format(document, settings?.Current.NumberFormat ?? SettingsView.Default.NumberFormat) == numberFormat; }
            finally { ComObjects.Release(document); }
        }
        catch (Exception)
        {
            return false;
        }
    }

    // Another document is active: the numbering menu shows its format.
    private void OnDocumentChange() => ribbon?.Invalidate();

    // WPS: Word's equation numbers repaired once WPS has finished opening the document.
    private void OnDocumentOpen(Document document) => dispatcher?.Post(() => RepairNumbers(document, justOpened: true));

    private void RepairNumbers(Document document, bool justOpened)
    {
        if (word is not { } app) return;
        // runs on its own: every failure is told in the status bar instead of reaching WPS
        try
        {
            WpsWordNumbers.Repair(app, document, justOpened);
        }
        catch (Exception)
        {
            app.StatusBar = Texts.Status(Texts.WpsNumbersNotRepaired);
        }
        finally
        {
            ComObjects.Release(document);
        }
    }

    public bool GetVisible(IRibbonControl control) => true;

    // The "Insert as" menu shows the insert format; every other text is the ribbon's own, in the current language.
    public string GetLabel(IRibbonControl control) => control.Id == RibbonXml.InsertFormatMenu
        ? RibbonXml.InsertFormatLabel(settings?.Current.InsertFormat ?? SettingsView.Default.InsertFormat,
            Texts.HostEquationFormat(OfficeHost.IsWps))
        : RibbonXml.TextOf(Ribbon.Xml(OfficeHost.IsWps), control.Id, "label");

    public string GetScreentip(IRibbonControl control) =>
        RibbonXml.TextOf(Ribbon.Xml(OfficeHost.IsWps), control.Id, "screentip");

    public string GetTitle(IRibbonControl control) =>
        RibbonXml.TextOf(Ribbon.Xml(OfficeHost.IsWps), control.Id, "title");

    // A toggle in a format menu: the one clicked becomes the format (clicking the current one keeps it). A number
    // format is the active document's: every number is rewritten in it, and the next document without numbers starts
    // with it.
    public void OnToggle(IRibbonControl control, bool pressed)
    {
        var app = word!;
        try
        {
            if (RibbonXml.FormatOf(control.Id) is { } format)
                settings!.SetInsertFormat(format, error => Feedback.Report(app, error));
            else if (Ribbon.NumberFormatOf(control.Id) is { } numberFormat)
            {
                numbering!.ChangeFormat(numberFormat, settings!.Current);
                settings!.SetNumberFormat(numberFormat, error => Feedback.Report(app, error));
            }
        }
        catch (Exception error)
        {
            Feedback.Report(app, error);
        }
        ribbon?.Invalidate();
    }

    // The first click has put the caret where the user clicked: on an equation, the editor opens instead of Word's
    // own double-click.
    private void OnWindowBeforeDoubleClick(Selection selection, ref bool cancel)
    {
        var (app, edits) = (word!, commands!);
        try
        {
            cancel = edits.EditAt(selection, settings!.Current);
        }
        catch (Exception error)
        {
            Feedback.Report(app, error);
        }
    }
}
