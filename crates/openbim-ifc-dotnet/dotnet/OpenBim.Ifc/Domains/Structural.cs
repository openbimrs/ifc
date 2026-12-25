// Structural analysis models (#491), mirroring the shared binding core. An unset IFC value is Value.Null.

namespace OpenBim.Ifc;

/// <summary>Everything the file states for structural analysis, each list in file order.</summary>
/// <param name="Models"><c>IfcStructuralAnalysisModel</c>s.</param>
/// <param name="LoadGroups"><c>IfcStructuralLoadGroup</c>s, load cases included.</param>
/// <param name="ResultGroups"><c>IfcStructuralResultGroup</c>s.</param>
/// <param name="Members"><c>IfcStructuralMember</c>s.</param>
/// <param name="Connections"><c>IfcStructuralConnection</c>s: supports and joints.</param>
/// <param name="MemberConnections"><c>IfcRelConnectsStructuralMember</c>s: which connection holds which member.</param>
/// <param name="Activities"><c>IfcStructuralActivity</c>s: actions and reactions.</param>
/// <param name="Loads"><c>IfcStructuralLoad</c>s, which the activities name.</param>
public sealed record StructuralAnalysis(
    EquatableList<AnalysisModel> Models,
    EquatableList<LoadGroup> LoadGroups,
    EquatableList<ResultGroup> ResultGroups,
    EquatableList<StructuralMember> Members,
    EquatableList<StructuralConnection> Connections,
    EquatableList<MemberConnection> MemberConnections,
    EquatableList<StructuralActivity> Activities,
    EquatableList<StructuralLoad> Loads);

/// <summary>An <c>IfcStructuralLoad</c>.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="TypeName">Its entity type, upper-case, such as <c>IFCSTRUCTURALLOADSINGLEFORCE</c>.</param>
/// <param name="Name"><c>Name</c>.</param>
/// <param name="Components">Its stated numbers, in the order of its attributes; an unset one is not listed.</param>
/// <param name="Values">The loads of an <c>IfcStructuralLoadConfiguration</c>, in order.</param>
/// <param name="Locations">Where each of <c>values</c> acts, when stated.</param>
public sealed record StructuralLoad(
    ulong Id,
    string TypeName,
    string? Name,
    EquatableList<LoadComponent> Components,
    EquatableList<ulong> Values,
    EquatableList<LoadLocation> Locations);

/// <summary>Where one load of a configuration acts.</summary>
/// <param name="Coordinates">One length along a curve, or two on a surface.</param>
public sealed record LoadLocation(
    EquatableList<double> Coordinates);

/// <summary>One number of a load.</summary>
/// <param name="Name">The attribute, such as <c>ForceZ</c>.</param>
/// <param name="Value">Its value.</param>
public sealed record LoadComponent(
    string Name,
    double Value);

/// <summary>An <c>IfcStructuralAction</c> or <c>IfcStructuralReaction</c>.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="GlobalId"><c>GlobalId</c>.</param>
/// <param name="TypeName">Its entity type, upper-case, such as <c>IFCSTRUCTURALPOINTACTION</c>.</param>
/// <param name="Name"><c>Name</c>.</param>
/// <param name="IsReaction">Whether it is a reaction, not an action.</param>
/// <param name="Target">The member, connection or element it acts on (<c>IfcRelConnectsStructuralActivity</c>).</param>
/// <param name="Load"><c>AppliedLoad</c>: one of the loads.</param>
/// <param name="CoordinateSystem"><c>GlobalOrLocal</c>: <c>GLOBAL_COORDS</c> or <c>LOCAL_COORDS</c>.</param>
/// <param name="PredefinedType"><c>PredefinedType</c>, such as <c>CONST</c>; not of a point activity.</param>
/// <param name="DestabilizingLoad">An action's <c>DestabilizingLoad</c>.</param>
/// <param name="ProjectedOrTrue"><c>ProjectedOrTrue</c>, such as <c>TRUE_LENGTH</c>.</param>
/// <param name="CausedBy">IFC2X3 <c>CausedBy</c>: the reaction that causes the action.</param>
public sealed record StructuralActivity(
    ulong Id,
    string? GlobalId,
    string TypeName,
    string? Name,
    bool IsReaction,
    ulong? Target,
    ulong Load,
    string CoordinateSystem,
    string? PredefinedType,
    bool? DestabilizingLoad,
    string? ProjectedOrTrue,
    ulong? CausedBy);

/// <summary>An <c>IfcRelConnectsStructuralMember</c>.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="Member"><c>RelatingStructuralMember</c>.</param>
/// <param name="Connection"><c>RelatedStructuralConnection</c>.</param>
/// <param name="AppliedCondition"><c>AppliedCondition</c>: how the member is held at the connection, such as a hinge.</param>
/// <param name="AdditionalConditions"><c>AdditionalConditions</c>: an <c>IfcStructuralConnectionCondition</c>.</param>
/// <param name="SupportedLength"><c>SupportedLength</c>.</param>
/// <param name="CoordinateSystem"><c>ConditionCoordinateSystem</c>.</param>
public sealed record MemberConnection(
    ulong Id,
    ulong Member,
    ulong Connection,
    BoundaryCondition? AppliedCondition,
    ulong? AdditionalConditions,
    double? SupportedLength,
    ulong? CoordinateSystem);

