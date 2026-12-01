using System;
using System.Runtime.InteropServices;
using Microsoft.Office.Interop.PowerPoint;

namespace TexType.PowerPoint;

/// <summary>
/// Every change to a presentation: one undo entry of its own (PowerPoint's <c>StartNewUndoEntry</c> before and after,
/// so the change neither joins the user's last step nor the next one).
/// </summary>
internal static class SlideWrite
{
    public static void Run(Application application, Action write)
    {
        NewEntry(application);
        try
        {
            write();
        }
        finally
        {
            NewEntry(application);
        }
    }

    private static void NewEntry(Application application)
    {
        try
        {
            application.StartNewUndoEntry();
        }
        catch (COMException)
        {
            // WPS Presentation: no such member; its undo groups by itself
        }
    }
}
