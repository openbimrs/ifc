// Approvals, constraints and controls (#491), mirroring the shared binding core. An unset IFC value is Value.Null.

namespace OpenBim.Ifc;

/// <summary>An <c>IfcPermit</c>, <c>IfcProjectOrder</c>, <c>IfcActionRequest</c> or <c>IfcPerformanceHistory</c>.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="GlobalId"><c>GlobalId</c>.</param>
/// <param name="TypeName">Its entity type, upper-case.</param>
/// <param name="Name"><c>Name</c>.</param>
/// <param name="Description"><c>Description</c>.</param>
/// <param name="ObjectType"><c>ObjectType</c>.</param>
/// <param name="Identification"><c>Identification</c>, or the IFC2X3 <c>PermitID</c>, <c>RequestID</c> or <c>ID</c>.</param>
/// <param name="PredefinedType"><c>PredefinedType</c>.</param>
/// <param name="Status"><c>Status</c>.</param>
/// <param name="LongDescription"><c>LongDescription</c>.</param>
/// <param name="LifeCyclePhase">A performance history's <c>LifeCyclePhase</c>.</param>
/// <param name="Objects">Objects it governs (<c>IfcRelAssignsToControl</c>), in file order.</param>
public sealed record Control(
    ulong Id,
    string? GlobalId,
    string TypeName,
    string? Name,
    string? Description,
    string? ObjectType,
    string? Identification,
    string? PredefinedType,
    string? Status,
    string? LongDescription,
    string? LifeCyclePhase,
    EquatableList<ulong> Objects);

/// <summary>An <c>IfcMetric</c> or <c>IfcObjective</c>.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="TypeName">Its entity type, upper-case: <c>IFCMETRIC</c> or <c>IFCOBJECTIVE</c>.</param>
/// <param name="Name"><c>Name</c>.</param>
/// <param name="Description"><c>Description</c>.</param>
/// <param name="Grade"><c>ConstraintGrade</c>, such as <c>HARD</c>.</param>
/// <param name="UserDefinedGrade"><c>UserDefinedGrade</c>.</param>
/// <param name="Source"><c>ConstraintSource</c>.</param>
/// <param name="CreatingActor"><c>CreatingActor</c>.</param>
/// <param name="CreationTime"><c>CreationTime</c>: ISO 8601 text, or in IFC2X3 a reference to a date record.</param>
/// <param name="Benchmark">A metric's <c>Benchmark</c>, such as <c>LESSTHANOREQUALTO</c>.</param>
/// <param name="ValueSource">A metric's <c>ValueSource</c>.</param>
/// <param name="DataValue">A metric's <c>DataValue</c>, typed, or a reference to a table or value.</param>
/// <param name="ReferencePath">A metric's <c>ReferencePath</c>: the <c>IfcReference</c> to what it measures.</param>
/// <param name="Qualifier">An objective's <c>ObjectiveQualifier</c>, such as <c>CODECOMPLIANCE</c>.</param>
/// <param name="UserDefinedQualifier">An objective's <c>UserDefinedQualifier</c>.</param>
/// <param name="LogicalAggregator">An objective's <c>LogicalAggregator</c>: how its benchmarks combine.</param>
/// <param name="BenchmarkValues">An objective's <c>BenchmarkValues</c>, in authored order.</param>
/// <param name="Objects">Objects it applies to (<c>IfcRelAssociatesConstraint</c>), in file order.</param>
/// <param name="Resources">Resources it applies to (<c>IfcResourceConstraintRelationship</c>), in file order.</param>
public sealed record Constraint(
    ulong Id,
    string TypeName,
    string Name,
    string? Description,
    string Grade,
    string? UserDefinedGrade,
    string? Source,
    ulong? CreatingActor,
    Value CreationTime,
    string? Benchmark,
    string? ValueSource,
    Value DataValue,
    ulong? ReferencePath,
    string? Qualifier,
    string? UserDefinedQualifier,
    string? LogicalAggregator,
    EquatableList<ulong> BenchmarkValues,
    EquatableList<ulong> Objects,
    EquatableList<ulong> Resources);

/// <summary>An <c>IfcApproval</c>.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="Identifier"><c>Identifier</c>.</param>
/// <param name="Name"><c>Name</c>.</param>
/// <param name="Description"><c>Description</c>.</param>
/// <param name="TimeOfApproval"><c>TimeOfApproval</c>: ISO 8601 text, or in IFC2X3 a reference to a date record.</param>
/// <param name="Status"><c>Status</c>.</param>
/// <param name="Level"><c>Level</c>.</param>
/// <param name="Qualifier"><c>Qualifier</c>.</param>
/// <param name="RequestingApproval"><c>RequestingApproval</c>: the actor who asked.</param>
/// <param name="GivingApproval"><c>GivingApproval</c>: the actor who agrees.</param>
/// <param name="Objects">Objects it applies to (<c>IfcRelAssociatesApproval</c>), in file order.</param>
/// <param name="Resources">Resources it applies to (<c>IfcResourceApprovalRelationship</c>), in file order.</param>
/// <param name="RelatedApprovals">Approvals related to it (<c>IfcApprovalRelationship</c>), in file order.</param>
public sealed record Approval(
    ulong Id,
    string? Identifier,
    string? Name,
    string? Description,
    Value TimeOfApproval,
    string? Status,
    string? Level,
    string? Qualifier,
    ulong? RequestingApproval,
    ulong? GivingApproval,
    EquatableList<ulong> Objects,
    EquatableList<ulong> Resources,
    EquatableList<ulong> RelatedApprovals);