/// <summary>An <c>IfcStructuralPointConnection</c>, <c>IfcStructuralCurveConnection</c> or <c>IfcStructuralSurfaceConnection</c>.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="GlobalId"><c>GlobalId</c>.</param>
/// <param name="TypeName">Its entity type, upper-case.</param>
/// <param name="Name"><c>Name</c>.</param>
/// <param name="AppliedCondition"><c>AppliedCondition</c>: how it is supported.</param>
public sealed record StructuralConnection(
    ulong Id,
    string? GlobalId,
    string TypeName,
    string? Name,
    BoundaryCondition? AppliedCondition);

/// <summary>An <c>IfcBoundaryCondition</c>. A stiffness is a real, or from IFC4 on a boolean: true is rigid, false is free.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="TypeName">Its entity type, upper-case: at a node, along an edge or on a face.</param>
/// <param name="Name"><c>Name</c>.</param>
/// <param name="TranslationalX">Stiffness against moving along X.</param>
/// <param name="TranslationalY">Along Y.</param>
/// <param name="TranslationalZ">Along Z.</param>
/// <param name="RotationalX">Stiffness against turning about X; none on a face.</param>
/// <param name="RotationalY">About Y.</param>
/// <param name="RotationalZ">About Z.</param>
/// <param name="Warping"><c>WarpingStiffness</c> of an <c>IfcBoundaryNodeConditionWarping</c>.</param>
public sealed record BoundaryCondition(
    ulong Id,
    string TypeName,
    string? Name,
    Value TranslationalX,
    Value TranslationalY,
    Value TranslationalZ,
    Value RotationalX,
    Value RotationalY,
    Value RotationalZ,
    Value Warping);

/// <summary>An <c>IfcStructuralCurveMember</c> or <c>IfcStructuralSurfaceMember</c>.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="GlobalId"><c>GlobalId</c>.</param>
/// <param name="TypeName">Its entity type, upper-case.</param>
/// <param name="Name"><c>Name</c>.</param>
/// <param name="PredefinedType"><c>PredefinedType</c>, such as <c>RIGID_JOINED_MEMBER</c> or <c>SHELL</c>.</param>
/// <param name="Axis">A curve member's <c>Axis</c>, the direction of its local z; not in IFC2X3.</param>
/// <param name="Thickness">A surface member's <c>Thickness</c>.</param>
public sealed record StructuralMember(
    ulong Id,
    string? GlobalId,
    string TypeName,
    string? Name,
    string PredefinedType,
    ulong? Axis,
    double? Thickness);

/// <summary>An <c>IfcStructuralResultGroup</c>.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="GlobalId"><c>GlobalId</c>.</param>
/// <param name="Name"><c>Name</c>.</param>
/// <param name="TheoryType"><c>TheoryType</c>, such as <c>FIRST_ORDER_THEORY</c>.</param>
/// <param name="ResultForLoadGroup"><c>ResultForLoadGroup</c>.</param>
/// <param name="IsLinear"><c>IsLinear</c>.</param>
/// <param name="Items">The reactions grouped in it (<c>IfcRelAssignsToGroup</c>).</param>
public sealed record ResultGroup(
    ulong Id,
    string? GlobalId,
    string? Name,
    string TheoryType,
    ulong? ResultForLoadGroup,
    bool IsLinear,
    EquatableList<ulong> Items);

/// <summary>An <c>IfcStructuralLoadGroup</c> or <c>IfcStructuralLoadCase</c>.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="GlobalId"><c>GlobalId</c>.</param>
/// <param name="TypeName">Its entity type, upper-case.</param>
/// <param name="Name"><c>Name</c>.</param>
/// <param name="PredefinedType"><c>PredefinedType</c>, such as <c>LOAD_CASE</c>.</param>
/// <param name="ActionType"><c>ActionType</c>, such as <c>PERMANENT_G</c>.</param>
/// <param name="ActionSource"><c>ActionSource</c>, such as <c>SNOW_S</c>.</param>
/// <param name="Coefficient"><c>Coefficient</c>.</param>
/// <param name="Purpose"><c>Purpose</c>.</param>
/// <param name="Items">The actions or load groups grouped in it (<c>IfcRelAssignsToGroup</c>).</param>
public sealed record LoadGroup(
    ulong Id,
    string? GlobalId,
    string TypeName,
    string? Name,
    string PredefinedType,
    string ActionType,
    string ActionSource,
    double? Coefficient,
    string? Purpose,
    EquatableList<ulong> Items);

/// <summary>An <c>IfcStructuralAnalysisModel</c>.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="GlobalId"><c>GlobalId</c>.</param>
/// <param name="Name"><c>Name</c>.</param>
/// <param name="ObjectType"><c>ObjectType</c>.</param>
/// <param name="PredefinedType"><c>PredefinedType</c>, such as <c>LOADING_3D</c>.</param>
/// <param name="OrientationOf2dPlane"><c>OrientationOf2DPlane</c>.</param>
/// <param name="LoadedBy"><c>LoadedBy</c>: its load groups.</param>
/// <param name="ResultGroups"><c>HasResults</c>: its result groups.</param>
/// <param name="SharedPlacement"><c>SharedPlacement</c>; not in IFC2X3.</param>
/// <param name="Items">The members and connections grouped in it (<c>IfcRelAssignsToGroup</c>).</param>
public sealed record AnalysisModel(
    ulong Id,
    string? GlobalId,
    string? Name,
    string? ObjectType,
    string PredefinedType,
    ulong? OrientationOf2dPlane,
    EquatableList<ulong> LoadedBy,
    EquatableList<ulong> ResultGroups,
    ulong? SharedPlacement,
    EquatableList<ulong> Items);
