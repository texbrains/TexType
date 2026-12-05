using System.Xml.Linq;
using TexType.Shared;
using static TexType.Shared.RibbonXml;

namespace TexType.PowerPoint;

/// <summary>
/// The TexType tab in PowerPoint and WPS Presentation: the equations group and the conversions group, as in Word
/// (<see cref="RibbonXml"/>), but one insert button while MathType is the insert format (a MathType object on a slide
/// is a shape of its own, neither inline nor display); a slide has no numbering.
/// </summary>
internal static class Ribbon
{
    public static string HostEquation => Texts.PresentationEquationFormat(OfficeHost.IsWps);

    public static XElement Xml(bool wps) =>
        Tab(EquationsGroup(HostEquation, wps, oneObjectButton: true), ConversionsGroup(HostEquation, Texts.WholePresentation, wps));
}
