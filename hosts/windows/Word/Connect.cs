using System;
using System.Linq;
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
/// What Word and WPS Writer load: the ribbon, its commands, the formula panel (opened from the ribbon or by a
/// double-click on an equation, following the caret while open); only in the host of the class (in the other host it
/// connects to nothing and adds no ribbon).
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
    private WordPanel? panelHost;
    private PanelSession? panel;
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
        settings = new SettingsCache(dispatcher, hello);
        settings.Changed += InvalidateRibbon;
        var app = word;
        panelHost = new WordPanel(word, () => settings.Current);
        panel = new PanelSession(hello, dispatcher, panelHost, error => Feedback.Report(app, error),
            OfficeHost.IsWps ? null : panelHost.CaretPlace);
        word.WindowSelectionChange += OnSelectionChange;
        word.WindowActivate += OnWindowActivate;
        // the add-in waits for the panel from now on, so its shortcut works at once (once the host has finished
        // connecting it; started from OnStartupComplete instead, the shortcut stayed unregistered in WPS, 12-07)
        dispatcher.Post(panel.Start);
        conversions = new ConversionCommands(word, dispatcher, hello);
        numbering = new NumberingCommands(word, new Renumbering(word, dispatcher, hello, InvalidateRibbon));
        word.DocumentChange += OnDocumentChange;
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
            word.WindowSelectionChange -= OnSelectionChange;
            word.WindowActivate -= OnWindowActivate;
            word.DocumentChange -= OnDocumentChange;
            if (OfficeHost.IsWps) word.DocumentOpen -= OnDocumentOpen;
        }
        watch?.Dispose();
        watch = null;
        panel?.Dispose();
        panel = null;
        panelHost = null;
        dispatcher?.Dispose();
        word = null;
        dispatcher = null;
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
        var app = word!;
        // Called by Office: every failure is reported to the user instead of reaching Word.
        try
        {
            switch (control.Id)
            {
                case RibbonXml.PanelButton: panel!.Open(); break;
                case RibbonXml.EditButton: EditSelected(); break;
                case Ribbon.NumberedButton: panel!.Open(numberedFormula: true); break;
                case Ribbon.UpdateNumbersButton: numbering!.UpdateNumbers(settings!.Current); break;
                case Ribbon.InsertReferenceButton: numbering!.InsertReference(settings!.Current); break;
                case Ribbon.NumberSelectedButton: numbering!.NumberDisplay(wholeDocument: false, settings!.Current); break;
                case Ribbon.NumberAllButton: numbering!.NumberDisplay(wholeDocument: true, settings!.Current); break;
                case Ribbon.RemoveNumbersButton: numbering!.RemoveNumbers(settings!.Current); break;
                case Ribbon.BeginAppendixButton: numbering!.BeginAppendix(settings!.Current); break;
                case Ribbon.CancelAppendixButton: numbering!.CancelAppendix(settings!.Current); break;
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
        if (Ribbon.FormatToggle(control.Id) is not var (appendix, preset) || word is null) return false;
        // the active document's; none open: nothing pressed
        try
        {
            if (ActiveFormats(word) is not { } formats || appendix && formats.AppendixStart is null) return false;
            var current = (appendix ? formats.Appendix : formats.Main).Text;
            return preset is null ? Ribbon.Presets(appendix).All(each => each.Text != current) : preset.Text == current;
        }
        catch (Exception)
        {
            return false;
        }
    }

    private NumberFormats? ActiveFormats(WordApplication app)
    {
        var documents = app.Documents;
        try { if (documents.Count == 0) return null; }
        finally { ComObjects.Release(documents); }
        var document = app.ActiveDocument;
        try { return NumberFormats.Of(document, (settings?.Current ?? SettingsView.Default).NumberFormat); }
        finally { ComObjects.Release(document); }
    }

    // Another document is active: the numbering menu shows its formats.
    private void OnDocumentChange() => InvalidateRibbon();

    private void InvalidateRibbon() => ribbon?.Invalidate();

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

    // The "Insert as" menu shows the insert format; every other text is the ribbon's own, in the current language.
    public string GetLabel(IRibbonControl control) => control.Id == RibbonXml.InsertFormatMenu
        ? RibbonXml.InsertFormatLabel(settings?.Current.InsertFormat ?? SettingsView.Default.InsertFormat,
            Texts.HostEquationFormat(OfficeHost.IsWps))
        : RibbonXml.TextOf(Ribbon.Xml(OfficeHost.IsWps), control.Id, "label");

    public string GetScreentip(IRibbonControl control) =>
        RibbonXml.TextOf(Ribbon.Xml(OfficeHost.IsWps), control.Id, "screentip");

    public string GetTitle(IRibbonControl control) =>
        RibbonXml.TextOf(Ribbon.Xml(OfficeHost.IsWps), control.Id, "title");

    // A toggle in a format menu: the one clicked becomes the format (clicking the current one keeps it); the user's own
    // number format is asked for first. A number format is the active document's, for its main text or its appendix: every
    // number there is rewritten in it. The next document without numbers starts with the main text's.
    public void OnToggle(IRibbonControl control, bool pressed)
    {
        var app = word!;
        try
        {
            if (RibbonXml.FormatOf(control.Id) is { } format)
                settings!.SetInsertFormat(format, error => Feedback.Report(app, error));
            else if (Ribbon.FormatToggle(control.Id) is var (appendix, preset)
                && (preset ?? numbering!.AskFormat(appendix, settings!.Current)) is { } numberFormat
                && numbering!.ChangeFormat(numberFormat, appendix, settings!.Current) && !appendix)
                settings!.SetNumberFormat(numberFormat, error => Feedback.Report(app, error));
        }
        catch (Exception error)
        {
            Feedback.Report(app, error);
        }
        InvalidateRibbon();
    }

    // The panel for the selected equation; none selected: the user is told.
    private void EditSelected()
    {
        var selection = word!.Selection;
        try
        {
            using var equation = panelHost!.Existing(selection, touching: true)
                ?? throw new InvalidOperationException(Texts.NoEquationSelected);
            panel!.Open(onEquation: true);
        }
        finally
        {
            ComObjects.Release(selection);
        }
    }

    // The first click has put the caret where the user clicked: on an equation, the panel opens for it instead of Word's
    // own double-click (a MathType object MathType opens is left to it).
    private void OnWindowBeforeDoubleClick(Selection selection, ref bool cancel)
    {
        var app = word!;
        try
        {
            using var equation = panelHost!.Existing(selection, touching: true);
            if (equation is null) return;
            cancel = true;
            panel!.Open(onEquation: true);
        }
        catch (Exception error)
        {
            Feedback.Report(app, error);
        }
    }

    // The caret moved: the open panel follows.
    private void OnSelectionChange(Selection selection) => panel?.CaretMoved();

    // Another window is active: the open panel follows it, and the add-in waits for the panel again if the app had gone.
    private void OnWindowActivate(Document document, Window window)
    {
        panel?.Start();
        panel?.CaretMoved();
    }
}
