using System.Xml.Linq;
using TexType.Shared;
using static TexType.Shared.RibbonXml;

namespace TexType.PowerPoint;

/// <summary>
/// The TexType tab in PowerPoint and WPS Presentation: the equations group and the conversions group, as in Word
/// (<see cref="RibbonXml"/>); a slide has no numbering.
/// </summary>
internal static class Ribbon
{
    public static string HostEquation => Texts.PresentationEquationFormat(OfficeHost.IsWps);

    public static XElement Xml(bool wps) =>
        Tab(EquationsGroup(HostEquation, wps), ConversionsGroup(HostEquation, Texts.WholePresentation, wps));
}
