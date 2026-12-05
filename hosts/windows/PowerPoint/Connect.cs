using System;
using System.Runtime.InteropServices;
using TexType.Loader;
using TexType.Shared;
using PowerPointApplication = Microsoft.Office.Interop.PowerPoint.Application;

namespace TexType.PowerPoint;

/// <summary>
/// The COM add-in PowerPoint and WPS Presentation load (through mscoree; dev registration:
/// tests/dev-register.ps1 -App PowerPoint): the ribbon and its commands, and the double-click on a formula.
/// </summary>
[ComVisible(true)]
[Guid(Product.PowerpointAddinClsid)]
[ProgId(Product.PowerpointAddinProgid)]
[ClassInterface(ClassInterfaceType.None)]
[ComDefaultInterface(typeof(IRibbonCallbacks))]
public sealed class Connect : IDTExtensibility2, IRibbonExtensibility, IRibbonCallbacks
{
    // Before any type of TexType.Shared is loaded.
    static Connect() => DependencyResolver.Install();

    private PowerPointApplication? application;
    private OfficeDispatcher? dispatcher;
    private HostFeedback? feedback;
    private EquationCommands? commands;
    private ConversionCommands? conversions;
    private SettingsCache? settings;
    private DoubleClickHook? doubleClicks;
    // Passed in by Office when the ribbon loads: kept, never released.
    private IRibbonUI? ribbon;

    public void OnConnection(object host, int connectMode, object addInInstance, ref Array custom)
    {
        // Passed in by Office: kept, never released.
        var app = (PowerPointApplication)host;
        application = app;
        dispatcher = new OfficeDispatcher();
        feedback = new HostFeedback(() => Window(app), status: null);
        var hello = new Hello(Protocol.Version, OfficeHost.IsWps ? Host.WpsPresentation : Host.PowerPoint, app.Version,
            Product.Version);
        settings = new SettingsCache(dispatcher, hello);
        settings.Changed += () => ribbon?.Invalidate();
        var cache = settings;
        commands = new EquationCommands(app, dispatcher, hello, feedback, () => cache.Current);
        conversions = new ConversionCommands(app, dispatcher, hello, feedback);
        doubleClicks = new DoubleClickHook(commands.ClaimDoubleClick, commands.AfterDoubleClick);
        try
        {
            doubleClicks.Start();
        }
        catch (System.ComponentModel.Win32Exception)
        {
            // no double-click: the Edit button still opens a formula
            doubleClicks = null;
        }
    }

    public void OnDisconnection(int removeMode, ref Array custom)
    {
        doubleClicks?.Dispose();
        doubleClicks = null;
        dispatcher?.Dispose();
        application = null;
        dispatcher = null;
        feedback = null;
        commands = null;
        conversions = null;
        settings = null;
        ribbon = null;
    }

    public void OnAddInsUpdate(ref Array custom) { }

    public void OnStartupComplete(ref Array custom) => settings?.Refresh();

    public void OnBeginShutdown(ref Array custom) { }

    public string GetCustomUI(string ribbonId) => RibbonXml.Asking(Ribbon.Xml(OfficeHost.IsWps));

    public void OnRibbonLoad(IRibbonUI loaded) => ribbon = loaded;

    public void OnAction(IRibbonControl control)
    {
        // Called by Office: every failure is reported to the user instead of reaching PowerPoint.
        try
        {
            switch (control.Id)
            {
                case RibbonXml.InlineButton: commands!.Insert(display: false); break;
                case RibbonXml.DisplayButton: commands!.Insert(display: true); break;
                // a MathType object on a slide: a display equation (the app makes every new one so)
                case RibbonXml.ObjectButton: commands!.Insert(display: true); break;
                case RibbonXml.EditButton: commands!.EditSelected(); break;
                default:
                    if (RibbonXml.ConversionOf(control.Id) is { } conversion)
                        conversions!.Convert(conversion.Target, conversion.Whole);
                    else if (RibbonXml.LatexToEquationsOf(control.Id) is { } whole)
                        conversions!.LatexToEquations(whole);
                    break;
            }
        }
        catch (Exception error)
        {
            feedback!.Report(error);
        }
        settings!.Refresh();
    }

    public bool GetPressed(IRibbonControl control) =>
        RibbonXml.FormatOf(control.Id) is { } format && settings?.Current.InsertFormat == format;

    public bool GetVisible(IRibbonControl control) =>
        RibbonXml.Visible(control.Id, settings?.Current.InsertFormat ?? SettingsView.Default.InsertFormat);

    // The "Insert as" menu shows the insert format; every other text is the ribbon's own, in the current language.
    public string GetLabel(IRibbonControl control) => control.Id == RibbonXml.InsertFormatMenu
        ? RibbonXml.InsertFormatLabel(settings?.Current.InsertFormat ?? SettingsView.Default.InsertFormat, Ribbon.HostEquation)
        : RibbonXml.TextOf(Ribbon.Xml(OfficeHost.IsWps), control.Id, "label");

    public string GetScreentip(IRibbonControl control) =>
        RibbonXml.TextOf(Ribbon.Xml(OfficeHost.IsWps), control.Id, "screentip");

    public string GetTitle(IRibbonControl control) =>
        RibbonXml.TextOf(Ribbon.Xml(OfficeHost.IsWps), control.Id, "title");

    // A toggle in the "Insert as" menu: the one clicked becomes the format (clicking the current one keeps it).
    public void OnToggle(IRibbonControl control, bool pressed)
    {
        try
        {
            if (RibbonXml.FormatOf(control.Id) is { } format) settings!.SetInsertFormat(format, feedback!.Report);
        }
        catch (Exception error)
        {
            feedback!.Report(error);
        }
        ribbon?.Invalidate();
    }

    // PowerPoint's main window, for dialogs over it.
    private static IntPtr Window(PowerPointApplication application)
    {
        try
        {
            return new IntPtr(application.HWND);
        }
        catch (COMException)
        {
            return IntPtr.Zero;
        }
    }
}
