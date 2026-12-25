// Alignments of roads and railways (#491), mirroring the shared binding core. An unset IFC value is Value.Null.

namespace OpenBim.Ifc;

/// <summary>An <c>IfcAlignment</c>.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="GlobalId"><c>GlobalId</c>.</param>
/// <param name="Name"><c>Name</c>.</param>
/// <param name="Parent">The alignment it is a part of (<c>IfcRelAggregates</c>).</param>
/// <param name="Children">Alignments that are part of it, such as one per track.</param>
/// <param name="HorizontalLayout">The <c>IfcAlignmentHorizontal</c> that governs it: its own, or for a child without one its parent's.</param>
/// <param name="Horizontal">The segments of its own horizontal layout, in order; the last has no length.</param>
/// <param name="Vertical">The segments of its vertical layout.</param>
/// <param name="Cant">The segments of its cant layout.</param>
/// <param name="RailHeadDistance"><c>RailHeadDistance</c> of the cant layout, metres.</param>
/// <param name="Stations">Its stationing: where which station applies, ascending.</param>
/// <param name="Positioned">Products it positions (<c>IfcRelPositions</c>), referents included.</param>
public sealed record Alignment(
    ulong Id,
    string? GlobalId,
    string? Name,
    ulong? Parent,
    EquatableList<ulong> Children,
    ulong? HorizontalLayout,
    EquatableList<HorizontalSegment> Horizontal,
    EquatableList<VerticalSegment> Vertical,
    EquatableList<CantSegment> Cant,
    double? RailHeadDistance,
    EquatableList<AlignmentStation> Stations,
    EquatableList<ulong> Positioned);

/// <summary>An <c>IfcReferent</c> with a <c>Pset_Stationing</c>.</summary>
/// <param name="Referent">The <c>IfcReferent</c>.</param>
/// <param name="Distance">Where it is, metres along the alignment.</param>
/// <param name="Station"><c>Station</c>: what is counted from here on, metres.</param>
/// <param name="IncomingStation"><c>IncomingStation</c>: what was counted up to here, at a station equation.</param>
/// <param name="IsIncreasing"><c>HasIncreasingStation</c>; true when it is not stated.</param>
public sealed record AlignmentStation(
    ulong Referent,
    double Distance,
    double Station,
    double? IncomingStation,
    bool IsIncreasing);

/// <summary>An <c>IfcAlignmentCantSegment</c>.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="PredefinedType"><c>PredefinedType</c>, such as <c>CONSTANTCANT</c> or <c>LINEARTRANSITION</c>.</param>
/// <param name="StartDistance"><c>StartDistAlong</c>, metres along the horizontal layout.</param>
/// <param name="Length"><c>HorizontalLength</c>, metres.</param>
/// <param name="StartCantLeft"><c>StartCantLeft</c>, metres.</param>
/// <param name="EndCantLeft"><c>EndCantLeft</c>; unset when the cant stays.</param>
/// <param name="StartCantRight"><c>StartCantRight</c>, metres.</param>
/// <param name="EndCantRight"><c>EndCantRight</c>; unset when the cant stays.</param>
public sealed record CantSegment(
    ulong Id,
    string PredefinedType,
    double StartDistance,
    double Length,
    double StartCantLeft,
    double? EndCantLeft,
    double StartCantRight,
    double? EndCantRight);

/// <summary>An <c>IfcAlignmentVerticalSegment</c>.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="PredefinedType"><c>PredefinedType</c>, such as <c>CONSTANTGRADIENT</c> or <c>PARABOLICARC</c>.</param>
/// <param name="StartDistance"><c>StartDistAlong</c>, metres along the horizontal layout.</param>
/// <param name="Length"><c>HorizontalLength</c>, metres.</param>
/// <param name="StartHeight"><c>StartHeight</c>, metres.</param>
/// <param name="StartGradient"><c>StartGradient</c>: 0.02 rises 2 %.</param>
/// <param name="EndGradient"><c>EndGradient</c>.</param>
/// <param name="RadiusOfCurvature"><c>RadiusOfCurvature</c> of an arc, metres.</param>
public sealed record VerticalSegment(
    ulong Id,
    string PredefinedType,
    double StartDistance,
    double Length,
    double StartHeight,
    double StartGradient,
    double EndGradient,
    double? RadiusOfCurvature);

/// <summary>An <c>IfcAlignmentHorizontalSegment</c>.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="PredefinedType"><c>PredefinedType</c>, such as <c>LINE</c>, <c>CIRCULARARC</c> or <c>CLOTHOID</c>.</param>
/// <param name="StartPoint"><c>StartPoint</c>: x and y, metres.</param>
/// <param name="StartDirection"><c>StartDirection</c>, radians from the x axis.</param>
/// <param name="StartRadius"><c>StartRadiusOfCurvature</c>, metres; 0 is straight, positive turns left.</param>
/// <param name="EndRadius"><c>EndRadiusOfCurvature</c>.</param>
/// <param name="Length"><c>SegmentLength</c>, metres.</param>
/// <param name="GravityCenterLineHeight"><c>GravityCenterLineHeight</c> of a Viennese bend, metres.</param>
public sealed record HorizontalSegment(
    ulong Id,
    string PredefinedType,
    EquatableList<double> StartPoint,
    double StartDirection,
    double StartRadius,
    double EndRadius,
    double Length,
    double? GravityCenterLineHeight);
