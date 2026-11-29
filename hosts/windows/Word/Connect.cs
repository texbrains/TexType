using System;
using System.Runtime.InteropServices;
using Microsoft.Office.Interop.Word;
using TexType.Shared;
using WordApplication = Microsoft.Office.Interop.Word.Application;

namespace TexType.Word;

/// <summary>
/// The COM add-in Word and WPS Writer load (through mscoree; dev registration: tests/dev-register.ps1): the ribbon,
/// its commands and the double-click on an equation.
/// </summary>
[ComVisible(true)]
[Guid(Product.WordAddinClsid)]
[ProgId(Product.WordAddinProgid)]
[ClassInterface(ClassInterfaceType.None)]
[ComDefaultInterface(typeof(IRibbonCallbacks))]
public sealed class Connect : IDTExtensibility2, IRibbonExtensibility, IRibbonCallbacks
{
    // Before any type of TexType.Shared or System.Text.Json is loaded.
    static Connect() => DependencyResolver.Install();

    private WordApplication? word;
    private OfficeDispatcher? dispatcher;
    private EquationCommands? commands;
    private ConversionCommands? conversions;
    private SettingsCache? settings;
    // Passed in by Office when the ribbon loads: kept, never released.
    private IRibbonUI? ribbon;

    public void OnConnection(object application, int connectMode, object addInInstance, ref Array custom)
    {
        // Passed in by Office: kept, never released.
        word = (WordApplication)application;
        dispatcher = new OfficeDispatcher();
        var hello = new Hello(Protocol.Version, OfficeHost.IsWps ? Host.WpsWriter : Host.Word, word.Version, Product.Version);
        commands = new EquationCommands(word, dispatcher, hello);
        conversions = new ConversionCommands(word, dispatcher, hello);
        settings = new SettingsCache(dispatcher, hello);
        settings.Changed += () => ribbon?.Invalidate();
        word.WindowBeforeDoubleClick += OnWindowBeforeDoubleClick;
    }

    public void OnDisconnection(int removeMode, ref Array custom)
    {
        if (word is not null) word.WindowBeforeDoubleClick -= OnWindowBeforeDoubleClick;
        dispatcher?.Dispose();
        word = null;
        dispatcher = null;
        commands = null;
        conversions = null;
        settings = null;
        ribbon = null;
    }

    public void OnAddInsUpdate(ref Array custom) { }

    public void OnStartupComplete(ref Array custom) => settings?.Refresh();

    public void OnBeginShutdown(ref Array custom) { }

    public string GetCustomUI(string ribbonId) => Ribbon.Xml(OfficeHost.IsWps);

    public void OnRibbonLoad(IRibbonUI loaded) => ribbon = loaded;

    public void OnAction(IRibbonControl control)
    {
        var (app, edits) = (word!, commands!);
        // Called by Office: every failure is reported to the user instead of reaching Word.
        try
        {
            switch (control.Id)
            {
                case Ribbon.InlineButton: edits.Insert(display: false); break;
                case Ribbon.DisplayButton: edits.Insert(display: true); break;
                case Ribbon.EditButton: edits.EditSelected(); break;
                default:
                    if (Ribbon.ConversionOf(control.Id) is { } conversion)
                        conversions!.Convert(conversion.Target, conversion.WholeDocument);
                    else if (Ribbon.LatexToEquationsOf(control.Id) is { } wholeDocument)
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

    public bool GetPressed(IRibbonControl control) =>
        Ribbon.FormatOf(control.Id) is { } format && settings?.Current.InsertFormat == format;

    public string GetLabel(IRibbonControl control) =>
        Ribbon.InsertFormatLabel(settings?.Current.InsertFormat ?? SettingsView.Default.InsertFormat, OfficeHost.IsWps);

    // A toggle in the format menu: the one clicked becomes the format (clicking the current one keeps it).
    public void OnToggle(IRibbonControl control, bool pressed)
    {
        var app = word!;
        if (Ribbon.FormatOf(control.Id) is not { } format) return;
        settings!.SetInsertFormat(format, error => Feedback.Report(app, error));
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
