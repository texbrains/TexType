using System;
using System.Runtime.InteropServices;
using TexType.Loader;
using TexType.Shared;
using PowerPointApplication = Microsoft.Office.Interop.PowerPoint.Application;

namespace TexType.PowerPoint;

/// <summary>
/// The PowerPoint add-in (through mscoree; dev registration: tests/dev-register.ps1 -App PowerPoint). WPS
/// Presentation reads the same add-in keys, so it also finds this one, which does nothing there: WPS has its own,
/// <see cref="WpsConnect"/>.
/// </summary>
[ComVisible(true)]
[Guid(Product.PowerpointAddinClsid)]
[ProgId(Product.PowerpointAddinProgid)]
[ClassInterface(ClassInterfaceType.None)]
[ComDefaultInterface(typeof(IRibbonCallbacks))]
public sealed class Connect : AddIn
{
    protected override bool ForWps => false;
}

/// <summary>
/// The WPS Presentation add-in: the same add-in under its own class, so that WPS and PowerPoint each keep their own
/// on/off state and records. PowerPoint also finds it (both read the same keys) and it does nothing there.
/// </summary>
[ComVisible(true)]
[Guid(Product.WpsPresentationAddinClsid)]
[ProgId(Product.WpsPresentationAddinProgid)]
[ClassInterface(ClassInterfaceType.None)]
[ComDefaultInterface(typeof(IRibbonCallbacks))]
public sealed class WpsConnect : AddIn
{
    protected override bool ForWps => true;
}

/// <summary>
/// What PowerPoint and WPS Presentation load: the ribbon and its commands, and the formula panel (opened from the
/// ribbon or by a double-click on a formula, following the caret while open); only in the host of the class (in the
/// other host it connects to nothing and adds no ribbon).
/// </summary>
[ComVisible(true)]
[ClassInterface(ClassInterfaceType.None)]
public abstract class AddIn : IDTExtensibility2, IRibbonExtensibility, IRibbonCallbacks
{
    // Before any type of TexType.Shared is loaded.
    static AddIn() => DependencyResolver.Install();

    // the host this class is for: WPS Presentation, or PowerPoint
    protected abstract bool ForWps { get; }

    private PowerPointApplication? application;
    private OfficeDispatcher? dispatcher;
    private HostFeedback? feedback;
    private SlidePanel? panelHost;
    private PanelSession? panel;
    private ConversionCommands? conversions;
    private SettingsCache? settings;
    private DoubleClickHook? doubleClicks;
    // Passed in by Office when the ribbon loads: kept, never released.
    private IRibbonUI? ribbon;

    public void OnConnection(object host, int connectMode, object addInInstance, ref Array custom)
    {
        if (OfficeHost.IsWps != ForWps) return;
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
        panelHost = new SlidePanel(app, dispatcher, feedback, () => cache.Current);
        var session = new PanelSession(hello, dispatcher, panelHost, feedback.Report, panelHost.CaretPlace);
        panel = session;
        panelHost.Open = () => session.Open(onEquation: true);
        app.WindowSelectionChange += OnSelectionChange;
        app.WindowActivate += OnWindowActivate;
        // the add-in waits for the panel from now on, so its shortcut works at once (once the host has finished
        // connecting it; started from OnStartupComplete instead, the shortcut stayed unregistered in WPS, 12-07)
        dispatcher.Post(session.Start);
        conversions = new ConversionCommands(app, dispatcher, hello, feedback);
        doubleClicks = new DoubleClickHook(panelHost.ClaimDoubleClick, panelHost.AfterDoubleClick);
        try
        {
            doubleClicks.Start();
        }
        catch (System.ComponentModel.Win32Exception)
        {
            // no double-click: the Edit button still opens the panel for a formula
            doubleClicks = null;
        }
    }

    public void OnDisconnection(int removeMode, ref Array custom)
    {
        doubleClicks?.Dispose();
        doubleClicks = null;
        if (application is not null)
        {
            application.WindowSelectionChange -= OnSelectionChange;
            application.WindowActivate -= OnWindowActivate;
        }
        panel?.Dispose();
        panel = null;
        panelHost = null;
        dispatcher?.Dispose();
        application = null;
        dispatcher = null;
        feedback = null;
        conversions = null;
        settings = null;
        ribbon = null;
    }

    public void OnAddInsUpdate(ref Array custom) { }

    public void OnStartupComplete(ref Array custom) => settings?.Refresh();

    public void OnBeginShutdown(ref Array custom) { }

    // no ribbon in the other host (the add-in did not connect there)
    public string GetCustomUI(string ribbonId) =>
        application is null ? "" : RibbonXml.Asking(Ribbon.Xml(OfficeHost.IsWps));

    public void OnRibbonLoad(IRibbonUI loaded) => ribbon = loaded;

    public void OnAction(IRibbonControl control)
    {
        // Called by Office: every failure is reported to the user instead of reaching PowerPoint.
        try
        {
            switch (control.Id)
            {
                case RibbonXml.PanelButton: panel!.Open(); break;
                case RibbonXml.EditButton: EditSelected(); break;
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

    // The panel for the selected formula; none selected: the user is told.
    private void EditSelected()
    {
        using var equation = (IEquationEdit?)ExistingMathType.AtSelection(application!) ?? ExistingEquation.AtSelection(application!)
            ?? throw new InvalidOperationException(Texts.NoEquationSelected);
        panel!.Open(onEquation: true);
    }

    // The caret moved: the open panel follows.
    private void OnSelectionChange(Microsoft.Office.Interop.PowerPoint.Selection selection) => panel?.CaretMoved();

    // Another window is active: the open panel follows it, and the add-in waits for the panel again if the app had gone.
    private void OnWindowActivate(Microsoft.Office.Interop.PowerPoint.Presentation presentation,
        Microsoft.Office.Interop.PowerPoint.DocumentWindow window)
    {
        panel?.Start();
        panel?.CaretMoved();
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
